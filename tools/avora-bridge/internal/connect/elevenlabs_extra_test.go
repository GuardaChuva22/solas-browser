package connect

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

type elevenTestFiles struct{}

func (elevenTestFiles) Save(name string, data []byte) (string, error) {
	if !strings.HasPrefix(name, "audio/") || string(data) != "ID3audio" {
		return "", fmt.Errorf("unexpected audio: %s %q", name, string(data))
	}
	return name, nil
}

func TestElevenCatalog(t *testing.T) {
	file := filepath.Join(t.TempDir(), "audio.wav")
	if err := os.WriteFile(file, []byte("RIFF"), 0600); err != nil {
		t.Fatal(err)
	}
	id := "abcdefghijklmnopqrst"
	b64 := base64.StdEncoding.EncodeToString([]byte("ID3audio"))
	cases := map[string]struct {
		route    string
		args     Args
		response string
	}{
		"elevenlabs_modelos":           {"GET /v1/models", nil, "[]"},
		"elevenlabs_voz":               {"GET /v1/voices/" + id, Args{"voice_id": id}, "{}"},
		"elevenlabs_configuracoes_voz": {"GET /v1/voices/" + id + "/settings", Args{"voice_id": id}, "{}"},
		"elevenlabs_historico":         {"GET /v1/history?page_size=10", nil, `{"history":[]}`},
		"elevenlabs_baixar":            {"GET /v1/history/abc/audio", Args{"history_item_id": "abc"}, "ID3audio"},
		"elevenlabs_historico_excluir": {"DELETE /v1/history/abc", Args{"history_item_id": "abc"}, `{"status":"ok"}`},
		"elevenlabs_dicionarios":       {"GET /v1/pronunciation-dictionaries?page_size=20", nil, `{"pronunciation_dictionaries":[]}`},
		"elevenlabs_efeito":            {"POST /v1/sound-generation?output_format=mp3_44100_128", Args{"texto": "rain", "duracao": 1.5, "prompt_influence": 0.6, "loop": true}, "ID3audio"},
		"elevenlabs_musica":            {"POST /v1/music?output_format=mp3_44100_128", Args{"prompt": "upbeat lo-fi beat", "duracao_ms": float64(15000), "instrumental": true}, "ID3audio"},
		"elevenlabs_dialogo":           {"POST /v1/text-to-dialogue?output_format=mp3_44100_128", Args{"falas": []any{map[string]any{"texto": "oi", "voz": id}}}, "ID3audio"},
		"elevenlabs_mudar_voz":         {"POST /v1/speech-to-speech/" + id + "?output_format=mp3_44100_128", Args{"arquivo_entrada": file, "voz": id}, "ID3audio"},
		"elevenlabs_isolar_voz":        {"POST /v1/audio-isolation", Args{"arquivo_entrada": file}, "ID3audio"},
		"elevenlabs_transcrever":       {"POST /v1/speech-to-text", Args{"arquivo": file}, `{"text":"ok"}`},
		"elevenlabs_alinhar":           {"POST /v1/forced-alignment", Args{"arquivo": file, "texto": "oi"}, `{"words":[]}`},
		"elevenlabs_criar_voz":         {"POST /v1/text-to-voice/design?output_format=mp3_44100_128", Args{"descricao": "A warm deep Brazilian male narrator voice"}, fmt.Sprintf(`{"previews":[{"audio_base_64":%q,"generated_voice_id":"gv1","duration_secs":3.2}]}`, b64)},
		"elevenlabs_salvar_voz":        {"POST /v1/text-to-voice", Args{"generated_voice_id": "gv1", "nome": "Locutor", "descricao": "Voz grave"}, `{"voice_id":"v1"}`},
		"elevenlabs_clonar_voz":        {"POST /v1/voices/add", Args{"nome": "Clone", "arquivos": []any{file}}, `{"voice_id":"v2"}`},
		"elevenlabs_biblioteca_vozes":  {"GET /v1/shared-voices", Args{"busca": "brazilian"}, `{"voices":[{"public_owner_id":"own1","voice_id":"v3","name":"Carlos"}]}`},
		"elevenlabs_adicionar_voz":     {"POST /v1/voices/add/own1/v3", Args{"public_owner_id": "own1", "voice_id": "v3", "nome": "Carlos"}, `{"voice_id":"v3"}`},
		"elevenlabs_dublar":            {"POST /v1/dubbing", Args{"idioma_destino": "pt", "arquivo": file}, `{"dubbing_id":"dub1"}`},
		"elevenlabs_dublagem":          {"GET /v1/dubbing/dub1", Args{"dubbing_id": "dub1"}, `{"dubbing_id":"dub1","status":"dubbed"}`},
		"elevenlabs_uso":               {"GET /v1/user/subscription", nil, `{"tier":"free"}`},
		"elevenlabs_vozes":             {"GET /v2/voices", nil, `{"voices":[]}`},
		"elevenlabs_falar":             {"POST /v1/text-to-speech/" + id + "?output_format=mp3_44100_128", Args{"texto": "hello", "voz": id}, "ID3audio"},
	}
	mcpOnly := map[string]bool{"elevenlabs_mcp_listar": true, "elevenlabs_mcp_chamar": true}
	for _, tool := range (&ElevenLabs{}).Tools() {
		if !json.Valid([]byte(tool.Params)) {
			t.Fatalf("invalid json schema for %s", tool.Name)
		}
		if mcpOnly[tool.Name] {
			delete(mcpOnly, tool.Name)
			continue
		}
		c, ok := cases[tool.Name]
		if !ok {
			t.Fatalf("missing test case for %s", tool.Name)
		}
		delete(cases, tool.Name)
		t.Run(tool.Name, func(t *testing.T) {
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				route := r.Method + " " + r.URL.RequestURI()
				if tool.Name == "elevenlabs_vozes" || tool.Name == "elevenlabs_biblioteca_vozes" {
					route = r.Method + " " + r.URL.Path
				}
				if route != c.route {
					t.Errorf("got %s want %s", route, c.route)
				}
				fmt.Fprint(w, c.response)
			}))
			defer server.Close()
			e := &ElevenLabs{BaseURL: server.URL}
			env := &Env{Cred: &Cred{Token: "fixture"}, Files: elevenTestFiles{}}
			got, err := e.Call(context.Background(), env, tool.Name, c.args)
			if err != nil || got == "" {
				t.Fatalf("got %q %v", got, err)
			}
		})
	}
	if len(cases) != 0 || len(mcpOnly) != 0 {
		t.Fatalf("untested cases=%v mcpOnly=%v", cases, mcpOnly)
	}
}

