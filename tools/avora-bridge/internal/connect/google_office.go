package connect

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"mime/multipart"
	"net/textproto"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"time"
)

// Gmail organization, calendar editing, Docs, Slides, Sheets formatting, Tasks
// and Contacts editing, Drive comments.

func (g *Google) officeTools() []Tool {
	say := func(s string) func(Args) string { return func(Args) string { return s } }
	return []Tool{
		{Name: "gmail_organizar", Risk: Write, Summary: say("organizou e-mails"),
			Description: "Organiza e-mails: arquivar, marcar lido/não lido, estrela, importante, spam, lixeira (recuperável por 30 dias) ou etiquetas. Escolha por ids ou por busca do Gmail. Etiqueta que não existe é criada.",
			Params: gparams("", "ids:ls:Ids dos e-mails.", "busca:s:Aplica a todos os que a busca achar, em vez de ids.", "limite:i:Máximo com busca; padrão 100, até 500.",
				"acao:e=arquivar|caixa_de_entrada|lido|nao_lido|estrela|sem_estrela|importante|spam|nao_spam|lixeira|restaurar:", "adicionar:ls:Nomes de etiquetas.", "remover:ls:Nomes de etiquetas.")},
		{Name: "gmail_etiquetas", Risk: Read, Summary: say("etiquetas do Gmail"), Description: "Lista as etiquetas do Gmail com id.", Params: gparams("")},
		{Name: "gmail_baixar_anexos", Risk: Read, Summary: say("baixou anexos"), Description: "Baixa os anexos de um e-mail para o PC e devolve os caminhos.",
			Params: gparams("id", "id:s:Id do e-mail.", "nome:s:Só anexos cujo nome contém isto.", "destino:s:Pasta local; vazio = Downloads.")},

		{Name: "agenda_listas", Risk: Read, Summary: say("agendas"), Description: "Lista as agendas do dono (pessoais, compartilhadas, feriados) com id e permissão.", Params: gparams("")},
		{Name: "agenda_editar", Risk: Send, Summary: func(a Args) string { return "editou o evento " + a.Str("id") },
			Description: "Edita um compromisso pelo id: só muda os campos enviados. Mudando só o início, a duração é mantida. notificar=true avisa os convidados.",
			Params: gparams("id", append([]string{"id:s:", "titulo:s:", "inicio:s:AAAA-MM-DD HH:MM ou AAAA-MM-DD.", "fim:s:", "descricao:s:", "local:s:",
				"adicionar_convidados:ls:E-mails.", "remover_convidados:ls:E-mails.", "notificar:b:"}, eventExtras...)...)},
		{Name: "agenda_apagar", Risk: Delete, Summary: func(a Args) string { return "apagou o evento " + a.Str("id") }, Description: "Apaga um compromisso pelo id. Num evento recorrente, o id da ocorrência apaga só ela.",
			Params: gparams("id", "id:s:", "agenda:s:Nome ou id da agenda; vazio = principal.", "notificar:b:Avisa os convidados.")},
		{Name: "agenda_livre", Risk: Read, Summary: say("horários ocupados"), Description: "Mostra os horários ocupados do dono e de outras pessoas num período, para achar uma brecha.",
			Params: gparams("de,ate", "de:s:AAAA-MM-DD HH:MM.", "ate:s:AAAA-MM-DD HH:MM.", "agendas:ls:E-mails ou ids; vazio = a principal.")},

		{Name: "docs_ler", Risk: Read, Summary: say("leu um documento"), Description: "Lê um Documento Google em Markdown (títulos, listas, tabelas e links).", Params: gparams("id", "id:s:Id ou link.", "parte:i:")},
		{Name: "docs_criar", Risk: Write, Summary: func(a Args) string { return "criou o documento" + quoted(a.Str("titulo")) }, Description: "Cria um Documento Google formatado a partir de Markdown. Devolve id e link.",
			Params: gparams("titulo,conteudo", "titulo:s:", "conteudo:s:Markdown.", "pasta_id:s:Pasta do Drive.")},
		{Name: "docs_editar", Risk: Write, Summary: say("editou um documento"),
			Description: "Edita um Documento Google: acrescenta texto no fim, substitui trechos ou aplica requests da Docs API (estilos, tabelas, imagens). Índices vêm de docs_api_ler /v1/documents/ID.",
			Params:      gparams("id", "id:s:Id ou link.", "acrescentar:s:", "substituir:lo:Lista de {de, para}.", "requests:lo:Requests do documents.batchUpdate.")},

		{Name: "slides_ler", Risk: Read, Summary: say("leu uma apresentação"), Description: "Lê uma apresentação: texto de cada slide com os ids dos slides e elementos.", Params: gparams("id", "id:s:Id ou link.", "parte:i:")},
		{Name: "slides_criar", Risk: Write, Summary: func(a Args) string { return "criou a apresentação" + quoted(a.Str("titulo")) }, Description: "Cria uma apresentação com slides de título e corpo. Devolve id e link.",
			Params: gparams("titulo", "titulo:s:", "slides:lo:Lista de {titulo, corpo}.")},
		{Name: "slides_editar", Risk: Write, Summary: say("editou uma apresentação"), Description: "Edita uma apresentação: substitui textos ou aplica requests da Slides API (criar slide, imagem, forma, estilo).",
			Params: gparams("id", "id:s:Id ou link.", "substituir:lo:Lista de {de, para}.", "requests:lo:Requests do presentations.batchUpdate.")},

		{Name: "planilhas_abas", Risk: Read, Summary: say("abas da planilha"), Description: "Lista as abas de uma planilha com sheetId e tamanho (o sheetId é usado em planilhas_editar).", Params: gparams("planilha", "planilha:s:Id ou link.")},
		{Name: "planilhas_editar", Risk: Write, Summary: say("editou uma planilha"),
			Description: "Muda a estrutura e o visual de uma planilha com requests da Sheets API: addSheet, deleteSheet, repeatCell (formatação), mergeCells, addChart, setBasicFilter, addConditionalFormatRule, setDataValidation, sortRange, findReplace.",
			Params:      gparams("planilha,requests", "planilha:s:Id ou link.", "requests:lo:Requests do spreadsheets.batchUpdate.")},

		{Name: "tarefas_editar", Risk: Write, Summary: say("editou uma tarefa"), Description: "Edita uma tarefa do Google Tasks: título, notas, prazo ou reabrir uma concluída.",
			Params: gparams("id", "id:s:", "lista:s:Nome ou id; vazio = principal.", "titulo:s:", "notas:s:", "prazo:s:AAAA-MM-DD.", "reabrir:b:")},
		{Name: "tarefas_apagar", Risk: Delete, Summary: say("apagou uma tarefa"), Description: "Apaga uma tarefa do Google Tasks.", Params: gparams("id", "id:s:", "lista:s:Nome ou id; vazio = principal.")},

		{Name: "contatos_criar", Risk: Write, Summary: func(a Args) string { return "criou o contato" + quoted(a.Str("nome")) }, Description: "Cria um contato no Google Contatos.", Params: gparams("nome", contactProps...)},
		{Name: "contatos_editar", Risk: Write, Summary: say("editou um contato"), Description: "Edita um contato pelo id (people/...) de contatos_buscar. Cada campo enviado substitui o atual inteiro (enviar emails troca a lista toda).",
			Params: gparams("id", append([]string{"id:s:"}, contactProps...)...)},

		{Name: "drive_comentarios", Risk: Read, Summary: say("comentários do arquivo"), Description: "Lê os comentários e respostas de um arquivo do Drive.", Params: gparams("id", "id:s:Id ou link.")},
		{Name: "drive_comentar", Risk: Send, Summary: say("comentou num arquivo"), Description: "Comenta num arquivo do Drive, ou responde um comentário.",
			Params: gparams("id,texto", "id:s:Id ou link.", "texto:s:", "responder_a:s:Id do comentário.", "resolver:b:Marca como resolvido (com responder_a).")},
	}
}

