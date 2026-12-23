package connect

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/url"
	"strings"
)

// Each Google product is its own app in Solas (@gmail, @drive, @agenda...),
// with only its own tools. All of them run on the accounts of the single
// "google" login (Info.Via), so nothing has to be connected again.

const adsVersion = "v26"

// gapp describes one product. Prefix starts every tool name of the app.
type gapp struct {
	Kind, Name, Prefix, API, Description string
	// Bases are the URL prefixes the generic API tools may call; the first
	// one completes a bare path. The access token never leaves them.
	Bases []string
	// Guide teaches the generic tools where this API's paths start.
	Guide string
}

var googleApps = []gapp{
	{"gmail", "Gmail", "gmail_", "Gmail API", "E-mails: buscar, ler, responder, anexos, etiquetas, filtros e organização da caixa.",
		[]string{gmailHost + "/gmail/v1/"}, "/gmail/v1/users/me/... (settings/filters, settings/vacation, labels, threads, history)"},
	{"drive", "Google Drive", "drive_", "Google Drive API", "Arquivos e pastas: buscar, ler, enviar, baixar, organizar, compartilhar, comentar e versões.",
		[]string{apisHost + "/drive/v3/", "https://driveactivity.googleapis.com/v2/"}, "/drive/v3/... (files/ID/permissions, files/ID/revisions, files/ID/comments, drives, about?fields=*)"},
	{"docs", "Google Docs", "docs_", "Google Docs API", "Documentos: ler, criar com formatação e editar.",
		[]string{"https://docs.googleapis.com/v1/"}, "/v1/documents/ID"},
	{"planilhas", "Google Planilhas", "planilhas_", "Google Sheets API", "Planilhas: ler, escrever, criar, formatar, gráficos, filtros e abas.",
		[]string{sheetsHost + "/v4/"}, "/v4/spreadsheets/ID (values/A1:B2, values:batchGet, :batchUpdate)"},
	{"slides", "Google Slides", "slides_", "Google Slides API", "Apresentações: ler, criar e editar slides.",
		[]string{"https://slides.googleapis.com/v1/"}, "/v1/presentations/ID (pages/PAGEID/thumbnail)"},
	{"agenda", "Google Agenda", "agenda_", "Google Calendar API", "Compromissos: ver, criar, editar, apagar, convidados, Meet, recorrência e horários livres.",
		[]string{apisHost + "/calendar/v3/"}, "/calendar/v3/... (users/me/calendarList, calendars/primary/events, calendars/ID/acl, users/me/settings)"},
	{"tarefas", "Google Tarefas", "tarefas_", "Google Tasks API", "Tarefas do Google Tasks: listar, criar, editar, concluir e apagar.",
		[]string{apisHost + "/tasks/v1/"}, "/tasks/v1/users/@me/lists e /tasks/v1/lists/LISTA/tasks"},
	{"contatos", "Google Contatos", "contatos_", "People API", "Contatos: buscar, criar, editar e grupos.",
		[]string{peopleHost + "/v1/"}, "/v1/people/me/connections?personFields=names,emailAddresses,phoneNumbers, /v1/contactGroups, /v1/otherContacts"},
	{"youtube", "YouTube", "youtube_", "YouTube Data API v3", "Vídeos e canal: buscar, publicar, editar, comentários, playlists e estatísticas do YouTube Analytics.",
		[]string{apisHost + "/youtube/v3/", "https://youtubeanalytics.googleapis.com/v2/"}, "/youtube/v3/... (playlists, playlistItems, commentThreads, subscriptions, captions, liveBroadcasts)"},
	{"forms", "Google Forms", "forms_", "Google Forms API", "Formulários: criar, ler e ver respostas.",
		[]string{"https://forms.googleapis.com/v1/"}, "/v1/forms/ID (responses, :batchUpdate, :setPublishSettings)"},
	{"meet", "Google Meet", "meet_", "Google Meet API", "Reuniões: criar sala, histórico, participantes, gravações e transcrições.",
		[]string{"https://meet.googleapis.com/v2/"}, "/v2/spaces/CODIGO, /v2/conferenceRecords/ID/transcripts/ID/entries"},
	{"searchconsole", "Search Console", "searchconsole_", "Google Search Console API", "Desempenho dos sites na busca do Google, indexação e sitemaps.",
		[]string{"https://searchconsole.googleapis.com/"}, "/webmasters/v3/sites, /webmasters/v3/sites/SITE_CODIFICADO/sitemaps, /v1/urlInspection/index:inspect"},
	{"analytics", "Google Analytics", "analytics_", "Google Analytics Data API e Google Analytics Admin API", "GA4: propriedades, relatórios e usuários em tempo real.",
		[]string{"https://analyticsadmin.googleapis.com/v1beta/", "https://analyticsdata.googleapis.com/v1beta/"}, "/v1beta/properties/ID/... (keyEvents, dataStreams, customDimensions). Relatórios usam a URL completa https://analyticsdata.googleapis.com/v1beta/..."},
	{"googleads", "Google Ads", "ads_", "Google Ads API", "Contas, campanhas, anúncios, palavras-chave e métricas do Google Ads.",
		[]string{"https://googleads.googleapis.com/" + adsVersion + "/"}, "/" + adsVersion + "/customers/ID/... (campaigns:mutate, adGroupAds:mutate, campaignBudgets:mutate). Contas sob MCC: passe login_customer_id. Alterações podem gastar dinheiro"},
	{"meunegocio", "Perfil da Empresa", "negocio_", "My Business Account Management API, My Business Business Information API, Google My Business API e Business Profile Performance API", "Google Meu Negócio: locais, avaliações e respostas, postagens e desempenho.",
		[]string{"https://mybusinessbusinessinformation.googleapis.com/v1/", "https://mybusinessaccountmanagement.googleapis.com/v1/", "https://mybusiness.googleapis.com/v4/", "https://businessprofileperformance.googleapis.com/v1/"},
		"/v1/locations/ID?readMask=...; postagens e fotos usam a URL completa https://mybusiness.googleapis.com/v4/accounts/A/locations/L/localPosts; desempenho, https://businessprofileperformance.googleapis.com/v1/locations/L:getDailyMetricsTimeSeries"},
	{"tagmanager", "Tag Manager", "gtm_", "Tag Manager API", "Google Tag Manager: contêineres, tags, acionadores, variáveis e publicação.",
		[]string{"https://tagmanager.googleapis.com/tagmanager/v2/"}, "/tagmanager/v2/accounts/A/containers/C/workspaces/W/tags (triggers, variables, :create_version; versions/V:publish)"},
	{"fotos", "Google Fotos", "fotos_", "Photos Library API e Google Photos Picker API", "Google Fotos: escolher fotos da galeria para baixar e enviar novas. O Google só libera o que o dono escolhe ou o que o Solas enviou.",
		[]string{"https://photoslibrary.googleapis.com/v1/", "https://photospicker.googleapis.com/v1/"}, "/v1/albums e /v1/mediaItems (só o que o Solas criou)"},
	{"blogger", "Blogger", "blogger_", "Blogger API v3", "Blogs do Blogger: posts, páginas e comentários.",
		[]string{"https://blogger.googleapis.com/v3/"}, "/v3/users/self/blogs, /v3/blogs/ID/posts"},
	{"adsense", "AdSense", "adsense_", "AdSense Management API", "Ganhos, relatórios e pagamentos do AdSense.",
		[]string{"https://adsense.googleapis.com/v2/"}, "/v2/accounts, /v2/accounts/pub-X/payments, /v2/accounts/pub-X/reports:generate?dateRange=LAST_30_DAYS&metrics=ESTIMATED_EARNINGS&dimensions=DATE"},
	{"classroom", "Google Sala de Aula", "classroom_", "Google Classroom API", "Turmas, atividades, avisos e entregas do Google Sala de Aula.",
		[]string{"https://classroom.googleapis.com/v1/"}, "/v1/courses, /v1/courses/ID/courseWork, /v1/courses/ID/announcements"},
}

