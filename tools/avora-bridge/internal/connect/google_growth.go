package connect

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/url"
	"os"
	"path"
	"regexp"
	"strings"
	"time"
)

// YouTube publishing, Forms, Meet, Search Console, Analytics, Ads, Business
// Profile, Tag Manager and Photos.

const (
	ytAnalyticsHost = "https://youtubeanalytics.googleapis.com"
	formsHost       = "https://forms.googleapis.com"
	meetHost        = "https://meet.googleapis.com"
	gscHost         = "https://searchconsole.googleapis.com"
	gaAdminHost     = "https://analyticsadmin.googleapis.com"
	gaDataHost      = "https://analyticsdata.googleapis.com"
	adsHost         = "https://googleads.googleapis.com"
	bizAccHost      = "https://mybusinessaccountmanagement.googleapis.com"
	bizInfoHost     = "https://mybusinessbusinessinformation.googleapis.com"
	bizHost         = "https://mybusiness.googleapis.com"
	gtmHost         = "https://tagmanager.googleapis.com"
	photosHost      = "https://photoslibrary.googleapis.com"
	pickerHost      = "https://photospicker.googleapis.com"
)

func (g *Google) growthTools() []Tool {
	say := func(s string) func(Args) string { return func(Args) string { return s } }
	period := []string{"de:s:AAAA-MM-DD; padrão 28 dias atrás.", "ate:s:AAAA-MM-DD; padrão ontem."}
	return []Tool{
		{Name: "youtube_enviar", Risk: Send, Summary: func(a Args) string { return "enviou o vídeo" + quoted(a.Str("titulo")) },
			Description: "Publica um vídeo do PC no canal do dono. Privado por padrão. O Google mantém como privado o que vem de projetos ainda não auditados por ele.",
			Params:      gparams("arquivo,titulo", "arquivo:s:Caminho do vídeo no PC.", "titulo:s:", "descricao:s:", "tags:ls:", "privacidade:e=private|unlisted|public:", "publicar_em:s:Agendar: AAAA-MM-DD HH:MM.", "categoria:s:Id; padrão 22.", "infantil:b:Conteúdo para crianças.", "miniatura:s:Caminho de imagem local.")},
		{Name: "youtube_editar", Risk: Send, Summary: say("editou um vídeo"), Description: "Edita título, descrição, tags, privacidade ou miniatura de um vídeo do dono.",
			Params: gparams("id", "id:s:", "titulo:s:", "descricao:s:", "tags:ls:", "privacidade:e=private|unlisted|public:", "miniatura:s:Caminho de imagem local.")},
		{Name: "youtube_comentarios", Risk: Read, Summary: say("comentários do YouTube"), Description: "Lê os comentários de um vídeo, ou os mais recentes de todo o canal do dono se vier sem video.",
			Params: gparams("", "video:s:Id do vídeo.", "quantidade:i:Padrão 20, até 100.", "ordem:e=time|relevance:")},
		{Name: "youtube_comentar", Risk: Send, Summary: func(a Args) string { return "comentou: " + cut(a.Str("texto"), 200) }, Description: "Responde um comentário ou comenta num vídeo, em público.",
			Params: gparams("texto", "texto:s:", "responder_a:s:Id do comentário.", "video:s:Id do vídeo, para um comentário novo.")},
		{Name: "youtube_analytics", Risk: Read, Summary: say("YouTube Analytics"), Description: "Estatísticas do canal do dono no YouTube Analytics por período.",
			Params: gparams("", append(period, "metricas:s:Padrão views,estimatedMinutesWatched,averageViewDuration,likes,comments,subscribersGained.", "dimensoes:s:Ex.: day, video, country, deviceType, insightTrafficSourceType.", "filtros:s:Ex.: video==ID.", "ordenar:s:Ex.: -views.", "quantidade:i:")...)},

		{Name: "forms_ler", Risk: Read, Summary: say("leu um formulário"), Description: "Lê as perguntas e configurações de um formulário.", Params: gparams("id", "id:s:Id ou link de edição.")},
		{Name: "forms_respostas", Risk: Read, Summary: say("respostas do formulário"), Description: "Lê as respostas de um formulário com o título de cada pergunta.", Params: gparams("id", "id:s:Id ou link de edição.", "desde:s:AAAA-MM-DD HH:MM.", "pagina:s:Token da próxima página.")},
		{Name: "forms_criar", Risk: Write, Summary: func(a Args) string { return "criou o formulário" + quoted(a.Str("titulo")) }, Description: "Cria um formulário com perguntas. Fica fechado até publicar=true. Devolve os links.",
			Params: gparams("titulo", "titulo:s:", "descricao:s:", "perguntas:lo:Lista de {titulo, tipo, opcoes, obrigatoria}. tipo: texto, paragrafo, unica, multipla, lista, escala, data, hora.", "publicar:b:Abre para respostas.")},

		{Name: "meet_criar", Risk: Write, Summary: say("criou uma sala do Meet"), Description: "Cria uma sala do Google Meet e devolve o link.", Params: gparams("", "acesso:e=OPEN|TRUSTED|RESTRICTED:Quem entra sem pedir.")},
		{Name: "meet_reunioes", Risk: Read, Summary: say("reuniões do Meet"), Description: "Lista as reuniões do Meet que já aconteceram, com o id de cada uma.", Params: gparams("", "quantidade:i:Padrão 20, até 100.")},
		{Name: "meet_detalhes", Risk: Read, Summary: say("detalhes da reunião"), Description: "Participantes, gravações e transcrições de uma reunião (gravação e transcrição dependem do plano do Google).", Params: gparams("id", "id:s:conferenceRecords/... de meet_reunioes.")},

		{Name: "searchconsole_sites", Risk: Read, Summary: say("sites do Search Console"), Description: "Lista os sites do dono no Search Console.", Params: gparams("")},
		{Name: "searchconsole_desempenho", Risk: Read, Summary: say("desempenho na busca"), Description: "Cliques, impressões, CTR e posição na busca do Google.",
			Params: gparams("site", append(period, "site:s:Como em searchconsole_sites (https://... ou sc-domain:...).", "dimensoes:ls:query, page, country, device, date, searchAppearance. Padrão query.", "contem_termo:s:Só buscas que contêm isto.", "pagina:s:Só páginas cuja URL contém isto.", "tipo:e=web|image|video|news|discover|googleNews:", "quantidade:i:Padrão 50, até 1000.")...)},
		{Name: "searchconsole_inspecionar", Risk: Read, Summary: say("inspecionou uma URL"), Description: "Diz se uma página está indexada no Google e por quê.", Params: gparams("site,url", "site:s:", "url:s:")},

		{Name: "analytics_contas", Risk: Read, Summary: say("propriedades do Analytics"), Description: "Lista as contas e propriedades GA4 do dono com o id.", Params: gparams("")},
		{Name: "analytics_relatorio", Risk: Read, Summary: say("relatório do Analytics"), Description: "Relatório do GA4 por período, métricas e dimensões.",
			Params: gparams("propriedade", append(period, "propriedade:s:Id numérico.", "metricas:ls:Padrão activeUsers, sessions, screenPageViews, keyEvents.", "dimensoes:ls:Ex.: date, sessionSource, pagePath, city, deviceCategory.", "ordenar_por:s:Métrica, decrescente.", "filtro:o:dimensionFilter da API.", "quantidade:i:Padrão 50, até 1000.")...)},
		{Name: "analytics_tempo_real", Risk: Read, Summary: say("Analytics em tempo real"), Description: "Usuários ativos agora no GA4.", Params: gparams("propriedade", "propriedade:s:Id numérico.", "dimensoes:ls:Ex.: country, unifiedScreenName, deviceCategory.")},

		{Name: "ads_contas", Risk: Read, Summary: say("contas do Google Ads"), Description: "Lista os ids das contas do Google Ads que o login acessa.", Params: gparams("")},
		{Name: "ads_consultar", Risk: Read, Summary: say("consultou o Google Ads"), Description: "Consulta campanhas, anúncios, palavras-chave e métricas em GAQL. Ex.: SELECT campaign.name, campaign.status, metrics.clicks, metrics.cost_micros, metrics.conversions FROM campaign WHERE segments.date DURING LAST_30_DAYS. cost_micros ÷ 1.000.000 = valor. Subcontas de uma MCC: FROM customer_client.",
			Params: gparams("cliente,consulta", "cliente:s:Id da conta de anúncios, sem traços.", "consulta:s:GAQL.", "login_customer_id:s:Id da MCC, se a conta for acessada por ela.", "pagina:s:")},

		{Name: "negocio_locais", Risk: Read, Summary: say("locais da empresa"), Description: "Lista as contas e os locais do Perfil da Empresa no Google, com endereço, telefone e site.", Params: gparams("")},
		{Name: "negocio_avaliacoes", Risk: Read, Summary: say("avaliações do Google"), Description: "Lê as avaliações de um local, com nota, texto e resposta.", Params: gparams("local", "local:s:accounts/A/locations/L de negocio_locais.", "quantidade:i:Padrão 20, até 50.", "pagina:s:")},
		{Name: "negocio_responder", Risk: Send, Summary: func(a Args) string { return "respondeu uma avaliação: " + cut(a.Str("texto"), 300) }, Description: "Responde em público uma avaliação (ou troca a resposta atual).", Params: gparams("avaliacao,texto", "avaliacao:s:accounts/A/locations/L/reviews/R.", "texto:s:")},

		{Name: "gtm_contas", Risk: Read, Summary: say("contêineres do GTM"), Description: "Lista as contas e os contêineres do Tag Manager com o caminho de cada um.", Params: gparams("")},

		{Name: "fotos_escolher", Risk: Read, Summary: say("abriu a escolha de fotos"), Description: "Cria um link para o dono escolher fotos e vídeos da galeria do Google Fotos. Depois use fotos_baixar com o id da sessão.", Params: gparams("")},
		{Name: "fotos_baixar", Risk: Read, Summary: say("baixou fotos escolhidas"), Description: "Baixa para o PC o que o dono escolheu em fotos_escolher.", Params: gparams("sessao", "sessao:s:", "destino:s:Pasta local; vazio = Downloads.")},
		{Name: "fotos_enviar", Risk: Write, Summary: func(a Args) string { return fmt.Sprintf("enviou %d foto(s)", len(a.List("caminhos"))) }, Description: "Envia fotos e vídeos do PC para o Google Fotos.", Params: gparams("caminhos", "caminhos:ls:Caminhos no PC.", "album_id:s:Só álbuns criados pelo Solas.", "descricao:s:")},
	}
}