var eventExtras = []string{"agenda:s:Nome ou id da agenda; vazio = principal.", "meet:b:Cria link do Google Meet.",
	"recorrencia:s:RRULE, ex.: FREQ=WEEKLY;BYDAY=MO;COUNT=10.", "lembrete_min:i:Lembrete N minutos antes.", "cor:s:Cor de 1 a 11."}

var contactProps = []string{"nome:s:", "sobrenome:s:", "emails:ls:", "telefones:ls:", "empresa:s:", "cargo:s:", "notas:s:"}

func (g *Google) office(ctx context.Context, env *Env, tool string, a Args) (string, error) {
	loc := env.zone()
	switch tool {
	case "gmail_etiquetas":
		ls, err := g.labels(ctx, env)
		if err != nil {
			return "", err
		}
		out := []string{}
		for _, l := range ls {
			out = append(out, l.Name+" [id "+l.ID+"]")
		}
		return strings.Join(out, "\n"), nil

	case "gmail_organizar":
		return g.organizeMail(ctx, env, a)

	case "gmail_baixar_anexos":
		id, err := a.Need("id")
		if err != nil {
			return "", err
		}
		var m gmailMessage
		if err := g.api(ctx, env, request{URL: g.gmailURL("/messages/" + url.PathEscape(id) + "?format=full")}, &m); err != nil {
			return "", err
		}
		saved := []string{}
		var walk func(gmailPart) error
		walk = func(p gmailPart) error {
			if p.Filename != "" && strings.Contains(strings.ToLower(p.Filename), strings.ToLower(a.Str("nome"))) {
				data := p.Body.Data
				if p.Body.AttachmentID != "" {
					var att struct {
						Data string `json:"data"`
					}
					if err := g.api(ctx, env, request{Big: true, URL: g.gmailURL("/messages/" + url.PathEscape(id) + "/attachments/" + url.PathEscape(p.Body.AttachmentID))}, &att); err != nil {
						return err
					}
					data = att.Data
				}
				dest, err := saveLocal(a.Str("destino"), p.Filename, []byte(decode64(data)))
				if err != nil {
					return err
				}
				saved = append(saved, dest)
			}
			for _, c := range p.Parts {
				if err := walk(c); err != nil {
					return err
				}
			}
			return nil
		}
		if err := walk(m.Payload); err != nil {
			return "", err
		}
		if len(saved) == 0 {
			return "Nenhum anexo encontrado nesse e-mail.", nil
		}
		return "Baixado:\n" + strings.Join(saved, "\n"), nil

	case "agenda_listas":
		cs, err := g.calendars(ctx, env)
		if err != nil {
			return "", err
		}
		out := []string{}
		for _, c := range cs {
			main := ""
			if c.Primary {
				main = " · principal"
			}
			out = append(out, fmt.Sprintf("%s · %s%s [id %s]", c.Summary, c.Role, main, c.ID))
		}
		return strings.Join(out, "\n"), nil

	case "agenda_editar", "agenda_apagar":
		id, err := a.Need("id")
		if err != nil {
			return "", err
		}
		base, err := g.eventsURL(ctx, env, a)
		if err != nil {
			return "", err
		}
		ev := base + "/" + url.PathEscape(id)
		send := "none"
		if a.Bool("notificar") {
			send = "all"
		}
		if tool == "agenda_apagar" {
			if err := g.api(ctx, env, request{Method: "DELETE", URL: ev + "?sendUpdates=" + send}, nil); err != nil {
				return "", err
			}
			return "Evento apagado.", nil
		}
		return g.editEvent(ctx, env, ev, send, a)

	case "agenda_livre":
		from, _, err := parseWhen(a.Str("de"), loc)
		if err != nil {
			return "", err
		}
		to, allDay, err := parseWhen(a.Str("ate"), loc)
		if err != nil {
			return "", err
		}
		if allDay {
			to = to.AddDate(0, 0, 1)
		}
		items := []map[string]string{}
		for _, c := range a.List("agendas") {
			items = append(items, map[string]string{"id": c})
		}
		if len(items) == 0 {
			items = append(items, map[string]string{"id": "primary"})
		}
		var r struct {
			Calendars map[string]struct {
				Busy []struct {
					Start time.Time `json:"start"`
					End   time.Time `json:"end"`
				} `json:"busy"`
				Errors []struct {
					Reason string `json:"reason"`
				} `json:"errors"`
			} `json:"calendars"`
		}
		if err := g.api(ctx, env, request{Method: "POST", URL: g.url(apisHost, "/calendar/v3/freeBusy"),
			Body: map[string]any{"timeMin": from.Format(time.RFC3339), "timeMax": to.Format(time.RFC3339), "timeZone": loc.String(), "items": items}}, &r); err != nil {
			return "", err
		}
		out := []string{}
		for _, it := range items {
			c := r.Calendars[it["id"]]
			line := it["id"] + ": "
			busy := []string{}
			for _, b := range c.Busy {
				busy = append(busy, b.Start.In(loc).Format("02/01 15:04")+"–"+b.End.In(loc).Format("02/01 15:04"))
			}
			switch {
			case len(c.Errors) > 0:
				line += "sem acesso (" + c.Errors[0].Reason + ")"
			case len(busy) == 0:
				line += "livre no período todo"
			default:
				line += "ocupado " + strings.Join(busy, ", ")
			}
			out = append(out, line)
		}
		return strings.Join(out, "\n"), nil

	case "docs_ler", "slides_ler", "docs_editar", "slides_editar", "drive_comentarios", "drive_comentar":
		id := driveID(a.Str("id"))
		if id == "" {
			return "", errors.New("falta o argumento id")
		}
		return g.fileOp(ctx, env, tool, id, a)

	case "docs_criar":
		title, err := a.Need("titulo")
		if err != nil {
			return "", err
		}
		meta := map[string]any{"name": title, "mimeType": gDoc}
		if p := driveID(a.Str("pasta_id")); p != "" {
			meta["parents"] = []string{p}
		}
		body, ctype := related(meta, "text/markdown; charset=UTF-8", []byte(a.Str("conteudo")))
		var f driveFile
		if err := g.api(ctx, env, request{Method: "POST", URL: g.url(apisHost, "/upload/drive/v3/files?uploadType=multipart&supportsAllDrives=true&fields=id,name,webViewLink"), Body: body, ContentType: ctype}, &f); err != nil {
			return "", err
		}
		return fmt.Sprintf("Documento criado: %s (id %s)\n%s", f.Name, f.ID, f.WebViewLink), nil

	case "slides_criar":
		return g.newSlides(ctx, env, a)

	case "planilhas_abas":
		id := sheetID(a.Str("planilha"))
		if id == "" {
			return "", errors.New("falta o argumento planilha")
		}
		return g.getText(ctx, env, g.url(sheetsHost, "/v4/spreadsheets/"+url.PathEscape(id)+"?fields=properties.title,sheets.properties(sheetId,title,hidden,gridProperties)"))

	case "planilhas_editar":
		id := sheetID(a.Str("planilha"))
		reqs, err := objects(a["requests"])
		if err != nil || id == "" || len(reqs) == 0 {
			return "", errors.New("envie planilha e requests (lista de objetos)")
		}
		return g.postText(ctx, env, g.url(sheetsHost, "/v4/spreadsheets/"+url.PathEscape(id)+":batchUpdate"), map[string]any{"requests": reqs})

	case "contatos_criar", "contatos_editar":
		return g.saveContact(ctx, env, tool, a)
	}
	return "", fmt.Errorf("ferramenta desconhecida %s", tool)
}

