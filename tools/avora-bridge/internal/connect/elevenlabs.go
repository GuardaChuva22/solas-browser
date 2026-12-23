package connect

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"net/url"
	"regexp"
	"strings"
	"sync"
	"time"

	"solas-avora-bridge/internal/mcp"
)

// ElevenLabs: voices and text to speech. An account connects with an API
// key, or with the ElevenLabs login (OAuth through the authorization server
// of its hosted MCP server). Audio is saved as an MP3 in the agent's folder.
type ElevenLabs struct {
	BaseURL string
	// MCPURL is the hosted MCP server whose login Avora uses; empty means
	// ElevenLabs' own. HTTP is for tests.
	MCPURL string
	HTTP   *http.Client

	once  sync.Once
	login *MCPApp
}

// elevenScope is the fallback scope list when OAuth discovery does not advertise
// scopes_supported. When discovery lists scopes_supported, BeginAuth requests ALL
// advertised scopes so the user never has to re-authorize for missing permissions.
const elevenScope = "convai_read convai_write text_to_speech speech_history_read flows image_video_generation voice_generation ads_read ads_write user_read pronunciation_dictionaries_read pronunciation_dictionaries_write webhooks_write workspace_members_read workspace_members_invite workspace_members_update group_members_manage"

const elevenModel = "eleven_multilingual_v2"

func (*ElevenLabs) Pooled() {}

// ElevenOAuthOnly reports whether a tool only works on OAuth login accounts.
func ElevenOAuthOnly(tool string) bool {
	return tool == "elevenlabs_mcp_listar" || tool == "elevenlabs_mcp_chamar"
}

// ElevenPreferKey reports whether a tool should try API Key accounts before OAuth login accounts.
// TTS, dialogue, voices and hosted MCP prefer OAuth first (free-plan Library Voices + eleven_v4);
// SFX, music, Scribe, audio isolation, dubbing, voice design/clone and REST metadata prefer API Keys.
func ElevenPreferKey(tool string) bool {
	switch tool {
	case "elevenlabs_falar", "elevenlabs_dialogo", "elevenlabs_vozes",
		"elevenlabs_mcp_listar", "elevenlabs_mcp_chamar":
		return false
	default:
		return true
	}
}

// IsElevenRetryable reports whether an ElevenLabs error warrants trying another pooled account
// (e.g. missing OAuth scope 403, free-plan voice block paid_plan_required, quota exceeded, or STT on login).
func IsElevenRetryable(err error) bool {
	if err == nil {
		return false
	}
	if IsCredit(err) || IsAuth(err) || errors.Is(err, ErrNoTranscribe) {
		return true
	}
	var apiErr *APIError
	if errors.As(err, &apiErr) {
		if apiErr.Status == 403 || apiErr.Status == 402 || apiErr.Status == 429 {
			return true
		}
		b := strings.ToLower(apiErr.Body)
		if strings.Contains(b, "paid_plan_required") || strings.Contains(b, "missing_permissions") || strings.Contains(b, "quota_exceeded") {
			return true
		}
	}
	return false
}

func elevenQuota(data []byte) bool {
	var response struct {
		Detail struct {
			Status string `json:"status"`
		} `json:"detail"`
	}
	return json.Unmarshal(data, &response) == nil && response.Detail.Status == "quota_exceeded"
}

// MaxSpeech bounds one text-to-speech call (credits are per character).
const MaxSpeech = 5000

var voiceID = regexp.MustCompile(`^[A-Za-z0-9]{20}$`)

func (e *ElevenLabs) base() string {
	if e.BaseURL != "" {
		return strings.TrimRight(e.BaseURL, "/")
	}
	return "https://api.elevenlabs.io"
}