// dateRange reads de/ate, defaulting to the 28 days that ended yesterday.
func dateRange(env *Env, a Args) (string, string, error) {
	loc := env.zone()
	to := env.now().In(loc).AddDate(0, 0, -1)
	if s := a.Str("ate"); s != "" {
		t, _, err := parseWhen(s, loc)
		if err != nil {
			return "", "", err
		}
		to = t
	}
	from := to.AddDate(0, 0, -27)
	if s := a.Str("de"); s != "" {
		t, _, err := parseWhen(s, loc)
		if err != nil {
			return "", "", err
		}
		from = t
	}
	return from.Format("2006-01-02"), to.Format("2006-01-02"), nil
}

func digits(s string) string {
	return strings.Map(func(r rune) rune {
		if r >= '0' && r <= '9' {
			return r
		}
		return -1
	}, s)
}

func (g *Google) growth(ctx context.Context, env *Env, tool string, a Args) (string, error) {
	switch tool {
	case "youtube_enviar", "youtube_editar", "youtube_comentarios", "youtube_comentar", "youtube_analytics":
		return g.youtubeMore(ctx, env, tool, a)
	case "forms_ler", "forms_respostas", "forms_criar":
		return g.forms(ctx, env, tool, a)

	case "meet_criar":
		body := map[string]any{}
		if s := a.Str("acesso"); s != "" {
			body["config"] = map[string]string{"accessType": s}
		}
		return g.postText(ctx, env, g.url(meetHost, "/v2/spaces"), body)
	case "meet_reunioes":
		return g.getText(ctx, env, g.url(meetHost, fmt.Sprintf("/v2/conferenceRecords?pageSize=%d", a.Int("quantidade", 20, 1, 100))))
	case "meet_detalhes":
		id := strings.TrimPrefix(a.Str("id"), "conferenceRecords/")
		if id == "" {
			return "", errors.New("falta o argumento id")
		}
		out := []string{}
		for _, k := range []string{"participants", "recordings", "transcripts"} {
			s, err := g.getText(ctx, env, g.url(meetHost, "/v2/conferenceRecords/"+url.PathEscape(id)+"/"+k))
			if err != nil {
				return "", err
			}
			out = append(out, k+": "+s)
		}
		return strings.Join(out, "\n"), nil

	case "searchconsole_sites":
		return g.getText(ctx, env, g.url(gscHost, "/webmasters/v3/sites"))
	case "searchconsole_desempenho":
		site, err := a.Need("site")
		if err != nil {
			return "", err
		}
		from, to, err := dateRange(env, a)
		if err != nil {
			return "", err
		}
		dims := a.List("dimensoes")
		if len(dims) == 0 {
			dims = []string{"query"}
		}
		filters := []map[string]string{}
		for arg, dim := range map[string]string{"contem_termo": "query", "pagina": "page"} {
			if s := a.Str(arg); s != "" {
				filters = append(filters, map[string]string{"dimension": dim, "operator": "contains", "expression": s})
			}
		}
		body := map[string]any{"startDate": from, "endDate": to, "dimensions": dims, "type": orStr(a.Str("tipo"), "web"), "rowLimit": a.Int("quantidade", 50, 1, 1000)}
		if len(filters) > 0 {
			body["dimensionFilterGroups"] = []map[string]any{{"filters": filters}}
		}
		var r struct {
			Rows []struct {
				Keys        []string `json:"keys"`
				Clicks      float64  `json:"clicks"`
				Impressions float64  `json:"impressions"`
				CTR         float64  `json:"ctr"`
				Position    float64  `json:"position"`
			} `json:"rows"`
		}
		if err := g.api(ctx, env, request{Method: "POST", URL: g.url(gscHost, "/webmasters/v3/sites/"+url.PathEscape(site)+"/searchAnalytics/query"), Body: body}, &r); err != nil {
			return "", err
		}
		lines := []string{from + " a " + to, strings.Join(dims, " | ") + " | cliques | impressões | CTR | posição"}
		for _, x := range r.Rows {
			lines = append(lines, fmt.Sprintf("%s | %.0f | %.0f | %.1f%% | %.1f", strings.Join(x.Keys, " | "), x.Clicks, x.Impressions, x.CTR*100, x.Position))
		}
		if len(r.Rows) == 0 {
			lines = append(lines, "(sem dados)")
		}
		return strings.Join(lines, "\n"), nil
	case "searchconsole_inspecionar":
		return g.postText(ctx, env, g.url(gscHost, "/v1/urlInspection/index:inspect"), map[string]string{"siteUrl": a.Str("site"), "inspectionUrl": a.Str("url"), "languageCode": "pt-BR"})

	case "analytics_contas":
		return g.getText(ctx, env, g.url(gaAdminHost, "/v1beta/accountSummaries?pageSize=200"))
	case "analytics_relatorio", "analytics_tempo_real":
		return g.ga4(ctx, env, tool, a)

	case "ads_contas":
		data, err := g.raw(ctx, env, request{URL: g.url(adsHost, "/"+adsVersion+"/customers:listAccessibleCustomers"), Header: g.adsHeader("googleads", a)})
		return compactJSON(data), err
	case "ads_consultar":
		id := digits(a.Str("cliente"))
		if id == "" || a.Str("consulta") == "" {
			return "", errors.New("envie cliente e consulta")
		}
		body := map[string]string{"query": a.Str("consulta")}
		if p := a.Str("pagina"); p != "" {
			body["pageToken"] = p
		}
		data, err := g.raw(ctx, env, request{Method: "POST", URL: g.url(adsHost, "/"+adsVersion+"/customers/"+id+"/googleAds:search"), Body: body, Header: g.adsHeader("googleads", a)})
		return compactJSON(data), err

	case "negocio_locais":
		return g.places(ctx, env)
	case "negocio_avaliacoes", "negocio_responder":
		re, arg := bizLocation, "local"
		if tool == "negocio_responder" {
			re, arg = bizReview, "avaliacao"
		}
		name := a.Str(arg)
		if !re.MatchString(name) {
			return "", fmt.Errorf("%s inválido; use o caminho devolvido pelas ferramentas negocio_", arg)
		}
		if tool == "negocio_responder" {
			text, err := a.Need("texto")
			if err != nil {
				return "", err
			}
			if err := g.api(ctx, env, request{Method: "PUT", URL: g.url(bizHost, "/v4/"+name+"/reply"), Body: map[string]string{"comment": text}}, nil); err != nil {
				return "", err
			}
			return "Resposta publicada.", nil
		}
		q := url.Values{"pageSize": {fmt.Sprint(a.Int("quantidade", 20, 1, 50))}, "orderBy": {"updateTime desc"}}
		if p := a.Str("pagina"); p != "" {
			q.Set("pageToken", p)
		}
		return g.getText(ctx, env, g.url(bizHost, "/v4/"+name+"/reviews?"+q.Encode()))

	case "gtm_contas":
		var r struct {
			Account []struct {
				Path string `json:"path"`
				Name string `json:"name"`
			} `json:"account"`
		}
		if err := g.api(ctx, env, request{URL: g.url(gtmHost, "/tagmanager/v2/accounts")}, &r); err != nil {
			return "", err
		}
		out := []string{}
		for _, acc := range r.Account {
			var c struct {
				Container []struct {
					Path   string `json:"path"`
					Name   string `json:"name"`
					Public string `json:"publicId"`
				} `json:"container"`
			}
			if err := g.api(ctx, env, request{URL: g.url(gtmHost, "/tagmanager/v2/"+acc.Path+"/containers")}, &c); err != nil {
				return "", err
			}
			out = append(out, acc.Name+" ["+acc.Path+"]")
			for _, x := range c.Container {
				out = append(out, fmt.Sprintf("  - %s · %s [%s]", x.Name, x.Public, x.Path))
			}
		}
		return orStr(strings.Join(out, "\n"), "Nenhuma conta do Tag Manager."), nil

	case "fotos_escolher", "fotos_baixar", "fotos_enviar":
		return g.photos(ctx, env, tool, a)
	}
	return "", fmt.Errorf("ferramenta desconhecida %s", tool)
}