func (g *Google) getText(ctx context.Context, env *Env, u string) (string, error) {
	data, err := g.raw(ctx, env, request{URL: u})
	return compactJSON(data), err
}

func (g *Google) postText(ctx context.Context, env *Env, u string, body any) (string, error) {
	data, err := g.raw(ctx, env, request{Method: "POST", URL: u, Body: body})
	return compactJSON(data), err
}

// objects accepts a list of objects, also as JSON text.
func objects(v any) ([]map[string]any, error) {
	if s, ok := v.(string); ok {
		if strings.TrimSpace(s) == "" {
			return nil, nil
		}
		var out []map[string]any
		return out, json.Unmarshal([]byte(s), &out)
	}
	list, ok := v.([]any)
	if !ok {
		if v == nil {
			return nil, nil
		}
		return nil, errors.New("esperava uma lista de objetos")
	}
	out := []map[string]any{}
	for _, x := range list {
		m, ok := x.(map[string]any)
		if !ok {
			return nil, errors.New("esperava uma lista de objetos")
		}
		out = append(out, m)
	}
	return out, nil
}

// related builds a multipart/related upload: JSON metadata plus content.
func related(meta any, ctype string, content []byte) ([]byte, string) {
	var buf bytes.Buffer
	w := multipart.NewWriter(&buf)
	mj, _ := json.Marshal(meta)
	p, _ := w.CreatePart(textproto.MIMEHeader{"Content-Type": {"application/json; charset=UTF-8"}})
	p.Write(mj)
	p, _ = w.CreatePart(textproto.MIMEHeader{"Content-Type": {ctype}})
	p.Write(content)
	w.Close()
	return buf.Bytes(), "multipart/related; boundary=" + w.Boundary()
}

