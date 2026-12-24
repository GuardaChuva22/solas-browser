package main

import (
	"context"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strings"
	"time"
	_ "time/tzdata"

	"solas-avora-bridge/internal/connect"
	"solas-avora-bridge/internal/vault"
)

type OAuthConnector interface {
	BeginAuth(ctx context.Context, redirect, state, verifier string) (string, map[string]string, error)
	FinishAuth(ctx context.Context, code, redirect, verifier string, extra map[string]string, now time.Time) (connect.Cred, error)
}

type localFiles struct {
	dir string
}

func (f localFiles) Save(name string, data []byte) (string, error) {
	if f.dir == "" {
		return "", errors.New("diretório de arquivos não configurado")
	}
	clean := filepath.Clean(filepath.FromSlash(strings.TrimLeft(name, "/\\")))
	if strings.HasPrefix(clean, "..") {
		clean = filepath.Base(clean)
	}
	full := filepath.Join(f.dir, clean)
	if err := os.MkdirAll(filepath.Dir(full), 0o755); err != nil {
		return "", err
	}
	if err := os.WriteFile(full, data, 0o644); err != nil {
		return "", err
	}
	return full, nil
}

func buildConnectors(envMap map[string]string) *connect.Registry {
	get := func(k string) string {
		if v := strings.TrimSpace(envMap[k]); v != "" {
			return v
		}
		return strings.TrimSpace(os.Getenv(k))
	}
	apify := &connect.Apify{}
	google := &connect.Google{
		ClientID:     get("AVORA_GOOGLE_CLIENT_ID"),
		ClientSecret: get("AVORA_GOOGLE_CLIENT_SECRET"),
		AdsToken:     get("AVORA_GOOGLE_ADS_TOKEN"),
	}
	all := []connect.Connector{
		google,
		&connect.Tinder{
			WebFetchFile: get("SOLAS_WEBFETCH_FILE"),
		},
		&connect.Instagram{},
		&connect.LinkedIn{
			ClientID:     get("AVORA_LINKEDIN_CLIENT_ID"),
			ClientSecret: get("AVORA_LINKEDIN_CLIENT_SECRET"),
		},
		&connect.Discord{},
		&connect.Pluggy{},
		&connect.Pix{},
		&connect.NFSe{Production: get("AVORA_NFSE_ENV") == "producao"},
		&connect.Maps{},
		&connect.Products{},
		&connect.MercadoLivre{},
		&connect.StoreApp{Apify: apify, Store: "shopee"},
		&connect.StoreApp{Apify: apify, Store: "aliexpress"},
		&connect.Spotify{ClientID: get("AVORA_SPOTIFY_CLIENT_ID")},
		&connect.ElevenLabs{},
		&connect.Deepgram{},
		apify,
	}
	return connect.NewRegistry(append(all, connect.GoogleApps(google)...)...)
}

func solasCategory(kind, fallback string) string {
	switch kind {
	case "google":
		return "Google"
	case "tinder", "instagram", "linkedin", "discord":
		return "Redes sociais"
	case "pluggy", "pix", "nfse":
		return "Finanças e Brasil"
	case "maps", "produtos", "mercadolivre", "shopee", "aliexpress":
		return "Compras e mapas"
	case "spotify", "elevenlabs", "deepgram":
		return "Mídia e áudio"
	case "apify":
		return "Automação e dados"
	default:
		if fallback != "" {
			return fallback
		}
		return "Outros"
	}
}

func loadLocation(tz string) *time.Location {
	if tz == "" {
		tz = "America/Sao_Paulo"
	}
	if loc, err := time.LoadLocation(tz); err == nil {
		return loc
	}
	return time.FixedZone("BRT", -3*3600)
}

func readStdin() []byte {
	b, _ := io.ReadAll(os.Stdin)
	return b
}