func (e *ElevenLabs) Info() Info {
	return Info{Kind: "elevenlabs", Name: "ElevenLabs", Ready: true, Category: "Com chave ou token", Auth: "token", Login: true, OAuthPort: mcp.ClientPort, Apps: []string{"ElevenLabs"},
		Description: "TTS (v2/v3/v4), diálogo multi-voz, efeitos sonoros, música, mudar voz, isolar voz, transcrição Scribe, alinhamento, criar/clonar vozes, dublagem, histórico e MCP ElevenLabs.",
		Help: "Clique em Entrar com a ElevenLabs e autorize no navegador (inclui acesso ao MCP oficial da ElevenLabs), ou cole uma API Key irrestrita em elevenlabs.io → Developers → API Keys → Create API Key. " +
			"A chave libera todos os endpoints REST (inclusive Scribe para transcrever WhatsApp).",
		HelpURL: "https://elevenlabs.io/app/developers/api-keys"}
}

func (e *ElevenLabs) mcpApp() *MCPApp {
	e.once.Do(func() {
		u := e.MCPURL
		if u == "" {
			u = "https://api.elevenlabs.io/v1/mcp"
		}
		e.login = &MCPApp{Kind: "elevenlabs", Name: "ElevenLabs", URL: u, Auth: mcp.AuthOAuth, Scope: elevenScope, HTTP: e.HTTP}
	})
	return e.login
}

// ByLogin says whether the account connected with the app's login instead
// of a key.
func ByLogin(c *Cred) bool { return c != nil && c.Extra["login"] == "oauth" }

// BeginAuth and FinishAuth are the ElevenLabs login.
func (e *ElevenLabs) BeginAuth(ctx context.Context, redirect, state, verifier string) (string, map[string]string, error) {
	return e.mcpApp().BeginAuth(ctx, redirect, state, verifier)
}

func (e *ElevenLabs) FinishAuth(ctx context.Context, code, redirect, verifier string, extra map[string]string, now time.Time) (Cred, error) {
	c, err := e.mcpApp().FinishAuth(ctx, code, redirect, verifier, extra, now)
	if err != nil {
		return c, err
	}
	c.Extra["login"] = "oauth"
	return c, nil
}

func (e *ElevenLabs) Tools() []Tool {
	return append([]Tool{
		{Name: "elevenlabs_vozes", Risk: Read,
			Description: "Lista as vozes do ElevenLabs disponíveis ao dono (id, nome, sotaque, estilo). Busca opcional por nome ou estilo.",
			Params:      `{"type": "object", "properties": {"busca": {"type": "string"}}}`,
			Summary:     func(a Args) string { return "vozes do ElevenLabs" + quoted(a.Str("busca")) }},
		{Name: "elevenlabs_falar", Risk: Write,
			Description: "Gera áudio (MP3 por padrão) em audio/ e consome créditos. Aceita model_id diretamente, sem consultar modelos. Para Eleven v4 use eleven_v4, até 2000 caracteres recomendados, sem ajustes de voz. Português: language_code pt. Limite do conector: 5000 caracteres.",
			Params: `{"type": "object", "properties": {
	"texto": {"type": "string"},
	"voz": {"type": "string", "description": "Prefira o ID de 20 caracteres da voz escolhida para não depender de voices_read. Nome ou campo vazio exigem listar vozes."},
	"model_id": {"type":"string","description":"Ex.: eleven_v4, eleven_v3, eleven_multilingual_v2 (padrão) ou eleven_flash_v2_5."},
	"language_code": {"type":"string","pattern":"^[a-z]{2}$","description":"Idioma opcional ISO 639-1, ex.: pt. Não disponível no Multilingual v2."},
	"stability": {"type":"number","minimum":0,"maximum":1,"description":"Estabilidade da voz."},
	"similarity_boost": {"type":"number","minimum":0,"maximum":1,"description":"Fidelidade à voz original."},
	"style": {"type":"number","minimum":0,"maximum":1,"description":"Intensidade do estilo."},
	"speed": {"type":"number","minimum":0.7,"maximum":1.2,"description":"Velocidade. 1 é normal."},
	"use_speaker_boost": {"type":"boolean","description":"Reforçar a semelhança com o locutor."},
	"seed": {"type":"integer","minimum":0,"maximum":2147483647,"description":"Semente opcional para consistência entre gerações."},
	"previous_text": {"type":"string","description":"Texto anterior para continuidade prosódica (TTS padrão)."},
	"next_text": {"type":"string","description":"Texto seguinte para continuidade prosódica (TTS padrão)."},
	"output_format": {"type":"string","description":"Formato opcional da ElevenLabs, ex.: mp3_44100_128 (padrão), mp3_44100_192, pcm_44100."},
	"timestamps": {"type":"boolean","description":"Se true, usa /with-timestamps e devolve o alinhamento temporal junto com o caminho do áudio."},
	"arquivo": {"type": "string", "description": "Nome do arquivo, ex.: boas-vindas.mp3."}
}, "required": ["texto"]}`,
			Summary: func(a Args) string {
				return fmt.Sprintf("gerou áudio (%d caracteres)%s", len([]rune(a.Str("texto"))), quoted(a.Str("voz")))
			}},
		{Name: "elevenlabs_uso", Risk: Read,
			Description: "Mostra o plano do ElevenLabs e quantos caracteres (créditos) já foram usados no mês.",
			Params:      `{"type": "object", "properties": {}}`,
			Summary:     func(Args) string { return "uso do ElevenLabs" }},
	}, elevenExtraTools()...)
}