func TestElevenV4WithoutModelListPermission(t *testing.T) {
	var calls []string
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls = append(calls, r.URL.Path)
		switch r.URL.Path {
		case "/v1/models":
			w.WriteHeader(403)
			fmt.Fprint(w, `{"detail":{"message":"OAuth token does not have required permissions: models_read"}}`)
		case "/v1/text-to-dialogue":
			var body struct {
				Model  string `json:"model_id"`
				Lang   string `json:"language_code"`
				Inputs []struct {
					Voice string `json:"voice_id"`
					Text  string `json:"text"`
				} `json:"inputs"`
			}
			if r.Method != "POST" || json.NewDecoder(r.Body).Decode(&body) != nil || body.Model != "eleven_v4" || body.Lang != "pt" || len(body.Inputs) != 1 || body.Inputs[0].Voice != "abcdefghijklmnopqrst" || body.Inputs[0].Text != "teste" {
				t.Error("invalid dialogue request")
			}
			fmt.Fprint(w, "ID3audio")
		default:
			t.Errorf("unexpected %s", r.URL.Path)
			w.WriteHeader(404)
		}
	}))
	defer server.Close()
	e := &ElevenLabs{BaseURL: server.URL}
	env := &Env{Cred: &Cred{Token: "fixture"}, Files: elevenTestFiles{}}
	list, err := e.Call(context.Background(), env, "elevenlabs_modelos", nil)
	if err != nil || !json.Valid([]byte(list)) || !strings.Contains(list, `"catalogo_da_conta":false`) {
		t.Fatal(list, err)
	}
	out, err := e.Call(context.Background(), env, "elevenlabs_falar", Args{"model_id": "eleven_v4", "voz": "abcdefghijklmnopqrst", "language_code": "pt", "texto": "teste"})
	if err != nil || !strings.Contains(out, "eleven_v4") || len(calls) != 2 {
		t.Fatal(out, err, calls)
	}
}

func TestElevenHostedMCPBridge(t *testing.T) {
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			ID     json.RawMessage `json:"id"`
			Method string          `json:"method"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		w.Header().Set("Content-Type", "application/json")
		switch req.Method {
		case "initialize":
			fmt.Fprintf(w, `{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":"2025-06-18","serverInfo":{"name":"elevenlabs"}}}`, req.ID)
		case "notifications/initialized":
			w.WriteHeader(202)
		case "tools/list":
			fmt.Fprintf(w, `{"jsonrpc":"2.0","id":%s,"result":{"tools":[{"name":"text_to_sound_effects","description":"Generate SFX","inputSchema":{"type":"object","properties":{"text":{"type":"string"}}}}]}}`, req.ID)
		case "tools/call":
			fmt.Fprintf(w, `{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"sfx ok"}]}}`, req.ID)
		default:
			w.WriteHeader(404)
		}
	}))
	defer server.Close()
	e := &ElevenLabs{MCPURL: server.URL, HTTP: server.Client()}
	env := &Env{Cred: &Cred{Token: "oauth-tok", Extra: map[string]string{"login": "oauth"}}, Files: elevenTestFiles{}}
	listed, err := e.Call(context.Background(), env, "elevenlabs_mcp_listar", Args{"busca": "sound"})
	if err != nil || !strings.Contains(listed, "text_to_sound_effects") {
		t.Fatalf("list got %q %v", listed, err)
	}
	called, err := e.Call(context.Background(), env, "elevenlabs_mcp_chamar", Args{"ferramenta": "text_to_sound_effects", "argumentos": map[string]any{"text": "explosion"}})
	if err != nil || !strings.Contains(called, "sfx ok") {
		t.Fatalf("call got %q %v", called, err)
	}
}