// saveLocal writes a downloaded file without replacing an existing one. The
// name comes from outside, so only its last element is used.
func saveLocal(dir, name string, data []byte) (string, error) {
	if dir == "" {
		home, _ := os.UserHomeDir()
		dir = filepath.Join(home, "Downloads")
	}
	if err := os.MkdirAll(dir, 0o755); err != nil {
		return "", err
	}
	name = strings.Map(func(r rune) rune {
		if r < 32 || strings.ContainsRune(`/\:*?"<>|`, r) {
			return '_'
		}
		return r
	}, name)
	if name = strings.Trim(name, ". "); name == "" {
		name = "arquivo"
	}
	ext := filepath.Ext(name)
	for i := 1; i < 1000; i++ {
		try := name
		if i > 1 {
			try = fmt.Sprintf("%s (%d)%s", strings.TrimSuffix(name, ext), i, ext)
		}
		f, err := os.OpenFile(filepath.Join(dir, try), os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0o644)
		if errors.Is(err, os.ErrExist) {
			continue
		}
		if err != nil {
			return "", err
		}
		_, err = f.Write(data)
		if cerr := f.Close(); err == nil {
			err = cerr
		}
		return f.Name(), err
	}
	return "", errors.New("já existem arquivos demais com esse nome")
}

// ── Gmail ───────────────────────────────────────────────────────

type gmailLabel struct {
	ID   string `json:"id"`
	Name string `json:"name"`
}

func (g *Google) labels(ctx context.Context, env *Env) ([]gmailLabel, error) {
	var r struct {
		Labels []gmailLabel `json:"labels"`
	}
	err := g.api(ctx, env, request{URL: g.gmailURL("/labels")}, &r)
	return r.Labels, err
}

// mailActions maps an action to the labels it adds and removes.
var mailActions = map[string][2][]string{
	"arquivar": {nil, {"INBOX"}}, "caixa_de_entrada": {{"INBOX"}, nil}, "lido": {nil, {"UNREAD"}}, "nao_lido": {{"UNREAD"}, nil},
	"estrela": {{"STARRED"}, nil}, "sem_estrela": {nil, {"STARRED"}}, "importante": {{"IMPORTANT"}, nil},
	"spam": {{"SPAM"}, {"INBOX"}}, "nao_spam": {{"INBOX"}, {"SPAM"}}, "lixeira": {{"TRASH"}, {"INBOX"}}, "restaurar": {{"INBOX"}, {"TRASH"}},
}