func writeOut(v any) {
	enc := json.NewEncoder(os.Stdout)
	enc.SetEscapeHTML(false)
	if err := enc.Encode(v); err != nil {
		fmt.Fprintln(os.Stderr, "encode:", err)
	}
}

func writeErr(msg string) {
	writeOut(map[string]any{"ok": false, "error": msg})
	os.Exit(0)
}

type ToolOut struct {
	Name        string          `json:"name"`
	Title       string          `json:"title,omitempty"`
	Description string          `json:"description"`
	ReadOnly    bool            `json:"readOnly"`
	Destructive bool            `json:"destructive"`
	InputSchema json.RawMessage `json:"inputSchema"`
}

type FieldOut struct {
	Key      string `json:"key"`
	Label    string `json:"label"`
	Secret   bool   `json:"secret,omitempty"`
	File     bool   `json:"file,omitempty"`
	Optional bool   `json:"optional,omitempty"`
}

type ConnectorInfoOut struct {
	Kind        string     `json:"kind"`
	Name        string     `json:"name"`
	Description string     `json:"description"`
	Category    string     `json:"category"`
	Auth        string     `json:"auth"`
	Login       bool       `json:"login,omitempty"`
	Help        string     `json:"help"`
	HelpURL     string     `json:"helpUrl,omitempty"`
	Apps        []string   `json:"apps,omitempty"`
	Ready       bool       `json:"ready"`
	Fields      []FieldOut `json:"fields,omitempty"`
	OAuthPort   int        `json:"oauthPort,omitempty"`
	Via         string     `json:"via,omitempty"`
	Pooled      bool       `json:"pooled,omitempty"`
	Tools       []ToolOut  `json:"tools"`
}

func toolsOf(con connect.Connector) []ToolOut {
	ts := con.Tools()
	out := make([]ToolOut, 0, len(ts))
	for _, t := range ts {
		raw := strings.TrimSpace(t.Params)
		if raw == "" {
			raw = `{"type":"object","properties":{}}`
		}
		out = append(out, ToolOut{
			Name:        t.Name,
			Description: t.Description,
			ReadOnly:    t.Risk == connect.Read,
			Destructive: t.Risk == connect.Delete || t.Risk == connect.Spend,
			InputSchema: json.RawMessage(raw),
		})
	}
	return out
}

func cmdInfo() {
	var req struct {
		Env map[string]string `json:"env"`
	}
	_ = json.Unmarshal(readStdin(), &req)
	reg := buildConnectors(req.Env)
	all := reg.All()
	out := make([]ConnectorInfoOut, 0, len(all))
	for _, con := range all {
		info := con.Info()
		fields := make([]FieldOut, 0, len(info.Fields))
		for _, f := range info.Fields {
			fields = append(fields, FieldOut{
				Key:      f.Key,
				Label:    f.Label,
				Secret:   f.Secret,
				File:     f.File,
				Optional: f.Optional,
			})
		}
		_, pooled := con.(connect.Pooled)
		out = append(out, ConnectorInfoOut{
			Kind:        info.Kind,
			Name:        info.Name,
			Description: info.Description,
			Category:    solasCategory(info.Kind, info.Category),
			Auth:        info.Auth,
			Login:       info.Login,
			Help:        info.Help,
			HelpURL:     info.HelpURL,
			Apps:        info.Apps,
			Ready:       info.Ready,
			Fields:      fields,
			OAuthPort:   info.OAuthPort,
			Via:         info.Via,
			Pooled:      pooled,
			Tools:       toolsOf(con),
		})
	}
	writeOut(map[string]any{"ok": true, "connectors": out})
}