var (
	bizLocation = regexp.MustCompile(`^accounts/[\w-]+/locations/[\w-]+$`)
	bizReview   = regexp.MustCompile(`^accounts/[\w-]+/locations/[\w-]+/reviews/[\w-]+$`)
)

// adsHeader adds what only Google Ads asks for. Access comes from the Google
// Cloud project; a developer token is sent only if one is configured.
func (g *Google) adsHeader(kind string, a Args) map[string]string {
	h := map[string]string{}
	if kind == "googleads" {
		if g.AdsToken != "" {
			h["developer-token"] = g.AdsToken
		}
		if id := digits(a.Str("login_customer_id")); id != "" {
			h["login-customer-id"] = id
		}
	}
	return h
}

func (g *Google) ga4(ctx context.Context, env *Env, tool string, a Args) (string, error) {
	prop := digits(a.Str("propriedade"))
	if prop == "" {
		return "", errors.New("falta o argumento propriedade (id numérico de analytics_contas)")
	}
	names := func(l []string) []map[string]string {
		out := []map[string]string{}
		for _, n := range l {
			out = append(out, map[string]string{"name": n})
		}
		return out
	}
	metrics, dims, method := a.List("metricas"), a.List("dimensoes"), "runReport"
	body := map[string]any{"limit": a.Int("quantidade", 50, 1, 1000)}
	head := "agora"
	if tool == "analytics_tempo_real" {
		metrics, method = []string{"activeUsers"}, "runRealtimeReport"
	} else {
		if len(metrics) == 0 {
			metrics = []string{"activeUsers", "sessions", "screenPageViews", "keyEvents"}
		}
		from, to, err := dateRange(env, a)
		if err != nil {
			return "", err
		}
		body["dateRanges"], head = []map[string]string{{"startDate": from, "endDate": to}}, from+" a "+to
		if s := a.Str("ordenar_por"); s != "" {
			body["orderBys"] = []map[string]any{{"metric": map[string]string{"metricName": s}, "desc": true}}
		}
		if f := a["filtro"]; f != nil {
			body["dimensionFilter"] = f
		}
	}
	body["metrics"], body["dimensions"] = names(metrics), names(dims)
	type val struct {
		Value string `json:"value"`
	}
	var r struct {
		Rows []struct {
			Dims    []val `json:"dimensionValues"`
			Metrics []val `json:"metricValues"`
		} `json:"rows"`
		Total int `json:"rowCount"`
	}
	if err := g.api(ctx, env, request{Method: "POST", URL: g.url(gaDataHost, "/v1beta/properties/"+prop+":"+method), Body: body}, &r); err != nil {
		return "", err
	}
	lines := []string{fmt.Sprintf("%s · %d linhas no total", head, r.Total), strings.Join(append(append([]string{}, dims...), metrics...), " | ")}
	for _, x := range r.Rows {
		c := []string{}
		for _, v := range append(x.Dims, x.Metrics...) {
			c = append(c, v.Value)
		}
		lines = append(lines, strings.Join(c, " | "))
	}
	return strings.Join(lines, "\n"), nil
}