func (g *Google) organizeMail(ctx context.Context, env *Env, a Args) (string, error) {
	add, remove := []string{}, []string{}
	if s := a.Str("acao"); s != "" {
		m, ok := mailActions[s]
		if !ok {
			return "", fmt.Errorf("acao desconhecida: %s", s)
		}
		add, remove = append(add, m[0]...), append(remove, m[1]...)
	}
	wantAdd, wantRemove := a.List("adicionar"), a.List("remover")
	if len(add)+len(remove)+len(wantAdd)+len(wantRemove) == 0 {
		return "", errors.New("diga a acao ou as etiquetas")
	}
	ids := a.List("ids")
	if len(ids) == 0 {
		q := a.Str("busca")
		if q == "" {
			return "", errors.New("diga ids ou busca")
		}
		v := url.Values{"q": {q}, "maxResults": {fmt.Sprint(a.Int("limite", 100, 1, 500))}}
		if s := a.Str("acao"); s == "restaurar" || s == "nao_spam" {
			v.Set("includeSpamTrash", "true")
		}
		var r struct {
			Messages []struct {
				ID string `json:"id"`
			} `json:"messages"`
		}
		if err := g.api(ctx, env, request{URL: g.gmailURL("/messages?" + v.Encode())}, &r); err != nil {
			return "", err
		}
		for _, m := range r.Messages {
			ids = append(ids, m.ID)
		}
		if len(ids) == 0 {
			return "Nenhum e-mail nessa busca.", nil
		}
	}
	if len(ids) > 1000 {
		return "", errors.New("no máximo 1000 e-mails por vez")
	}
	if len(wantAdd)+len(wantRemove) > 0 {
		have, err := g.labels(ctx, env)
		if err != nil {
			return "", err
		}
		find := func(n string) string {
			for _, l := range have {
				if l.ID == n || strings.EqualFold(l.Name, n) {
					return l.ID
				}
			}
			return ""
		}
		for _, n := range wantRemove {
			id := find(n)
			if id == "" {
				return "", fmt.Errorf("a etiqueta %q não existe", n)
			}
			remove = append(remove, id)
		}
		for _, n := range wantAdd {
			id := find(n)
			if id == "" {
				var l gmailLabel
				if err := g.api(ctx, env, request{Method: "POST", URL: g.gmailURL("/labels"), Body: map[string]string{"name": n}}, &l); err != nil {
					return "", err
				}
				id = l.ID
			}
			add = append(add, id)
		}
	}
	if err := g.api(ctx, env, request{Method: "POST", URL: g.gmailURL("/messages/batchModify"),
		Body: map[string]any{"ids": ids, "addLabelIds": add, "removeLabelIds": remove}}, nil); err != nil {
		return "", err
	}
	return fmt.Sprintf("Pronto: %d e-mail(s) atualizados.", len(ids)), nil
}

// mailFiles wraps a text body and local files in a multipart/mixed message;
// it returns the content headers and the body.
func mailFiles(textType, body string, paths []string) (string, []byte, error) {
	var buf bytes.Buffer
	w := multipart.NewWriter(&buf)
	part := func(h textproto.MIMEHeader, data []byte) {
		h.Set("Content-Transfer-Encoding", "base64")
		p, _ := w.CreatePart(h)
		p.Write([]byte(wrap76(data)))
	}
	part(textproto.MIMEHeader{"Content-Type": {textType}}, []byte(body))
	total := 0
	for _, p := range paths {
		p = strings.Trim(strings.TrimSpace(p), `"`)
		data, err := os.ReadFile(p)
		if err != nil {
			return "", nil, fmt.Errorf("não consegui ler o anexo %s", p)
		}
		if total += len(data); total > 25<<20 {
			return "", nil, errors.New("os anexos passam de 25 MB; envie pelo Drive e mande o link")
		}
		name := mimeWord(filepath.Base(p))
		part(textproto.MIMEHeader{"Content-Type": {mimeOf(p)}, "Content-Disposition": {`attachment; filename="` + name + `"`}}, data)
	}
	w.Close()
	return "multipart/mixed; boundary=" + w.Boundary(), buf.Bytes(), nil
}

func wrap76(data []byte) string {
	enc := base64.StdEncoding.EncodeToString(data)
	var b strings.Builder
	for len(enc) > 76 {
		b.WriteString(enc[:76] + "\r\n")
		enc = enc[76:]
	}
	b.WriteString(enc)
	return b.String()
}

// ── Calendar ────────────────────────────────────────────────────

type calInfo struct {
	ID      string `json:"id"`
	Summary string `json:"summary"`
	Role    string `json:"accessRole"`
	Primary bool   `json:"primary"`
}

func (g *Google) calendars(ctx context.Context, env *Env) ([]calInfo, error) {
	var r struct {
		Items []calInfo `json:"items"`
	}
	err := g.api(ctx, env, request{URL: g.url(apisHost, "/calendar/v3/users/me/calendarList?maxResults=250")}, &r)
	return r.Items, err
}