func cmdCheck() {
	var req struct {
		Kind     string            `json:"kind"`
		Cred     connect.Cred      `json:"cred"`
		Env      map[string]string `json:"env"`
		FilesDir string            `json:"filesDir"`
		TZ       string            `json:"tz"`
	}
	if err := json.Unmarshal(readStdin(), &req); err != nil {
		writeErr("JSON inválido: " + err.Error())
	}
	reg := buildConnectors(req.Env)
	con, ok := reg.Get(req.Kind)
	if !ok {
		writeErr("Conector desconhecido: " + req.Kind)
	}
	ctx, cancel := context.WithTimeout(context.Background(), 40*time.Second)
	defer cancel()
	credCopy := req.Cred
	if credCopy.Extra == nil {
		credCopy.Extra = map[string]string{}
	}
	env := &connect.Env{
		Cred:  &credCopy,
		Files: localFiles{dir: req.FilesDir},
		Loc:   loadLocation(req.TZ),
		Now:   time.Now,
	}
	acc, err := con.Check(ctx, env)
	if err != nil {
		failure := map[string]any{
			"ok":        false,
			"authError": connect.IsAuth(err),
			"error":     err.Error(),
		}
		if env.Changed && req.Kind == "elevenlabs" {
			failure["changed"] = true
			failure["cred"] = credCopy
		}
		writeOut(failure)
		return
	}
	var usage *connect.Usage
	if ur, ok := con.(connect.UsageReader); ok {
		uCtx, uCancel := context.WithTimeout(context.Background(), 12*time.Second)
		if u, uErr := ur.Usage(uCtx, env); uErr == nil {
			usage = &u
		}
		uCancel()
	}
	resp := map[string]any{
		"ok":      true,
		"account": acc,
		"changed": env.Changed,
		"tools":   toolsOf(con),
	}
	if env.Changed {
		resp["cred"] = credCopy
	}
	if usage != nil {
		resp["usage"] = usage
	}
	writeOut(resp)
}

func cmdOAuthStart() {
	var req struct {
		Kind        string            `json:"kind"`
		RedirectURI string            `json:"redirectUri"`
		State       string            `json:"state"`
		Verifier    string            `json:"verifier"`
		Env         map[string]string `json:"env"`
	}
	if err := json.Unmarshal(readStdin(), &req); err != nil {
		writeErr("JSON inválido: " + err.Error())
	}
	reg := buildConnectors(req.Env)
	con, ok := reg.Get(req.Kind)
	if !ok {
		writeErr("Conector desconhecido: " + req.Kind)
	}
	oa, ok := con.(OAuthConnector)
	if !ok {
		writeErr("Conector não usa login OAuth: " + req.Kind)
	}
	if !con.Info().Ready {
		writeErr(con.Info().Help)
	}
	ctx, cancel := context.WithTimeout(context.Background(), 35*time.Second)
	defer cancel()
	authURL, extra, err := oa.BeginAuth(ctx, req.RedirectURI, req.State, req.Verifier)
	if err != nil {
		writeErr(err.Error())
	}
	writeOut(map[string]any{"ok": true, "url": authURL, "extra": extra})
}

func cmdOAuthFinish() {
	var req struct {
		Kind        string            `json:"kind"`
		Code        string            `json:"code"`
		RedirectURI string            `json:"redirectUri"`
		Verifier    string            `json:"verifier"`
		Extra       map[string]string `json:"extra"`
		Env         map[string]string `json:"env"`
		FilesDir    string            `json:"filesDir"`
		TZ          string            `json:"tz"`
	}
	if err := json.Unmarshal(readStdin(), &req); err != nil {
		writeErr("JSON inválido: " + err.Error())
	}
	reg := buildConnectors(req.Env)
	con, ok := reg.Get(req.Kind)
	if !ok {
		writeErr("Conector desconhecido: " + req.Kind)
	}
	oa, ok := con.(OAuthConnector)
	if !ok {
		writeErr("Conector não usa login OAuth: " + req.Kind)
	}
	ctx, cancel := context.WithTimeout(context.Background(), 40*time.Second)
	defer cancel()
	cred, err := oa.FinishAuth(ctx, req.Code, req.RedirectURI, req.Verifier, req.Extra, time.Now())
	if err != nil {
		writeErr(err.Error())
	}
	if cred.Extra == nil {
		cred.Extra = map[string]string{}
	}
	env := &connect.Env{
		Cred:  &cred,
		Files: localFiles{dir: req.FilesDir},
		Loc:   loadLocation(req.TZ),
		Now:   time.Now,
	}
	acc, err := con.Check(ctx, env)
	if err != nil {
		writeErr(err.Error())
	}
	writeOut(map[string]any{
		"ok":      true,
		"account": acc,
		"cred":    cred,
		"tools":   toolsOf(con),
	})
}