func appOfTool(tool string) (gapp, bool) {
	for _, p := range googleApps {
		if strings.HasPrefix(tool, p.Prefix) {
			return p, true
		}
	}
	return gapp{}, false
}

// GoogleApp shows one product of the shared Google login as its own app.
type GoogleApp struct {
	*Google
	app gapp
}

// GoogleApps lists every product as a connector over g.
func GoogleApps(g *Google) []Connector {
	out := []Connector{}
	for _, p := range googleApps {
		out = append(out, &GoogleApp{Google: g, app: p})
	}
	return out
}

func (x *GoogleApp) Info() Info {
	return Info{Kind: x.app.Kind, Name: x.app.Name, Auth: "oauth", Category: "Google", Via: "google", Ready: true,
		Description: x.app.Description,
		Help:        "Usa o login do Google. Se faltar permissão, abra Google em Conexões e clique em Reconectar. API no Google Cloud: " + x.app.API + "."}
}

func (x *GoogleApp) Tools() []Tool {
	out := []Tool{}
	for _, t := range x.Google.Tools() {
		if strings.HasPrefix(t.Name, x.app.Prefix) {
			out = append(out, t)
		}
	}
	return out
}

func (x *GoogleApp) Call(ctx context.Context, env *Env, tool string, a Args) (string, error) {
	if !strings.HasPrefix(tool, x.app.Prefix) {
		return "", fmt.Errorf("%s não é uma ferramenta de %s", tool, x.app.Name)
	}
	return x.Google.Call(ctx, env, tool, a)
}

// ── Generic access: any method of the app's REST API ────────────

