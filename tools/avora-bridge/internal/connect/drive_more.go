package connect

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"mime"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"time"
)

var driveIDRe = regexp.MustCompile(`(?:/d/|/folders/|[?&]id=)([A-Za-z0-9_-]{10,})`)

// driveID accepts a bare id or any Drive/Docs link.
func driveID(s string) string {
	s = strings.TrimSpace(s)
	if m := driveIDRe.FindStringSubmatch(s); m != nil {
		return m[1]
	}
	return s
}

// Office/CSV types Google can convert into its own editors.
var driveConvert = map[string]string{
	".docx": gDoc, ".doc": gDoc, ".odt": gDoc, ".rtf": gDoc, ".txt": gDoc, ".md": gDoc,
	".xlsx": gSheet, ".xls": gSheet, ".ods": gSheet, ".csv": gSheet,
	".pptx": gSlide, ".ppt": gSlide, ".odp": gSlide,
}

var driveExport = map[string][2]string{
	gDoc:                                  {"application/vnd.openxmlformats-officedocument.wordprocessingml.document", ".docx"},
	gSheet:                                {"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", ".xlsx"},
	gSlide:                                {"application/vnd.openxmlformats-officedocument.presentationml.presentation", ".pptx"},
	"application/vnd.google-apps.drawing": {"image/png", ".png"},
}

func mimeOf(path string) string {
	if t := mime.TypeByExtension(strings.ToLower(filepath.Ext(path))); t != "" {
		return strings.SplitN(t, ";", 2)[0]
	}
	return "application/octet-stream"
}