type AccountInput struct {
	ID      string       `json:"id"`
	Account string       `json:"account"`
	Cred    connect.Cred `json:"cred"`
}

type UpdatedCredOut struct {
	ID   string       `json:"id"`
	Cred connect.Cred `json:"cred"`
}

func accountLabels(accs []AccountInput) []string {
	count := map[string]int{}
	for _, a := range accs {
		count[strings.ToLower(a.Account)]++
	}
	out := make([]string, len(accs))
	for i, a := range accs {
		out[i] = a.Account
		if a.Account == "" || count[strings.ToLower(a.Account)] > 1 {
			out[i] = strings.TrimSpace(fmt.Sprintf("%s #%d", a.Account, i+1))
		}
	}
	return out
}

func cmdCall() {
	var req struct {
		Kind           string            `json:"kind"`
		Tool           string            `json:"tool"`
		Args           map[string]any    `json:"args"`
		Accounts       []AccountInput    `json:"accounts"`
		PluggyAccounts []AccountInput    `json:"pluggyAccounts"`
		Env            map[string]string `json:"env"`
		FilesDir       string            `json:"filesDir"`
		TZ             string            `json:"tz"`
	}
	if err := json.Unmarshal(readStdin(), &req); err != nil {
		writeErr("JSON inválido: " + err.Error())
	}
	reg := buildConnectors(req.Env)
	con, ok := reg.Get(req.Kind)
	if !ok {
		writeErr("Conector desconhecido: " + req.Kind)
	}
	if len(req.Accounts) == 0 {
		writeErr("Nenhuma conta conectada para " + con.Info().Name)
	}

	args := connect.Args{}
	for k, v := range req.Args {
		args[k] = v
	}
	wantAccount := strings.TrimSpace(args.Str("conta"))
	delete(args, "conta")

	labels := accountLabels(req.Accounts)
	order := make([]int, 0, len(req.Accounts))

	// 1. Se o usuário/IA escolheu explicitamente uma conta via `conta`, prioriza ela
	if wantAccount != "" {
		wLow := strings.ToLower(wantAccount)
		matched := -1
		for i, lbl := range labels {
			if strings.ToLower(lbl) == wLow || strings.ToLower(req.Accounts[i].Account) == wLow || strings.ToLower(req.Accounts[i].ID) == wLow {
				matched = i
				break
			}
		}
		if matched < 0 {
			for i, lbl := range labels {
				if strings.Contains(strings.ToLower(lbl), wLow) {
					matched = i
					break
				}
			}
		}
		if matched < 0 {
			writeErr(fmt.Sprintf("Conta '%s' não encontrada em %s. Contas disponíveis: %s", wantAccount, con.Info().Name, strings.Join(labels, ", ")))
		}
		order = append(order, matched)
	} else {
		// 2. Se o conector tem roteamento (ex.: run_id do Apify), tenta achar a conta certa
		if r, ok := con.(connect.Routed); ok {
			if rid := r.RouteOf(req.Tool, args); rid != "" {
				for i, a := range req.Accounts {
					if a.ID == rid {
						order = append(order, i)
						break
					}
				}
			}
		}
		// 3. Pooled (Apify/Shopee/AliExpress/ElevenLabs): tenta todas em sequência se acabar o crédito
		_, isPooled := con.(connect.Pooled)
		if isPooled {
			addIdx := func(i int) {
				for _, idx := range order {
					if idx == i {
						return
					}
				}
				order = append(order, i)
			}
			if req.Kind == "elevenlabs" {
				oauthOnly := connect.ElevenOAuthOnly(req.Tool)
				preferKey := connect.ElevenPreferKey(req.Tool)
				// Primeira passada: contas do tipo preferido (API Key p/ SFX/STT/etc., OAuth p/ TTS/vozes/MCP)
				for i, a := range req.Accounts {
					isLogin := connect.ByLogin(&a.Cred)
					if (preferKey && !isLogin) || (!preferKey && isLogin) {
						addIdx(i)
					}
				}
				// Segunda passada: fallback para o outro tipo (exceto ferramentas exclusivas de OAuth)
				if !oauthOnly {
					for i := range req.Accounts {
						addIdx(i)
					}
				}
			} else {
				for i := range req.Accounts {
					addIdx(i)
				}
			}
		} else if len(order) == 0 {
			order = append(order, 0)
		}
	}

	loc := loadLocation(req.TZ)
	files := localFiles{dir: req.FilesDir}
	updated := []UpdatedCredOut{}

	// Suporte ao Pix conferir pagamentos no extrato via Pluggy
	var incomingFn func(context.Context, time.Time) ([]connect.Incoming, error)
	if req.Kind == "pix" && len(req.PluggyAccounts) > 0 {
		if plCon, ok := reg.Get("pluggy"); ok {
			if pl, ok := plCon.(*connect.Pluggy); ok {
				incomingFn = func(ctx context.Context, since time.Time) ([]connect.Incoming, error) {
					all := []connect.Incoming{}
					for i := range req.PluggyAccounts {
						pa := req.PluggyAccounts[i]
						pc := pa.Cred
						if pc.Extra == nil {
							pc.Extra = map[string]string{}
						}
						penv := &connect.Env{Conn: pa.ID, Cred: &pc, Files: files, Loc: loc, Now: time.Now}
						got, err := pl.Incoming(ctx, penv, since)
						if err != nil {
							return nil, err
						}
						if penv.Changed {
							updated = append(updated, UpdatedCredOut{ID: pa.ID, Cred: pc})
						}
						all = append(all, got...)
					}
					return all, nil
				}
			}
		}
	}

	limit := 110 * time.Second
	switch req.Tool {
	case "drive_enviar", "drive_baixar", "youtube_enviar", "fotos_baixar", "fotos_enviar", "instagram_publicar", "instagram_post":
		limit = 30 * time.Minute // large files
	}
	ctx, cancel := context.WithTimeout(context.Background(), limit)
	defer cancel()

	var lastErr error
	for pos, idx := range order {
		acc := req.Accounts[idx]
		credCopy := acc.Cred
		if credCopy.Extra == nil {
			credCopy.Extra = map[string]string{}
		}
		env := &connect.Env{
			Conn:     acc.ID,
			Cred:     &credCopy,
			Files:    files,
			Loc:      loc,
			Now:      time.Now,
			Incoming: incomingFn,
		}
		res, err := con.Call(ctx, env, req.Tool, args)
		if env.Changed {
			updated = append(updated, UpdatedCredOut{ID: acc.ID, Cred: credCopy})
		}
		if err == nil {
			writeOut(map[string]any{
				"ok":           true,
				"result":       res,
				"accountUsed":  labels[idx],
				"updatedCreds": updated,
			})
			return
		}
		lastErr = err
		// Se é pooled e deu erro de crédito/permissão/plano em conta do pool, tenta a próxima conta
		if pos+1 < len(order) && (connect.IsCredit(err) || connect.IsAuth(err) || errors.Is(err, connect.ErrNoTranscribe) || (req.Kind == "elevenlabs" && connect.IsElevenRetryable(err))) {
			continue
		}
		break
	}

	writeOut(map[string]any{
		"ok":           false,
		"authError":    connect.IsAuth(lastErr),
		"error":        lastErr.Error(),
		"updatedCreds": updated,
	})
}

