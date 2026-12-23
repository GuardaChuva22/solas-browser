package connect

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"net/url"
	"path/filepath"
	"strings"
)

// Deepgram turns speech into text (Nova-3). Each account brings its own free
// credit: the owner may connect several keys and the calls move to the next
// one when a key runs out (Pooled). The live dictation of the AI area also
// uses these keys, before ElevenLabs.
type Deepgram struct{ BaseURL string }

func (d *Deepgram) base() string {
	if d.BaseURL != "" {
		return strings.TrimRight(d.BaseURL, "/")
	}
	return "https://api.deepgram.com"
}

func (*Deepgram) Info() Info {
	return Info{Kind: "deepgram", Name: "Deepgram", Ready: true, Category: "Mídia e áudio", Auth: "token", Apps: []string{"Deepgram"},
		Description: "Fala em texto com o Nova-3: ditado ao vivo na Área de IA e transcrição de arquivos. Conecte várias chaves: quando o crédito de uma acaba, o Solas passa para a próxima e depois para a ElevenLabs.",
		Help: "Em console.deepgram.com (US$ 200 de crédito grátis, sem cartão): API Keys → Create a New API Key → permissão Member ou superior → copie a chave. " +
			"Para somar o crédito de outra conta, adicione a chave dela também.",
		HelpURL: "https://console.deepgram.com/"}
}

// Pooled: every key is tried in turn.
func (*Deepgram) Pooled() {}

func (*Deepgram) Tools() []Tool {
	return []Tool{
		{Name: "deepgram_transcrever", Risk: Send,
			Description: "Transcreve um arquivo local de áudio com o Deepgram Nova-3, com pontuação. Pode separar falantes. Gasta crédito do Deepgram.",
			Params:      `{"type":"object","properties":{"arquivo":{"type":"string","description":"Caminho absoluto do áudio local."},"idioma":{"type":"string","description":"Código do idioma (padrão pt-BR); multi para fala que mistura idiomas."},"separar_falantes":{"type":"boolean","description":"Identificar quem fala em cada trecho."}},"required":["arquivo"]}`,
			Summary:     func(a Args) string { return "transcrever " + filepath.Base(a.Str("arquivo")) }},
		{Name: "deepgram_saldo", Risk: Read,
			Description: "Crédito restante da conta Deepgram (a chave precisa de permissão para ler cobrança).",
			Params:      `{"type":"object","properties":{}}`,
			Summary:     func(Args) string { return "leu o saldo do Deepgram" }},
	}
}

func (d *Deepgram) do(ctx context.Context, env *Env, req request, out any) error {
	key := strings.TrimSpace(env.Cred.Token)
	if key == "" {
		return &AuthError{Msg: "falta a chave do Deepgram"}
	}
	req.URL = d.base() + req.URL
	req.Header = map[string]string{"Authorization": "Token " + key}
	err := callJSON(ctx, req, out)
	var ae *APIError
	if errors.As(err, &ae) && ae.Status == 402 {
		return &CreditError{Msg: "a conta do Deepgram ficou sem crédito"}
	}
	return err
}

// Check asks for a temporary token: that proves the key works and that it can
// open the live dictation.
func (d *Deepgram) Check(ctx context.Context, env *Env) (string, error) {
	var tok struct {
		Token string `json:"access_token"`
	}
	if err := d.do(ctx, env, request{Method: "POST", URL: "/v1/auth/grant", Body: map[string]any{}}, &tok); err != nil {
		var ae *APIError
		if errors.As(err, &ae) && ae.Status == 403 {
			return "", &AuthError{Msg: "a chave não tem permissão para o ditado ao vivo; crie outra no Deepgram com permissão Member ou superior"}
		}
		if IsAuth(err) || errors.As(err, &ae) && ae.Status < 500 {
			return "", &AuthError{Msg: "o Deepgram recusou a chave; copie de novo em console.deepgram.com → API Keys"}
		}
		return "", err
	}
	name := "conta"
	if p, err := d.project(ctx, env); err == nil && p.Name != "" {
		name = p.Name
	}
	return name + " · …" + tail(strings.TrimSpace(env.Cred.Token)), nil
}

type deepgramProject struct {
	ID   string `json:"project_id"`
	Name string `json:"name"`
}