func (g *Google) driveMore(ctx context.Context, env *Env, tool string, a Args, fields string) (string, error) {
	switch tool {
	case "drive_enviar":
		paths := a.List("caminhos")
		if len(paths) == 0 {
			if p := a.Str("caminho"); p != "" {
				paths = []string{p}
			}
		}
		if len(paths) == 0 {
			return "", errors.New("falta o argumento caminhos")
		}
		parent := driveID(a.Str("pasta_id"))
		out := []string{}
		fails := 0
		for _, p := range paths {
			name := filepath.Base(p)
			if len(paths) == 1 && a.Str("nome") != "" {
				name = a.Str("nome")
			}
			f, err := g.driveUpload(ctx, env, p, name, parent, a.Bool("converter"), fields)
			if err != nil {
				fails++
				out = append(out, fmt.Sprintf("✗ %s: %v", filepath.Base(p), err))
				continue
			}
			out = append(out, fmt.Sprintf("✓ %s (%s, id %s)\n   %s", f.Name, driveKind(f.MimeType), f.ID, f.WebViewLink))
		}
		res := strings.Join(out, "\n")
		if fails == len(paths) {
			return "", errors.New(res)
		}
		return res, nil

	case "drive_criar_pasta":
		name, err := a.Need("nome")
		if err != nil {
			return "", err
		}
		meta := map[string]any{"name": name, "mimeType": gDir}
		if p := driveID(a.Str("pasta_id")); p != "" {
			meta["parents"] = []string{p}
		}
		var f driveFile
		if err := g.api(ctx, env, request{Method: "POST", URL: g.url(apisHost, "/drive/v3/files?supportsAllDrives=true&fields="+fields), Body: meta}, &f); err != nil {
			return "", err
		}
		return fmt.Sprintf("Pasta criada: %s (id %s)\n%s", f.Name, f.ID, f.WebViewLink), nil

	case "drive_listar_pasta":
		parent := driveID(a.Str("pasta_id"))
		if parent == "" {
			parent = "root"
		}
		q := url.Values{"pageSize": {fmt.Sprint(a.Int("quantidade", 50, 1, 200))}, "fields": {"files(" + fields + ")"},
			"q": {fmt.Sprintf("%s in parents and trashed = false", driveQuote(parent))}, "orderBy": {"folder,name"},
			"supportsAllDrives": {"true"}, "includeItemsFromAllDrives": {"true"}}
		var r struct {
			Files []driveFile `json:"files"`
		}
		if err := g.api(ctx, env, request{URL: g.url(apisHost, "/drive/v3/files?"+q.Encode())}, &r); err != nil {
			return "", err
		}
		if len(r.Files) == 0 {
			return "Pasta vazia.", nil
		}
		lines := []string{}
		for _, f := range r.Files {
			lines = append(lines, fmt.Sprintf("[%s] %s · %s\n   %s", f.ID, f.Name, driveKind(f.MimeType), f.WebViewLink))
		}
		return strings.Join(lines, "\n"), nil

	case "drive_baixar":
		id := driveID(a.Str("id"))
		if id == "" {
			return "", errors.New("falta o argumento id")
		}
		var f driveFile
		path := "/drive/v3/files/" + url.PathEscape(id)
		if err := g.api(ctx, env, request{URL: g.url(apisHost, path+"?supportsAllDrives=true&fields="+fields)}, &f); err != nil {
			return "", err
		}
		if f.MimeType == gDir {
			return "", errors.New("isso é uma pasta; baixe os arquivos dela um por um (drive_listar_pasta)")
		}
		src, ext := path+"?alt=media&supportsAllDrives=true", ""
		if strings.HasPrefix(f.MimeType, "application/vnd.google-apps.") {
			exp, ok := driveExport[f.MimeType]
			if a.Str("formato") == "pdf" {
				exp, ok = [2]string{"application/pdf", ".pdf"}, true
			}
			if !ok {
				return "", fmt.Errorf("%s (%s) não pode ser baixado", f.Name, driveKind(f.MimeType))
			}
			src, ext = path+"/export?mimeType="+url.QueryEscape(exp[0]), exp[1]
		}
		data, err := g.rawLong(ctx, env, g.url(apisHost, src))
		if err != nil {
			return "", err
		}
		name := strings.NewReplacer(`/`, "_", `\`, "_", ":", "_", "*", "_", "?", "_", `"`, "_", "<", "_", ">", "_", "|", "_").Replace(f.Name)
		if ext != "" && !strings.HasSuffix(strings.ToLower(name), ext) {
			name += ext
		}
		dest := a.Str("destino")
		if dest == "" {
			home, _ := os.UserHomeDir()
			dest = filepath.Join(home, "Downloads")
		}
		if st, err := os.Stat(dest); (err == nil && st.IsDir()) || strings.HasSuffix(dest, `\`) || strings.HasSuffix(dest, "/") {
			dest = filepath.Join(dest, name)
		}
		if err := os.MkdirAll(filepath.Dir(dest), 0o755); err != nil {
			return "", err
		}
		if err := os.WriteFile(dest, data, 0o644); err != nil {
			return "", err
		}
		return fmt.Sprintf("Baixado: %s (%d KB)", dest, len(data)/1024), nil

	case "drive_organizar":
		id := driveID(a.Str("id"))
		if id == "" {
			return "", errors.New("falta o argumento id")
		}
		body := map[string]any{}
		if n := a.Str("novo_nome"); n != "" {
			body["name"] = n
		}
		if a.Bool("lixeira") {
			body["trashed"] = true
		}
		q := url.Values{"supportsAllDrives": {"true"}, "fields": {fields}}
		if to := driveID(a.Str("mover_para")); to != "" {
			var cur struct {
				Parents []string `json:"parents"`
			}
			if err := g.api(ctx, env, request{URL: g.url(apisHost, "/drive/v3/files/"+url.PathEscape(id)+"?supportsAllDrives=true&fields=parents")}, &cur); err != nil {
				return "", err
			}
			q.Set("addParents", to)
			if len(cur.Parents) > 0 {
				q.Set("removeParents", strings.Join(cur.Parents, ","))
			}
		}
		var f driveFile
		if err := g.api(ctx, env, request{Method: "PATCH", URL: g.url(apisHost, "/drive/v3/files/"+url.PathEscape(id)+"?"+q.Encode()), Body: body}, &f); err != nil {
			return "", err
		}
		if a.Bool("lixeira") {
			return "Enviado para a lixeira: " + f.Name, nil
		}
		return fmt.Sprintf("Atualizado: %s (id %s)\n%s", f.Name, f.ID, f.WebViewLink), nil

	case "drive_compartilhar":
		id := driveID(a.Str("id"))
		if id == "" {
			return "", errors.New("falta o argumento id")
		}
		role := map[string]string{"leitor": "reader", "comentarista": "commenter", "editor": "writer"}[a.Str("papel")]
		if role == "" {
			role = "reader"
		}
		perm := map[string]any{"role": role, "type": "anyone"}
		if e := a.Str("email"); e != "" {
			perm = map[string]any{"role": role, "type": "user", "emailAddress": e}
		}
		if err := g.api(ctx, env, request{Method: "POST", URL: g.url(apisHost, "/drive/v3/files/"+url.PathEscape(id)+"/permissions?supportsAllDrives=true"), Body: perm}, nil); err != nil {
			return "", err
		}
		var f driveFile
		if err := g.api(ctx, env, request{URL: g.url(apisHost, "/drive/v3/files/"+url.PathEscape(id)+"?supportsAllDrives=true&fields="+fields)}, &f); err != nil {
			return "", err
		}
		who := "qualquer pessoa com o link"
		if e := a.Str("email"); e != "" {
			who = e
		}
		return fmt.Sprintf("Compartilhado com %s (%s): %s\n%s", who, a.Str("papel"), f.Name, f.WebViewLink), nil
	}
	return "", fmt.Errorf("ferramenta desconhecida %s", tool)
}

// longClient: uploads/downloads grandes passam dos 90 s do cliente padrão.
var longClient = &http.Client{Timeout: 30 * time.Minute}

func (g *Google) rawLong(ctx context.Context, env *Env, u string) ([]byte, error) {
	tok, err := g.access(ctx, env)
	if err != nil {
		return nil, err
	}
	r, _ := http.NewRequestWithContext(ctx, http.MethodGet, u, nil)
	r.Header.Set("Authorization", "Bearer "+tok)
	resp, err := longClient.Do(r)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	data, err := io.ReadAll(resp.Body)
	if resp.StatusCode/100 != 2 {
		return nil, &APIError{Status: resp.StatusCode, Body: string(data)}
	}
	return data, err
}

// driveUpload envia um arquivo local ao Drive (qualquer tamanho).
func (g *Google) driveUpload(ctx context.Context, env *Env, path, name, parent string, convert bool, fields string) (driveFile, error) {
	var out driveFile
	meta := map[string]any{"name": name}
	if parent != "" {
		meta["parents"] = []string{parent}
	}
	if convert {
		if gm, ok := driveConvert[strings.ToLower(filepath.Ext(strings.Trim(strings.TrimSpace(path), `"`)))]; ok {
			meta["mimeType"] = gm
		}
	}
	data, err := g.resumable(ctx, env, g.url(apisHost, "/upload/drive/v3/files?uploadType=resumable&supportsAllDrives=true&fields="+url.QueryEscape(fields)), meta, path)
	if err != nil {
		return out, err
	}
	return out, json.Unmarshal(data, &out)
}

// resumable envia um arquivo local por upload resumível em blocos de 8 MB (Drive e YouTube).
func (g *Google) resumable(ctx context.Context, env *Env, start string, meta any, path string) ([]byte, error) {
	path = strings.Trim(strings.TrimSpace(path), `"`)
	st, err := os.Stat(path)
	if err != nil {
		return nil, fmt.Errorf("arquivo não encontrado")
	}
	if st.IsDir() {
		return nil, fmt.Errorf("é uma pasta; envie os arquivos dela")
	}
	tok, err := g.access(ctx, env)
	if err != nil {
		return nil, err
	}
	ctype := mimeOf(path)
	mj, _ := json.Marshal(meta)
	r, _ := http.NewRequestWithContext(ctx, http.MethodPost, start, bytes.NewReader(mj))
	r.Header.Set("Authorization", "Bearer "+tok)
	r.Header.Set("Content-Type", "application/json; charset=UTF-8")
	r.Header.Set("X-Upload-Content-Type", ctype)
	r.Header.Set("X-Upload-Content-Length", fmt.Sprint(st.Size()))
	resp, err := longClient.Do(r)
	if err != nil {
		return nil, err
	}
	b, _ := io.ReadAll(resp.Body)
	resp.Body.Close()
	if resp.StatusCode/100 != 2 {
		if resp.StatusCode == 401 {
			return nil, &AuthError{Msg: "a conexão do Google expirou; conecte de novo"}
		}
		return nil, &APIError{Status: resp.StatusCode, Body: string(b)}
	}
	session := resp.Header.Get("Location")
	if session == "" {
		return nil, errors.New("o Google não abriu a sessão de envio")
	}

	fh, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer fh.Close()
	const chunk = 8 << 20
	size := st.Size()
	buf := make([]byte, chunk)
	var off int64
	for {
		n, rerr := io.ReadFull(fh, buf)
		if rerr != nil && rerr != io.ErrUnexpectedEOF && rerr != io.EOF {
			return nil, rerr
		}
		req, _ := http.NewRequestWithContext(ctx, http.MethodPut, session, bytes.NewReader(buf[:n]))
		req.ContentLength = int64(n)
		if size == 0 {
			req.Header.Set("Content-Range", "bytes */0")
		} else {
			req.Header.Set("Content-Range", fmt.Sprintf("bytes %d-%d/%d", off, off+int64(n)-1, size))
		}
		resp, err := longClient.Do(req)
		if err != nil {
			return nil, err
		}
		body, _ := io.ReadAll(resp.Body)
		resp.Body.Close()
		off += int64(n)
		switch {
		case resp.StatusCode == 308:
			if off >= size {
				return nil, errors.New("o Google não confirmou o fim do envio")
			}
			continue
		case resp.StatusCode/100 == 2:
			return body, nil
		default:
			return nil, &APIError{Status: resp.StatusCode, Body: string(body)}
		}
	}
}