func (g *Google) places(ctx context.Context, env *Env) (string, error) {
	var r struct {
		Accounts []struct {
			Name  string `json:"name"`
			Title string `json:"accountName"`
		} `json:"accounts"`
	}
	if err := g.api(ctx, env, request{URL: g.url(bizAccHost, "/v1/accounts")}, &r); err != nil {
		return "", err
	}
	out := []string{}
	for _, acc := range r.Accounts {
		out = append(out, acc.Title+" ["+acc.Name+"]")
		for page, n := "", 0; n < 10; n++ {
			var l struct {
				Locations []struct {
					Name   string `json:"name"`
					Title  string `json:"title"`
					Site   string `json:"websiteUri"`
					Phones struct {
						Main string `json:"primaryPhone"`
					} `json:"phoneNumbers"`
					Address struct {
						Lines []string `json:"addressLines"`
						City  string   `json:"locality"`
					} `json:"storefrontAddress"`
				} `json:"locations"`
				Next string `json:"nextPageToken"`
			}
			q := url.Values{"pageSize": {"100"}, "readMask": {"name,title,websiteUri,phoneNumbers,storefrontAddress"}}
			if page != "" {
				q.Set("pageToken", page)
			}
			if err := g.api(ctx, env, request{URL: g.url(bizInfoHost, "/v1/"+acc.Name+"/locations?"+q.Encode())}, &l); err != nil {
				return "", err
			}
			for _, x := range l.Locations {
				out = append(out, fmt.Sprintf("  - %s · %s, %s · %s · %s [%s/%s]", x.Title, strings.Join(x.Address.Lines, ", "), x.Address.City, x.Phones.Main, x.Site, acc.Name, x.Name))
			}
			if page = l.Next; page == "" {
				break
			}
		}
	}
	return orStr(strings.Join(out, "\n"), "Nenhuma empresa nessa conta."), nil
}