func (d *Deepgram) project(ctx context.Context, env *Env) (deepgramProject, error) {
	var out struct {
		Projects []deepgramProject `json:"projects"`
	}
	if err := d.do(ctx, env, request{Method: "GET", URL: "/v1/projects"}, &out); err != nil {
		return deepgramProject{}, err
	}
	if len(out.Projects) == 0 {
		return deepgramProject{}, errors.New("a chave não vê nenhum projeto do Deepgram")
	}
	return out.Projects[0], nil
}

func (d *Deepgram) balance(ctx context.Context, env *Env) (float64, error) {
	p, err := d.project(ctx, env)
	if err != nil {
		return 0, err
	}
	var out struct {
		Balances []struct {
			Amount float64 `json:"amount"`
		} `json:"balances"`
	}
	if err := d.do(ctx, env, request{Method: "GET", URL: "/v1/projects/" + url.PathEscape(p.ID) + "/balances"}, &out); err != nil {
		return 0, err
	}
	if len(out.Balances) == 0 {
		return 0, errors.New("o Deepgram não informou o saldo")
	}
	sum := 0.0
	for _, b := range out.Balances {
		sum += b.Amount
	}
	return sum, nil
}

// Usage measures the balance against the US$ 200 every account starts with.
func (d *Deepgram) Usage(ctx context.Context, env *Env) (Usage, error) {
	left, err := d.balance(ctx, env)
	if err != nil {
		return Usage{}, err
	}
	l := int64(math.Floor(math.Max(0, left)))
	limit := max(int64(200), l)
	return Usage{Used: limit - l, Limit: limit, Unit: "US$"}, nil
}

func (d *Deepgram) Call(ctx context.Context, env *Env, tool string, a Args) (string, error) {
	switch tool {
	case "deepgram_transcrever":
		_, mt, data, err := readLocalMediaFile(a.Str("arquivo"), false)
		if err != nil {
			return "", err
		}
		return d.listen(ctx, env, a.Str("idioma"), mt, data, a.Bool("separar_falantes"))
	case "deepgram_saldo":
		left, err := d.balance(ctx, env)
		if err != nil {
			return "", err
		}
		return fmt.Sprintf("Crédito restante: US$ %.2f", left), nil
	}
	return "", errors.New("ferramenta desconhecida: " + tool)
}

// Transcribe is the file path of the dictation, used when it could not go live.
func (d *Deepgram) Transcribe(ctx context.Context, env *Env, _, mime string, audio []byte) (string, error) {
	return d.listen(ctx, env, "", mime, audio, false)
}

func (d *Deepgram) listen(ctx context.Context, env *Env, lang, mime string, audio []byte, speakers bool) (string, error) {
	if len(audio) == 0 {
		return "", errors.New("áudio vazio")
	}
	if lang == "" {
		lang = "pt-BR"
	}
	if mime == "" {
		mime = "application/octet-stream"
	}
	q := url.Values{"model": {"nova-3"}, "language": {lang}, "smart_format": {"true"}}
	if speakers {
		q.Set("diarize", "true")
		q.Set("utterances", "true")
	}
	var out struct {
		Results struct {
			Channels []struct {
				Alternatives []struct {
					Transcript string `json:"transcript"`
				} `json:"alternatives"`
			} `json:"channels"`
			Utterances []struct {
				Speaker    json.Number `json:"speaker"`
				Transcript string      `json:"transcript"`
			} `json:"utterances"`
		} `json:"results"`
	}
	if err := d.do(ctx, env, request{Method: "POST", URL: "/v1/listen?" + q.Encode(), Body: audio, ContentType: mime}, &out); err != nil {
		return "", err
	}
	text := ""
	if len(out.Results.Utterances) > 0 {
		var b strings.Builder
		for _, u := range out.Results.Utterances {
			fmt.Fprintf(&b, "Falante %s: %s\n", u.Speaker, u.Transcript)
		}
		text = b.String()
	} else if c := out.Results.Channels; len(c) > 0 && len(c[0].Alternatives) > 0 {
		text = c[0].Alternatives[0].Transcript
	}
	if text = strings.TrimSpace(text); text == "" {
		return "", errors.New("não deu para entender a fala do áudio")
	}
	return text, nil
}