// eventsURL is the events collection of the calendar the call names.
func (g *Google) eventsURL(ctx context.Context, env *Env, a Args) (string, error) {
	id := orStr(a.Str("agenda"), "primary")
	if id != "primary" && !strings.Contains(id, "@") {
		cs, err := g.calendars(ctx, env)
		if err != nil {
			return "", err
		}
		names, found := []string{}, ""
		for _, c := range cs {
			names = append(names, c.Summary)
			if strings.EqualFold(c.Summary, id) || c.ID == id {
				found = c.ID
			}
		}
		if found == "" {
			return "", fmt.Errorf("não achei a agenda %q; existem: %s", id, strings.Join(names, ", "))
		}
		id = found
	}
	return g.url(apisHost, "/calendar/v3/calendars/"+url.PathEscape(id)+"/events"), nil
}

// eventOptions fills the optional fields shared by creating and editing.
func eventOptions(ev map[string]any, a Args, now time.Time) {
	if a.Bool("meet") {
		ev["conferenceData"] = map[string]any{"createRequest": map[string]any{"requestId": fmt.Sprintf("solas-%d", now.UnixNano()),
			"conferenceSolutionKey": map[string]string{"type": "hangoutsMeet"}}}
	}
	if s := a.Str("recorrencia"); s != "" {
		if !strings.HasPrefix(s, "RRULE:") {
			s = "RRULE:" + s
		}
		ev["recurrence"] = []string{s}
	}
	if a["lembrete_min"] != nil {
		ev["reminders"] = map[string]any{"useDefault": false, "overrides": []map[string]any{{"method": "popup", "minutes": a.Int("lembrete_min", 10, 0, 40320)}}}
	}
	if s := a.Str("cor"); s != "" {
		ev["colorId"] = s
	}
}

func calStamp(t time.Time, allDay bool, loc *time.Location) map[string]any {
	// The unused form is cleared: a PATCH would otherwise keep both.
	if allDay {
		return map[string]any{"date": t.Format("2006-01-02"), "dateTime": nil, "timeZone": nil}
	}
	return map[string]any{"dateTime": t.Format(time.RFC3339), "timeZone": loc.String(), "date": nil}
}

func (g *Google) editEvent(ctx context.Context, env *Env, ev, send string, a Args) (string, error) {
	loc := env.zone()
	var cur struct {
		Start     calTime          `json:"start"`
		End       calTime          `json:"end"`
		Attendees []map[string]any `json:"attendees"`
	}
	if err := g.api(ctx, env, request{URL: ev}, &cur); err != nil {
		return "", err
	}
	body := map[string]any{}
	for arg, field := range map[string]string{"titulo": "summary", "descricao": "description", "local": "location"} {
		if s := a.Str(arg); s != "" {
			body[field] = s
		}
	}
	read := func(c calTime) (time.Time, bool, error) {
		if c.Date != "" {
			t, err := time.ParseInLocation("2006-01-02", c.Date, loc)
			return t, true, err
		}
		t, err := time.Parse(time.RFC3339, c.DateTime)
		return t.In(loc), false, err
	}
	if a.Str("inicio") != "" || a.Str("fim") != "" {
		start, allDay, err := read(cur.Start)
		if err != nil {
			return "", err
		}
		end, _, err := read(cur.End)
		if err != nil {
			return "", err
		}
		length := end.Sub(start)
		if s := a.Str("inicio"); s != "" {
			was := allDay
			if start, allDay, err = parseWhen(s, loc); err != nil {
				return "", err
			}
			switch {
			case allDay && was:
				end = start.AddDate(0, 0, int((length+12*time.Hour)/(24*time.Hour)))
			case allDay:
				end = start.AddDate(0, 0, 1)
			case was:
				end = start.Add(time.Hour)
			default:
				end = start.Add(length)
			}
		}
		if s := a.Str("fim"); s != "" {
			e, eAll, err := parseWhen(s, loc)
			if err != nil {
				return "", err
			}
			if eAll != allDay {
				return "", errors.New("início e fim precisam ser os dois com hora ou os dois só com data")
			}
			if end = e; eAll {
				end = e.AddDate(0, 0, 1)
			}
		}
		if !end.After(start) {
			return "", errors.New("o fim precisa ser depois do início")
		}
		body["start"], body["end"] = calStamp(start, allDay, loc), calStamp(end, allDay, loc)
	}
	add, del := a.List("adicionar_convidados"), a.List("remover_convidados")
	if len(add)+len(del) > 0 {
		list := []map[string]any{}
		has := func(l []string, m map[string]any) bool {
			for _, e := range l {
				if strings.EqualFold(e, fmt.Sprint(m["email"])) {
					return true
				}
			}
			return false
		}
		for _, m := range cur.Attendees {
			if !has(del, m) && !has(add, m) {
				list = append(list, m)
			}
		}
		for _, e := range add {
			list = append(list, map[string]any{"email": e})
		}
		body["attendees"] = list
	}
	eventOptions(body, a, env.now())
	if len(body) == 0 {
		return "", errors.New("diga o que mudar no evento")
	}
	var out struct {
		Summary string  `json:"summary"`
		Start   calTime `json:"start"`
		Link    string  `json:"htmlLink"`
		Meet    string  `json:"hangoutLink"`
	}
	if err := g.api(ctx, env, request{Method: "PATCH", URL: ev + "?conferenceDataVersion=1&sendUpdates=" + send, Body: body}, &out); err != nil {
		return "", err
	}
	return strings.TrimSpace(fmt.Sprintf("Atualizado: %s em %s\n%s\n%s", out.Summary, out.Start.text(loc), out.Link, out.Meet)), nil
}