// ── YouTube ─────────────────────────────────────────────────────

func (g *Google) youtubeMore(ctx context.Context, env *Env, tool string, a Args) (string, error) {
	const yt = "/youtube/v3/"
	switch tool {
	case "youtube_analytics":
		from, to, err := dateRange(env, a)
		if err != nil {
			return "", err
		}
		q := url.Values{"ids": {"channel==MINE"}, "startDate": {from}, "endDate": {to},
			"metrics": {orStr(a.Str("metricas"), "views,estimatedMinutesWatched,averageViewDuration,likes,comments,subscribersGained")}}
		for arg, k := range map[string]string{"dimensoes": "dimensions", "filtros": "filters", "ordenar": "sort"} {
			if s := a.Str(arg); s != "" {
				q.Set(k, s)
			}
		}
		if n := a.Int("quantidade", 0, 0, 200); n > 0 {
			q.Set("maxResults", fmt.Sprint(n))
		}
		var r struct {
			Cols []struct {
				Name string `json:"name"`
			} `json:"columnHeaders"`
			Rows [][]any `json:"rows"`
		}
		if err := g.api(ctx, env, request{URL: g.url(ytAnalyticsHost, "/v2/reports?"+q.Encode())}, &r); err != nil {
			return "", err
		}
		cols := []string{}
		for _, c := range r.Cols {
			cols = append(cols, c.Name)
		}
		lines := []string{from + " a " + to, strings.Join(cols, " | ")}
		for _, row := range r.Rows {
			c := []string{}
			for _, v := range row {
				c = append(c, Args{"v": v}.Str("v"))
			}
			lines = append(lines, strings.Join(c, " | "))
		}
		return strings.Join(lines, "\n"), nil

	case "youtube_comentarios":
		q := url.Values{"part": {"snippet"}, "textFormat": {"plainText"}, "maxResults": {fmt.Sprint(a.Int("quantidade", 20, 1, 100))}, "order": {orStr(a.Str("ordem"), "time")}}
		if v := a.Str("video"); v != "" {
			q.Set("videoId", v)
		} else {
			var c struct {
				Items []struct {
					ID string `json:"id"`
				} `json:"items"`
			}
			if err := g.api(ctx, env, request{URL: g.url(apisHost, yt+"channels?part=id&mine=true")}, &c); err != nil {
				return "", err
			}
			if len(c.Items) == 0 {
				return "Essa conta não tem canal no YouTube.", nil
			}
			q.Set("allThreadsRelatedToChannelId", c.Items[0].ID)
		}
		var r struct {
			Items []struct {
				ID      string `json:"id"`
				Snippet struct {
					Video   string `json:"videoId"`
					Replies int    `json:"totalReplyCount"`
					Top     struct {
						Snippet struct {
							Author string `json:"authorDisplayName"`
							Text   string `json:"textDisplay"`
							Likes  int    `json:"likeCount"`
							At     string `json:"publishedAt"`
						} `json:"snippet"`
					} `json:"topLevelComment"`
				} `json:"snippet"`
			} `json:"items"`
		}
		if err := g.api(ctx, env, request{URL: g.url(apisHost, yt+"commentThreads?"+q.Encode())}, &r); err != nil {
			return "", err
		}
		lines := []string{}
		for _, i := range r.Items {
			s := i.Snippet.Top.Snippet
			lines = append(lines, fmt.Sprintf("[%s] %s · %s · vídeo %s · %d curtidas · %d respostas\n   %s", i.ID, cut(s.At, 10), s.Author, i.Snippet.Video, s.Likes, i.Snippet.Replies, cut(s.Text, 600)))
		}
		return orStr(strings.Join(lines, "\n"), "Nenhum comentário."), nil

	case "youtube_comentar":
		text, err := a.Need("texto")
		if err != nil {
			return "", err
		}
		target, body := yt+"comments?part=snippet", map[string]any{"snippet": map[string]any{"parentId": a.Str("responder_a"), "textOriginal": text}}
		if a.Str("responder_a") == "" {
			if a.Str("video") == "" {
				return "", errors.New("diga responder_a ou video")
			}
			target = yt + "commentThreads?part=snippet"
			body = map[string]any{"snippet": map[string]any{"videoId": a.Str("video"), "topLevelComment": map[string]any{"snippet": map[string]string{"textOriginal": text}}}}
		}
		if err := g.api(ctx, env, request{Method: "POST", URL: g.url(apisHost, target), Body: body}, nil); err != nil {
			return "", err
		}
		return "Comentário publicado.", nil

	case "youtube_enviar":
		file, err := a.Need("arquivo")
		if err != nil {
			return "", err
		}
		title, err := a.Need("titulo")
		if err != nil {
			return "", err
		}
		status := map[string]any{"privacyStatus": orStr(a.Str("privacidade"), "private"), "selfDeclaredMadeForKids": a.Bool("infantil")}
		if s := a.Str("publicar_em"); s != "" {
			t, _, err := parseWhen(s, env.zone())
			if err != nil {
				return "", err
			}
			status["privacyStatus"], status["publishAt"] = "private", t.UTC().Format(time.RFC3339)
		}
		meta := map[string]any{"status": status, "snippet": map[string]any{"title": title, "description": a.Str("descricao"), "tags": a.List("tags"), "categoryId": orStr(a.Str("categoria"), "22")}}
		data, err := g.resumable(ctx, env, g.url(apisHost, "/upload/youtube/v3/videos?uploadType=resumable&part=snippet,status"), meta, file)
		if err != nil {
			return "", err
		}
		var v struct {
			ID     string `json:"id"`
			Status struct {
				Privacy string `json:"privacyStatus"`
			} `json:"status"`
		}
		if err := json.Unmarshal(data, &v); err != nil || v.ID == "" {
			return "", errors.New("o YouTube não confirmou o envio")
		}
		msg := fmt.Sprintf("Vídeo enviado (%s): https://youtu.be/%s", v.Status.Privacy, v.ID)
		if t := a.Str("miniatura"); t != "" {
			if err := g.thumbnail(ctx, env, v.ID, t); err != nil {
				msg += "\nA miniatura não foi enviada: " + explainGoogle(tool, err).Error()
			}
		}
		return msg, nil

	case "youtube_editar":
		id, err := a.Need("id")
		if err != nil {
			return "", err
		}
		var r struct {
			Items []struct {
				Snippet map[string]any `json:"snippet"`
				Status  map[string]any `json:"status"`
			} `json:"items"`
		}
		if err := g.api(ctx, env, request{URL: g.url(apisHost, yt+"videos?part=snippet,status&id="+url.QueryEscape(id))}, &r); err != nil {
			return "", err
		}
		if len(r.Items) == 0 {
			return "", errors.New("vídeo não encontrado")
		}
		// An update replaces the whole part, so the current values go back too.
		sn, st, parts, body := r.Items[0].Snippet, r.Items[0].Status, []string{}, map[string]any{"id": id}
		changed := false
		for arg, k := range map[string]string{"titulo": "title", "descricao": "description"} {
			if s := a.Str(arg); s != "" {
				sn[k], changed = s, true
			}
		}
		if t := a.List("tags"); len(t) > 0 {
			sn["tags"], changed = t, true
		}
		if changed {
			parts, body["snippet"] = append(parts, "snippet"), sn
		}
		if p := a.Str("privacidade"); p != "" {
			st["privacyStatus"] = p
			delete(st, "publishAt")
			parts, body["status"] = append(parts, "status"), st
		}
		if len(parts) == 0 && a.Str("miniatura") == "" {
			return "", errors.New("diga o que mudar no vídeo")
		}
		if len(parts) > 0 {
			if err := g.api(ctx, env, request{Method: "PUT", URL: g.url(apisHost, yt+"videos?part="+strings.Join(parts, ",")), Body: body}, nil); err != nil {
				return "", err
			}
		}
		if t := a.Str("miniatura"); t != "" {
			if err := g.thumbnail(ctx, env, id, t); err != nil {
				return "", err
			}
		}
		return "Vídeo atualizado: https://youtu.be/" + id, nil
	}
	return "", fmt.Errorf("ferramenta desconhecida %s", tool)
}