func cmdOpenVault() {
	var req struct {
		KeyHex string `json:"keyHex"`
		Items  []struct {
			ID        string `json:"id"`
			SecretB64 string `json:"secretB64"`
		} `json:"items"`
	}
	if err := json.Unmarshal(readStdin(), &req); err != nil {
		writeErr("JSON inválido: " + err.Error())
	}
	key, err := hex.DecodeString(strings.TrimSpace(req.KeyHex))
	if err != nil {
		writeErr("Chave hex inválida: " + err.Error())
	}
	v, err := vault.New(key)
	if err != nil {
		writeErr(err.Error())
	}
	type itemOut struct {
		ID       string `json:"id"`
		PlainB64 string `json:"plainB64,omitempty"`
		Error    string `json:"error,omitempty"`
	}
	out := make([]itemOut, 0, len(req.Items))
	for _, it := range req.Items {
		sealed, err := base64.StdEncoding.DecodeString(it.SecretB64)
		if err != nil {
			out = append(out, itemOut{ID: it.ID, Error: err.Error()})
			continue
		}
		plain, err := v.Open(sealed, "connection:"+it.ID)
		if err != nil {
			out = append(out, itemOut{ID: it.ID, Error: err.Error()})
			continue
		}
		out = append(out, itemOut{ID: it.ID, PlainB64: base64.StdEncoding.EncodeToString(plain)})
	}
	writeOut(map[string]any{"ok": true, "items": out})
}