// ── Docs, Slides and Drive comments ─────────────────────────────

// replaceRequests turns {de, para} pairs into replaceAllText requests.
func replaceRequests(v any) ([]map[string]any, error) {
	pairs, err := objects(v)
	if err != nil {
		return nil, err
	}
	out := []map[string]any{}
	for _, p := range pairs {
		from, _ := p["de"].(string)
		to, _ := p["para"].(string)
		if from == "" {
			return nil, errors.New("cada substituição precisa de «de» e «para»")
		}
		out = append(out, map[string]any{"replaceAllText": map[string]any{"containsText": map[string]any{"text": from, "matchCase": true}, "replaceText": to}})
	}
	return out, nil
}

func (g *Google) fileOp(ctx context.Context, env *Env, tool, id string, a Args) (string, error) {
	pid := url.PathEscape(id)
	switch tool {
	case "docs_ler":
		data, err := g.raw(ctx, env, request{URL: g.url(apisHost, "/drive/v3/files/"+pid+"/export?mimeType=text%2Fmarkdown")})
		if err != nil {
			return "", err
		}
		return withPart("Documento "+id, strings.ToValidUTF8(string(data), "?"), a.Int("parte", 1, 1, 1000)), nil

	case "docs_editar", "slides_editar":
		reqs, err := replaceRequests(a["substituir"])
		if err != nil {
			return "", err
		}
		more, err := objects(a["requests"])
		if err != nil {
			return "", err
		}
		reqs = append(reqs, more...)
		host := "https://slides.googleapis.com"
		target := "/v1/presentations/" + pid + ":batchUpdate"
		if tool == "docs_editar" {
			host, target = "https://docs.googleapis.com", "/v1/documents/"+pid+":batchUpdate"
			if s, _ := a["acrescentar"].(string); s != "" {
				reqs = append(reqs, map[string]any{"insertText": map[string]any{"text": s, "endOfSegmentLocation": map[string]any{}}})
			}
		}
		if len(reqs) == 0 {
			return "", errors.New("diga o que mudar")
		}
		out, err := g.postText(ctx, env, g.url(host, target), map[string]any{"requests": reqs})
		if err != nil {
			return "", err
		}
		return "Pronto. " + cut(out, 1500), nil

	case "slides_ler":
		type text struct {
			Elements []struct {
				Run struct {
					Content string `json:"content"`
				} `json:"textRun"`
			} `json:"textElements"`
		}
		var p struct {
			Title  string `json:"title"`
			Slides []struct {
				ID       string `json:"objectId"`
				Elements []struct {
					ID    string `json:"objectId"`
					Shape struct {
						Text text `json:"text"`
					} `json:"shape"`
					Table struct {
						Rows []struct {
							Cells []struct {
								Text text `json:"text"`
							} `json:"tableCells"`
						} `json:"tableRows"`
					} `json:"table"`
				} `json:"pageElements"`
			} `json:"slides"`
		}
		if err := g.api(ctx, env, request{URL: g.url("https://slides.googleapis.com", "/v1/presentations/"+pid)}, &p); err != nil {
			return "", err
		}
		join := func(t text) string {
			var b strings.Builder
			for _, e := range t.Elements {
				b.WriteString(e.Run.Content)
			}
			return strings.TrimSpace(b.String())
		}
		var b strings.Builder
		for i, s := range p.Slides {
			fmt.Fprintf(&b, "Slide %d [%s]\n", i+1, s.ID)
			for _, e := range s.Elements {
				if t := join(e.Shape.Text); t != "" {
					fmt.Fprintf(&b, "- [%s] %s\n", e.ID, t)
				}
				for _, r := range e.Table.Rows {
					cells := []string{}
					for _, c := range r.Cells {
						cells = append(cells, join(c.Text))
					}
					fmt.Fprintf(&b, "- [%s] %s\n", e.ID, strings.Join(cells, " | "))
				}
			}
		}
		return withPart(p.Title, b.String(), a.Int("parte", 1, 1, 1000)), nil

	case "drive_comentarios":
		return g.getText(ctx, env, g.url(apisHost, "/drive/v3/files/"+pid+"/comments?pageSize=100&fields=comments(id,author/displayName,content,createdTime,resolved,quotedFileContent/value,replies(author/displayName,content,createdTime))"))

	case "drive_comentar":
		body := map[string]any{"content": a.Str("texto")}
		target := "/drive/v3/files/" + pid + "/comments"
		if c := a.Str("responder_a"); c != "" {
			target += "/" + url.PathEscape(c) + "/replies"
			if a.Bool("resolver") {
				body["action"] = "resolve"
			}
		}
		if err := g.api(ctx, env, request{Method: "POST", URL: g.url(apisHost, target+"?fields=id"), Body: body}, nil); err != nil {
			return "", err
		}
		return "Comentário publicado.", nil
	}
	return "", fmt.Errorf("ferramenta desconhecida %s", tool)
}