func (g *Google) thumbnail(ctx context.Context, env *Env, id, file string) error {
	data, err := os.ReadFile(file)
	if err != nil {
		return errors.New("não consegui ler a miniatura")
	}
	return g.api(ctx, env, request{Big: true, Method: "POST", URL: g.url(apisHost, "/upload/youtube/v3/thumbnails/set?uploadType=media&videoId="+url.QueryEscape(id)), Body: data, ContentType: mimeOf(file)}, nil)
}

// ── Forms ───────────────────────────────────────────────────────

func formItem(q Args) (map[string]any, error) {
	title := q.Str("titulo")
	if title == "" {
		return nil, errors.New("cada pergunta precisa de titulo")
	}
	question := map[string]any{"required": q.Bool("obrigatoria")}
	switch t := orStr(q.Str("tipo"), "texto"); t {
	case "texto", "paragrafo":
		question["textQuestion"] = map[string]bool{"paragraph": t == "paragrafo"}
	case "unica", "multipla", "lista":
		opts := []map[string]string{}
		for _, o := range q.List("opcoes") {
			opts = append(opts, map[string]string{"value": o})
		}
		if len(opts) == 0 {
			return nil, fmt.Errorf("a pergunta %q precisa de opcoes", title)
		}
		question["choiceQuestion"] = map[string]any{"type": map[string]string{"unica": "RADIO", "multipla": "CHECKBOX", "lista": "DROP_DOWN"}[t], "options": opts}
	case "escala":
		question["scaleQuestion"] = map[string]int{"low": 1, "high": 5}
	case "data":
		question["dateQuestion"] = map[string]bool{"includeYear": true}
	case "hora":
		question["timeQuestion"] = map[string]any{}
	default:
		return nil, fmt.Errorf("tipo de pergunta desconhecido: %s", t)
	}
	return map[string]any{"title": title, "questionItem": map[string]any{"question": question}}, nil
}