func (p gapp) apiTools() []Tool {
	where := "Caminhos: " + p.Guide + "."
	props := []string{"caminho:s:Caminho da API ou URL completa.", "consulta:o:Parâmetros da URL; lista repete o parâmetro."}
	if p.Kind == "googleads" {
		props = append(props, "login_customer_id:s:Id da conta administradora (MCC), se houver.")
	}
	return []Tool{
		{Name: p.Prefix + "api_ler", Risk: Read,
			Description: "Leitura (GET) de qualquer recurso da API oficial do " + p.Name + ", quando não houver ferramenta pronta. " + where,
			Params:      gparams("caminho", props...),
			Summary:     func(a Args) string { return "leu " + cut(a.Str("caminho"), 120) }},
		{Name: p.Prefix + "api", Risk: Delete,
			Description: "Altera qualquer recurso pela API oficial do " + p.Name + " (POST, PUT, PATCH ou DELETE), quando não houver ferramenta pronta. Confirme com o dono antes de apagar, publicar ou gastar. " + where,
			Params:      gparams("caminho,metodo", append(props, "metodo:e=POST|PUT|PATCH|DELETE:", "corpo:o:Corpo JSON.")...),
			Summary:     func(a Args) string { return a.Str("metodo") + " " + cut(a.Str("caminho"), 120) }},
	}
}

// apiURL resolves a path or URL, refusing anything outside the app's bases.
func (p gapp) apiURL(raw string, query any) (string, error) {
	refuse := fmt.Errorf("endereço fora da API do %s; use %s", p.Name, p.Guide)
	if !strings.Contains(raw, "://") {
		b, _ := url.Parse(p.Bases[0])
		raw = "https://" + b.Host + "/" + strings.TrimLeft(raw, "/")
	}
	u, err := url.Parse(raw)
	if err != nil || u.Scheme != "https" || u.User != nil || u.Fragment != "" {
		return "", refuse
	}
	for _, s := range strings.Split(u.Path, "/") {
		if s == ".." || s == "." {
			return "", refuse
		}
	}
	ok := false
	for _, b := range p.Bases {
		ok = ok || strings.HasPrefix("https://"+u.Host+u.Path, b)
	}
	if !ok {
		return "", refuse
	}
	q := u.Query()
	if m, isMap := query.(map[string]any); isMap {
		for k, v := range m {
			q.Del(k)
			if list, many := v.([]any); many {
				for _, x := range list {
					q.Add(k, Args{"v": x}.Str("v"))
				}
			} else {
				q.Set(k, Args{"v": v}.Str("v"))
			}
		}
	}
	u.RawQuery = q.Encode()
	return u.String(), nil
}

func (g *Google) anyAPI(ctx context.Context, env *Env, p gapp, tool string, a Args) (string, error) {
	raw, err := a.Need("caminho")
	if err != nil {
		return "", err
	}
	u, err := p.apiURL(raw, a["consulta"])
	if err != nil {
		return "", err
	}
	req := request{Method: "GET", URL: u, Header: g.adsHeader(p.Kind, a)}
	if tool == p.Prefix+"api" {
		req.Method = strings.ToUpper(a.Str("metodo"))
		switch req.Method {
		case "POST", "PUT", "PATCH", "DELETE":
		default:
			return "", errors.New("metodo deve ser POST, PUT, PATCH ou DELETE")
		}
		if b := a["corpo"]; b != nil {
			if s, isText := b.(string); isText {
				if !json.Valid([]byte(s)) {
					return "", errors.New("corpo precisa ser JSON")
				}
				b = json.RawMessage(s)
			}
			req.Body = b
		}
	}
	if g.API != "" {
		parsed, _ := url.Parse(u)
		req.URL = g.url("", parsed.RequestURI())
	}
	data, err := g.raw(ctx, env, req)
	if err != nil {
		return "", err
	}
	if len(data) == 0 {
		return "Feito.", nil
	}
	return compactJSON(data), nil
}

func compactJSON(data []byte) string {
	var v any
	if json.Unmarshal(data, &v) != nil {
		return strings.ToValidUTF8(string(data), "?")
	}
	return jsonText(v)
}

func jsonText(v any) string {
	var b strings.Builder
	e := json.NewEncoder(&b)
	e.SetEscapeHTML(false)
	_ = e.Encode(v)
	return strings.TrimSpace(b.String())
}

// gparams builds a JSON schema from "name:type:description" items. Types: s, i,
// b, o, ls (strings), lo (objects), e=a|b (enum).
func gparams(required string, props ...string) string {
	types := map[string]any{"s": "string", "i": "integer", "b": "boolean", "o": "object"}
	ps := map[string]any{}
	for _, p := range props {
		f := strings.SplitN(p, ":", 3)
		m := map[string]any{}
		switch {
		case strings.HasPrefix(f[1], "e="):
			m["type"], m["enum"] = "string", strings.Split(f[1][2:], "|")
		case f[1][0] == 'l':
			m["type"], m["items"] = "array", map[string]any{"type": types[f[1][1:]]}
		default:
			m["type"] = types[f[1]]
		}
		if len(f) > 2 && f[2] != "" {
			m["description"] = f[2]
		}
		ps[f[0]] = m
	}
	s := map[string]any{"type": "object", "properties": ps}
	if required != "" {
		s["required"] = strings.Split(required, ",")
	}
	return jsonText(s)
}