// cmdTranscribe: Speech to Text (ElevenLabs Scribe) de um arquivo de áudio local.
func cmdTranscribe() {
	var req struct {
		Kind      string            `json:"kind"`
		Cred      connect.Cred      `json:"cred"`
		Env       map[string]string `json:"env"`
		FilesDir  string            `json:"filesDir"`
		AudioPath string            `json:"audioPath"`
		Mime      string            `json:"mime"`
	}
	if err := json.Unmarshal(readStdin(), &req); err != nil {
		writeErr("JSON inválido: " + err.Error())
	}
	con, ok := buildConnectors(req.Env).Get(req.Kind)
	if !ok {
		writeErr("Conector desconhecido: " + req.Kind)
	}
	el, ok := con.(interface {
		Transcribe(ctx context.Context, env *connect.Env, name, mime string, audio []byte) (string, error)
	})
	if !ok {
		writeErr("Conector sem transcrição: " + req.Kind)
	}
	audio, err := os.ReadFile(req.AudioPath)
	if err != nil {
		writeErr("Falha ao ler áudio: " + err.Error())
	}
	credCopy := req.Cred
	if credCopy.Extra == nil {
		credCopy.Extra = map[string]string{}
	}
	env := &connect.Env{Cred: &credCopy, Files: localFiles{dir: req.FilesDir}, Loc: loadLocation(""), Now: time.Now}
	ctx, cancel := context.WithTimeout(context.Background(), 120*time.Second)
	defer cancel()
	text, err := el.Transcribe(ctx, env, filepath.Base(req.AudioPath), req.Mime, audio)
	if err != nil {
		writeOut(map[string]any{"ok": false, "authError": connect.IsAuth(err), "error": err.Error()})
		return
	}
	writeOut(map[string]any{"ok": true, "text": text})
}

func main() {
	if len(os.Args) < 2 {
		writeErr("Uso: avora-bridge <info|check|oauth-start|oauth-finish|call|open-vault>")
	}
	switch os.Args[1] {
	case "info":
		cmdInfo()
	case "check":
		cmdCheck()
	case "oauth-start":
		cmdOAuthStart()
	case "oauth-finish":
		cmdOAuthFinish()
	case "call":
		cmdCall()
	case "open-vault":
		cmdOpenVault()
	case "transcribe":
		cmdTranscribe()
	default:
		writeErr("Comando desconhecido: " + os.Args[1])
	}
}