func (g *Google) forms(ctx context.Context, env *Env, tool string, a Args) (string, error) {
	base := g.url(formsHost, "/v1/forms")
	if tool == "forms_criar" {
		title, err := a.Need("titulo")
		if err != nil {
			return "", err
		}
		qs, err := objects(a["perguntas"])
		if err != nil {
			return "", err
		}
		reqs := []map[string]any{}
		if d := a.Str("descricao"); d != "" {
			reqs = append(reqs, map[string]any{"updateFormInfo": map[string]any{"info": map[string]string{"description": d}, "updateMask": "description"}})
		}
		for i, q := range qs {
			item, err := formItem(q)
			if err != nil {
				return "", err
			}
			reqs = append(reqs, map[string]any{"createItem": map[string]any{"item": item, "location": map[string]int{"index": i}}})
		}
		var f struct {
			ID  string `json:"formId"`
			URL string `json:"responderUri"`
		}
		if err := g.api(ctx, env, request{Method: "POST", URL: base + "?unpublished=true", Body: map[string]any{"info": map[string]string{"title": title, "documentTitle": title}}}, &f); err != nil {
			return "", err
		}
		msg := fmt.Sprintf("Formulário criado (id %s)\nEditar: https://docs.google.com/forms/d/%s/edit\nResponder: %s", f.ID, f.ID, f.URL)
		if len(reqs) > 0 {
			if err := g.api(ctx, env, request{Method: "POST", URL: base + "/" + url.PathEscape(f.ID) + ":batchUpdate", Body: map[string]any{"requests": reqs}}, nil); err != nil {
				return msg + "\nAs perguntas não foram criadas: " + explainGoogle(tool, err).Error(), nil
			}
		}
		if !a.Bool("publicar") {
			return msg + "\nAinda fechado para respostas.", nil
		}
		if err := g.api(ctx, env, request{Method: "POST", URL: base + "/" + url.PathEscape(f.ID) + ":setPublishSettings",
			Body: map[string]any{"publishSettings": map[string]any{"publishState": map[string]bool{"isPublished": true, "isAcceptingResponses": true}}}}, nil); err != nil {
			return msg + "\nNão consegui publicar: " + explainGoogle(tool, err).Error(), nil
		}
		return msg + "\nAberto para respostas.", nil
	}

	id := driveID(a.Str("id"))
	if id == "" {
		return "", errors.New("falta o argumento id")
	}
	base += "/" + url.PathEscape(id)
	if tool == "forms_ler" {
		return g.getText(ctx, env, base)
	}
	var f struct {
		Info struct {
			Title string `json:"title"`
		} `json:"info"`
		Items []struct {
			Title string `json:"title"`
			One   struct {
				Q struct {
					ID string `json:"questionId"`
				} `json:"question"`
			} `json:"questionItem"`
			Group struct {
				Qs []struct {
					ID  string `json:"questionId"`
					Row struct {
						Title string `json:"title"`
					} `json:"rowQuestion"`
				} `json:"questions"`
			} `json:"questionGroupItem"`
		} `json:"items"`
	}
	if err := g.api(ctx, env, request{URL: base}, &f); err != nil {
		return "", err
	}
	names, order := map[string]string{}, []string{}
	put := func(id, t string) {
		if id != "" {
			names[id], order = t, append(order, id)
		}
	}
	for _, i := range f.Items {
		put(i.One.Q.ID, i.Title)
		for _, q := range i.Group.Qs {
			put(q.ID, i.Title+" / "+q.Row.Title)
		}
	}
	q := url.Values{"pageSize": {"100"}}
	if p := a.Str("pagina"); p != "" {
		q.Set("pageToken", p)
	}
	if s := a.Str("desde"); s != "" {
		t, _, err := parseWhen(s, env.zone())
		if err != nil {
			return "", err
		}
		q.Set("filter", "timestamp >= "+t.UTC().Format(time.RFC3339))
	}
	var r struct {
		Next      string `json:"nextPageToken"`
		Responses []struct {
			At      time.Time `json:"lastSubmittedTime"`
			Email   string    `json:"respondentEmail"`
			Answers map[string]struct {
				Text struct {
					Answers []struct {
						Value string `json:"value"`
					} `json:"answers"`
				} `json:"textAnswers"`
				Files struct {
					Answers []struct {
						ID   string `json:"fileId"`
						Name string `json:"fileName"`
					} `json:"answers"`
				} `json:"fileUploadAnswers"`
			} `json:"answers"`
		} `json:"responses"`
	}
	if err := g.api(ctx, env, request{URL: base + "/responses?" + q.Encode()}, &r); err != nil {
		return "", err
	}
	lines := []string{fmt.Sprintf("%s · %d respostas nesta página", f.Info.Title, len(r.Responses))}
	for _, x := range r.Responses {
		lines = append(lines, "— "+x.At.In(env.zone()).Format("02/01/2006 15:04")+" "+x.Email)
		for _, id := range order {
			vals := []string{}
			for _, v := range x.Answers[id].Text.Answers {
				vals = append(vals, v.Value)
			}
			for _, v := range x.Answers[id].Files.Answers {
				vals = append(vals, v.Name+" [Drive "+v.ID+"]")
			}
			if len(vals) > 0 {
				lines = append(lines, "  "+names[id]+": "+strings.Join(vals, "; "))
			}
		}
	}
	if r.Next != "" {
		lines = append(lines, "Próxima página: "+r.Next)
	}
	return strings.Join(lines, "\n"), nil
}