// header authenticates a call: the key, or the login's token (renewed
// when it is about to end, or when force is set).
func (e *ElevenLabs) header(ctx context.Context, env *Env, force bool) (map[string]string, error) {
	if !ByLogin(env.Cred) {
		return map[string]string{"xi-api-key": env.Cred.Token}, nil
	}
	tok, err := e.mcpApp().token(ctx, env, force)
	if err != nil {
		return nil, err
	}
	return map[string]string{"Authorization": "Bearer " + tok}, nil
}

// send runs one API call; a login whose token was refused is renewed and
// the call tried once more.
func (e *ElevenLabs) send(ctx context.Context, env *Env, req request) ([]byte, error) {
	req.ElevenLabs = true
	base := req.Header
	for try := 0; ; try++ {
		h, err := e.header(ctx, env, try > 0)
		if err != nil {
			return nil, err
		}
		req.Header = map[string]string{}
		for k, v := range base {
			req.Header[k] = v
		}
		for k, v := range h {
			req.Header[k] = v
		}
		body, _, err := do(ctx, req)
		if IsAuth(err) && ByLogin(env.Cred) && try == 0 && env.Cred.Refresh != "" {
			continue
		}
		return body, err
	}
}

func (e *ElevenLabs) getJSON(ctx context.Context, env *Env, req request, out any) error {
	data, err := e.send(ctx, env, req)
	if err != nil {
		return err
	}
	if err := json.Unmarshal(data, out); err != nil {
		return fmt.Errorf("resposta inesperada da API: %v", err)
	}
	return nil
}

type elevenSub struct {
	Tier       string `json:"tier"`
	Used       int    `json:"character_count"`
	Limit      int    `json:"character_limit"`
	ResetsUnix int64  `json:"next_character_count_reset_unix"`
}

type elevenUser struct {
	UserID       string    `json:"user_id"`
	FirstName    string    `json:"first_name"`
	Subscription elevenSub `json:"subscription"`
}

func (e *ElevenLabs) subscription(ctx context.Context, env *Env) (elevenSub, error) {
	var s elevenSub
	err := e.getJSON(ctx, env, request{URL: e.base() + "/v1/user/subscription"}, &s)
	return s, err
}

// tail is the last four characters of an id, to tell accounts apart.
func tail(id string) string {
	r := []rune(strings.TrimSpace(id))
	if len(r) > 4 {
		r = r[len(r)-4:]
	}
	return string(r)
}