func (g *Google) newSlides(ctx context.Context, env *Env, a Args) (string, error) {
	title, err := a.Need("titulo")
	if err != nil {
		return "", err
	}
	list, err := objects(a["slides"])
	if err != nil {
		return "", err
	}
	const host = "https://slides.googleapis.com"
	var p struct {
		ID     string `json:"presentationId"`
		Slides []struct {
			ID string `json:"objectId"`
		} `json:"slides"`
	}
	if err := g.api(ctx, env, request{Method: "POST", URL: g.url(host, "/v1/presentations"), Body: map[string]string{"title": title}}, &p); err != nil {
		return "", err
	}
	msg := fmt.Sprintf("Apresentação criada: %s (id %s)\nhttps://docs.google.com/presentation/d/%s/edit", title, p.ID, p.ID)
	if len(list) == 0 {
		return msg, nil
	}
	reqs := []map[string]any{}
	for i, s := range list {
		sid := fmt.Sprintf("solas_slide_%d", i)
		maps := []map[string]any{}
		texts := []map[string]any{}
		for _, f := range [][2]string{{"titulo", "TITLE"}, {"corpo", "BODY"}} {
			oid := sid + "_" + f[0]
			maps = append(maps, map[string]any{"layoutPlaceholder": map[string]any{"type": f[1], "index": 0}, "objectId": oid})
			if t := (Args(s)).Str(f[0]); t != "" {
				texts = append(texts, map[string]any{"insertText": map[string]any{"objectId": oid, "text": t}})
			}
		}
		reqs = append(reqs, map[string]any{"createSlide": map[string]any{"objectId": sid,
			"slideLayoutReference": map[string]string{"predefinedLayout": "TITLE_AND_BODY"}, "placeholderIdMappings": maps}})
		reqs = append(reqs, texts...)
	}
	// The new deck starts with an empty title slide.
	for _, s := range p.Slides {
		reqs = append(reqs, map[string]any{"deleteObject": map[string]string{"objectId": s.ID}})
	}
	if err := g.api(ctx, env, request{Method: "POST", URL: g.url(host, "/v1/presentations/"+url.PathEscape(p.ID)+":batchUpdate"), Body: map[string]any{"requests": reqs}}, nil); err != nil {
		return msg + "\nOs slides não foram preenchidos: " + explainGoogle("slides_criar", err).Error(), nil
	}
	return fmt.Sprintf("%s\nCom %d slides.", msg, len(list)), nil
}

// ── Contacts ────────────────────────────────────────────────────

func (g *Google) saveContact(ctx context.Context, env *Env, tool string, a Args) (string, error) {
	body := map[string]any{}
	values := func(l []string) []map[string]string {
		out := []map[string]string{}
		for _, v := range l {
			out = append(out, map[string]string{"value": v})
		}
		return out
	}
	if a.Str("nome")+a.Str("sobrenome") != "" {
		body["names"] = []map[string]string{{"givenName": a.Str("nome"), "familyName": a.Str("sobrenome")}}
	}
	if l := a.List("emails"); len(l) > 0 {
		body["emailAddresses"] = values(l)
	}
	if l := a.List("telefones"); len(l) > 0 {
		body["phoneNumbers"] = values(l)
	}
	if a.Str("empresa")+a.Str("cargo") != "" {
		body["organizations"] = []map[string]string{{"name": a.Str("empresa"), "title": a.Str("cargo")}}
	}
	if s := a.Str("notas"); s != "" {
		body["biographies"] = []map[string]string{{"value": s}}
	}
	if len(body) == 0 {
		return "", errors.New("diga os dados do contato")
	}
	var r struct {
		Name string `json:"resourceName"`
		Etag string `json:"etag"`
	}
	if tool == "contatos_criar" {
		if err := g.api(ctx, env, request{Method: "POST", URL: g.url(peopleHost, "/v1/people:createContact"), Body: body}, &r); err != nil {
			return "", err
		}
		return "Contato criado [id " + r.Name + "]", nil
	}
	id := a.Str("id")
	if !strings.HasPrefix(id, "people/") || strings.ContainsAny(id[7:], "/?#:.") {
		return "", errors.New("id inválido; use o id people/... de contatos_buscar")
	}
	fields := []string{}
	for k := range body {
		fields = append(fields, k)
	}
	mask := strings.Join(fields, ",")
	if err := g.api(ctx, env, request{URL: g.url(peopleHost, "/v1/"+id+"?personFields="+mask)}, &r); err != nil {
		return "", err
	}
	body["etag"] = r.Etag
	if err := g.api(ctx, env, request{Method: "PATCH", URL: g.url(peopleHost, "/v1/"+id+":updateContact?updatePersonFields="+mask), Body: body}, nil); err != nil {
		return "", err
	}
	return "Contato atualizado.", nil
}