// ── Photos ──────────────────────────────────────────────────────

func (g *Google) photos(ctx context.Context, env *Env, tool string, a Args) (string, error) {
	switch tool {
	case "fotos_escolher":
		var s struct {
			ID  string `json:"id"`
			URI string `json:"pickerUri"`
		}
		if err := g.api(ctx, env, request{Method: "POST", URL: g.url(pickerHost, "/v1/sessions"), Body: map[string]any{}}, &s); err != nil {
			return "", err
		}
		return fmt.Sprintf("O dono abre este link, escolhe as fotos e avisa quando terminar: %s\nsessao: %s", s.URI, s.ID), nil

	case "fotos_baixar":
		id, err := a.Need("sessao")
		if err != nil {
			return "", err
		}
		var s struct {
			Done bool `json:"mediaItemsSet"`
		}
		if err := g.api(ctx, env, request{URL: g.url(pickerHost, "/v1/sessions/"+url.PathEscape(id))}, &s); err != nil {
			return "", err
		}
		if !s.Done {
			return "O dono ainda não terminou de escolher as fotos.", nil
		}
		saved := []string{}
		for page := ""; ; {
			var r struct {
				Items []struct {
					Type string `json:"type"`
					File struct {
						URL  string `json:"baseUrl"`
						Name string `json:"filename"`
					} `json:"mediaFile"`
				} `json:"mediaItems"`
				Next string `json:"nextPageToken"`
			}
			if err := g.api(ctx, env, request{URL: g.url(pickerHost, "/v1/mediaItems?"+url.Values{"sessionId": {id}, "pageSize": {"100"}, "pageToken": {page}}.Encode())}, &r); err != nil {
				return "", err
			}
			for _, m := range r.Items {
				u, err := url.Parse(m.File.URL)
				if err != nil || u.Scheme != "https" || !strings.HasSuffix(u.Hostname(), ".googleusercontent.com") {
					return "", errors.New("o Google devolveu um endereço de mídia inesperado")
				}
				suffix := "=d"
				if m.Type == "VIDEO" {
					suffix = "=dv"
				}
				data, err := g.rawLong(ctx, env, m.File.URL+suffix)
				if err != nil {
					return "", err
				}
				dest, err := saveLocal(a.Str("destino"), m.File.Name, data)
				if err != nil {
					return "", err
				}
				saved = append(saved, dest)
			}
			if page = r.Next; page == "" {
				break
			}
		}
		return fmt.Sprintf("%d arquivo(s):\n%s", len(saved), strings.Join(saved, "\n")), nil

	case "fotos_enviar":
		paths := a.List("caminhos")
		if len(paths) == 0 || len(paths) > 50 {
			return "", errors.New("envie de 1 a 50 caminhos")
		}
		items := []map[string]any{}
		for _, p := range paths {
			data, err := os.ReadFile(p)
			if err != nil {
				return "", fmt.Errorf("não consegui ler %s", p)
			}
			tok, err := g.raw(ctx, env, request{Big: true, Method: "POST", URL: g.url(photosHost, "/v1/uploads"), Body: data, ContentType: "application/octet-stream",
				Header: map[string]string{"X-Goog-Upload-Content-Type": mimeOf(p), "X-Goog-Upload-Protocol": "raw"}})
			if err != nil {
				return "", err
			}
			items = append(items, map[string]any{"description": a.Str("descricao"), "simpleMediaItem": map[string]string{"uploadToken": string(tok), "fileName": path.Base(strings.ReplaceAll(p, `\`, "/"))}})
		}
		body := map[string]any{"newMediaItems": items}
		if s := a.Str("album_id"); s != "" {
			body["albumId"] = s
		}
		var r struct {
			Results []struct {
				Status struct {
					Code    int    `json:"code"`
					Message string `json:"message"`
				} `json:"status"`
				Item struct {
					URL string `json:"productUrl"`
				} `json:"mediaItem"`
			} `json:"newMediaItemResults"`
		}
		if err := g.api(ctx, env, request{Method: "POST", URL: g.url(photosHost, "/v1/mediaItems:batchCreate"), Body: body}, &r); err != nil {
			return "", err
		}
		out := []string{}
		for i, x := range r.Results {
			name := ""
			if i < len(paths) {
				name = paths[i]
			}
			if x.Status.Code != 0 {
				out = append(out, name+": falhou ("+x.Status.Message+")")
			} else {
				out = append(out, name+": "+x.Item.URL)
			}
		}
		return strings.Join(out, "\n"), nil
	}
	return "", fmt.Errorf("ferramenta desconhecida %s", tool)
}