// Check names the account by its user, never by its plan: two accounts on
// the same plan are still two accounts.
func (e *ElevenLabs) Check(ctx context.Context, env *Env) (string, error) {
	var u elevenUser
	err := e.getJSON(ctx, env, request{URL: e.base() + "/v1/user"}, &u)
	if err == nil && u.UserID != "" {
		name := strings.TrimSpace(u.FirstName)
		if name == "" {
			name = "conta"
		}
		// A login is its own connection, beside a key of the same person:
		// only the key transcribes.
		if ByLogin(env.Cred) {
			return name + " · …" + tail(u.UserID) + " · login", nil
		}
		return name + " · …" + tail(u.UserID), nil
	}
	// A key without the User permission can still speak; it is named by
	// the end of the key itself.
	if !ByLogin(env.Cred) {
		if _, verr := e.voices(ctx, env, ""); verr == nil {
			return "chave …" + tail(env.Cred.Token), nil
		}
	}
	if err == nil {
		err = errors.New("a chave não respondeu")
	}
	return "", err
}

// Usage reads how many credits (characters) the account has left.
func (e *ElevenLabs) Usage(ctx context.Context, env *Env) (Usage, error) {
	s, err := e.subscription(ctx, env)
	if err != nil {
		return Usage{}, err
	}
	return Usage{Plan: s.Tier, Used: int64(s.Used), Limit: int64(s.Limit), Unit: "créditos", ResetsAt: s.ResetsUnix}, nil
}

func speechBody(a Args, text string) (map[string]any, error) {
	model := elevenModel
	if raw, ok := a["model_id"]; ok {
		id, ok := raw.(string)
		if !ok || strings.TrimSpace(id) == "" {
			return nil, errors.New("model_id deve ser um identificador de modelo")
		}
		model = strings.TrimSpace(id)
	}
	body := map[string]any{"text": text, "model_id": model}
	settings := map[string]any{}
	for _, key := range []string{"stability", "similarity_boost", "style", "speed"} {
		raw, present := a[key]
		if !present {
			continue
		}
		min, max := 0.0, 1.0
		if key == "speed" {
			min, max = 0.7, 1.2
		}
		n, ok := raw.(float64)
		if !ok || !(n >= min && n <= max) {
			return nil, fmt.Errorf("%s deve ser um número entre %g e %g", key, min, max)
		}
		settings[key] = n
	}
	if raw, present := a["use_speaker_boost"]; present {
		v, ok := raw.(bool)
		if !ok {
			return nil, errors.New("use_speaker_boost deve ser booleano")
		}
		settings["use_speaker_boost"] = v
	}
	if len(settings) > 0 {
		body["voice_settings"] = settings
	}
	return body, nil
}

type elevenVoice struct {
	ID          string            `json:"voice_id"`
	Name        string            `json:"name"`
	Category    string            `json:"category"`
	Description string            `json:"description"`
	Labels      map[string]string `json:"labels"`
}

func (e *ElevenLabs) voices(ctx context.Context, env *Env, search string) ([]elevenVoice, error) {
	q := url.Values{"page_size": {"50"}}
	if search != "" {
		q.Set("search", search)
	}
	var r struct {
		Voices []elevenVoice `json:"voices"`
	}
	if err := e.getJSON(ctx, env, request{URL: e.base() + "/v2/voices?" + q.Encode()}, &r); err != nil {
		var denied *APIError
		if errors.As(err, &denied) && denied.Status == 403 && strings.Contains(denied.Body, "voices_read") {
			return nil, errors.New("403 voices_read ao listar vozes. Se já tiver o ID da voz escolhida, use-o diretamente em elevenlabs_falar. Para pesquisar por nome, autorize Voices Read na conexão ou use uma chave com essa permissão")
		}
		return nil, err
	}
	return r.Voices, nil
}

func (e *ElevenLabs) Call(ctx context.Context, env *Env, tool string, a Args) (string, error) {
	switch tool {
	case "elevenlabs_vozes":
		vs, err := e.voices(ctx, env, a.Str("busca"))
		if err != nil {
			return "", err
		}
		if len(vs) == 0 {
			return "Nenhuma voz encontrada.", nil
		}
		lines := []string{}
		for _, v := range vs {
			tags := []string{}
			for _, k := range []string{"gender", "age", "accent", "description", "use_case"} {
				if v.Labels[k] != "" {
					tags = append(tags, v.Labels[k])
				}
			}
			lines = append(lines, fmt.Sprintf("%s (%s) · %s · %s", v.Name, v.ID, v.Category, strings.Join(tags, ", ")))
		}
		return strings.Join(lines, "\n"), nil

	case "elevenlabs_falar":
		text, err := a.Need("texto")
		if err != nil {
			return "", err
		}
		if n := len([]rune(text)); n > MaxSpeech {
			return "", fmt.Errorf("texto grande demais (%d caracteres, máx. %d por vez)", n, MaxSpeech)
		}
		if env.Files == nil {
			return "", errors.New("este servidor não tem as pastas dos agentes para salvar o áudio")
		}
		body, err := speechBody(a, text)
		if err != nil {
			return "", err
		}
		voice, name, err := e.resolveVoice(ctx, env, a.Str("voz"))
		if err != nil {
			return "", err
		}
		endpoint := "/v1/text-to-speech/" + url.PathEscape(voice)
		isV4 := false
		switch body["model_id"] {
		case "eleven_v4_turbo":
			return "", errors.New("Eleven v4 Turbo exige WebSocket. Para gerar MP3 com v4, use eleven_v4")
		case "eleven_v4":
			if body["voice_settings"] != nil {
				return "", errors.New("para eleven_v4, envie texto, voz e idioma sem os ajustes de voz do endpoint TTS")
			}
			isV4 = true
			endpoint = "/v1/text-to-dialogue"
			delete(body, "text")
			body["inputs"] = []map[string]string{{"text": text, "voice_id": voice}}
		}
		if lang := strings.TrimSpace(a.Str("language_code")); lang != "" {
			if len(lang) != 2 || strings.Trim(lang, "abcdefghijklmnopqrstuvwxyz") != "" || body["model_id"] == elevenModel {
				return "", errors.New("use um código de idioma de duas letras, como pt, ou omita language_code para Multilingual v2")
			}
			body["language_code"] = lang
		}
		if seed, ok := optionalInt(a, "seed", 0, 2147483647); ok {
			body["seed"] = seed
		} else if _, present := a["seed"]; present {
			return "", errors.New("seed deve ser um inteiro entre 0 e 2147483647")
		}
		if !isV4 {
			if prev := a.Str("previous_text"); prev != "" {
				body["previous_text"] = prev
			}
			if next := a.Str("next_text"); next != "" {
				body["next_text"] = next
			}
		}
		outFmt := elevenOutputFormat(a.Str("output_format"))
		if a.Bool("timestamps") {
			return e.speechWithTimestamps(ctx, env, endpoint+"/with-timestamps?output_format="+url.QueryEscape(outFmt), body, a.Str("arquivo"), outFmt, whoName(voice, name))
		}
		audio, err := e.send(ctx, env, request{Method: "POST",
			URL:    e.base() + endpoint + "?output_format=" + url.QueryEscape(outFmt),
			Header: map[string]string{"Accept": "audio/mpeg"},
			Body:   body})
		if err != nil {
			return "", err
		}
		if len(audio) == 0 || json.Valid(audio) {
			return "", errors.New("a ElevenLabs não retornou áudio")
		}
		path, err := saveElevenAudio(env, a.Str("arquivo"), "fala", outFmt, audio)
		if err != nil {
			return "", err
		}
		return fmt.Sprintf("Áudio salvo em %s (%d KB, voz %s, modelo %s, %d caracteres).", path, len(audio)>>10, whoName(voice, name), body["model_id"], len([]rune(text))), nil

	case "elevenlabs_uso":
		s, err := e.subscription(ctx, env)
		if err != nil {
			return "", err
		}
		out := fmt.Sprintf("Plano %s: %d de %d caracteres usados (%d restantes).", s.Tier, s.Used, s.Limit, max(0, s.Limit-s.Used))
		if s.ResetsUnix > 0 {
			out += " Renova em " + time.Unix(s.ResetsUnix, 0).In(env.zone()).Format("02/01/2006") + "."
		}
		return out, nil
	}
	return e.callExtra(ctx, env, tool, a)
}
