package connect

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math"
	"mime"
	"mime/multipart"
	"net/textproto"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"

	"solas-avora-bridge/internal/mcp"
)

func elevenExtraTools() []Tool {
	const empty = `{"type":"object","properties":{}}`
	const voice = `{"type":"object","properties":{"voice_id":{"type":"string"}},"required":["voice_id"]}`
	return []Tool{
		{Name: "elevenlabs_modelos", Risk: Read, Description: "Consulta o catálogo de modelos da conta. Sem models_read, informa IDs públicos de referência. Consulta opcional para gerar voz.", Params: empty, Summary: func(Args) string { return "modelos de voz" }},
		{Name: "elevenlabs_voz", Risk: Read, Description: "Consulta detalhes de uma voz pelo ID retornado por elevenlabs_vozes.", Params: voice, Summary: func(Args) string { return "detalhes da voz" }},
		{Name: "elevenlabs_configuracoes_voz", Risk: Read, Description: "Lê estabilidade, similaridade, estilo e demais ajustes da voz.", Params: voice, Summary: func(Args) string { return "ajustes da voz" }},
		{Name: "elevenlabs_dialogo", Risk: Write,
			Description: "Gera diálogo multi-voz (Text-to-Dialogue, ideal para eleven_v4 ou eleven_v3) salvando MP3 em audio/. Consome créditos.",
			Params: `{"type":"object","properties":{"falas":{"type":"array","minItems":1,"maxItems":50,"items":{"type":"object","properties":{"texto":{"type":"string"},"voz":{"type":"string","description":"ID de 20 caracteres ou nome da voz."}},"required":["texto","voz"]}},"model_id":{"type":"string","description":"Ex.: eleven_v4 (padrão) ou eleven_v3."},"language_code":{"type":"string","pattern":"^[a-z]{2}$","description":"Idioma opcional ISO 639-1, ex.: pt."},"seed":{"type":"integer","minimum":0,"maximum":2147483647},"output_format":{"type":"string"},"arquivo":{"type":"string"}},"required":["falas"]}`,
			Summary: func(Args) string { return "gerar diálogo multi-voz" }},
		{Name: "elevenlabs_efeito", Risk: Write,
			Description: "Gera efeito sonoro (SFX) em MP3 a partir de uma descrição em inglês ou português. Suporta duração (0,5–30s), loop contínuo e fidelidade ao prompt. Consome créditos.",
			Params: `{"type":"object","properties":{"texto":{"type":"string","minLength":1,"maxLength":450,"description":"Descrição detalhada do efeito sonoro."},"duracao":{"type":"number","minimum":0.5,"maximum":30,"description":"Duração opcional em segundos (0.5 a 30)."},"prompt_influence":{"type":"number","minimum":0,"maximum":1,"description":"Aderência ao prompt (0 a 1; padrão 0.3)."},"loop":{"type":"boolean","description":"Se true, gera efeito em loop perfeito sem emenda."},"model_id":{"type":"string","description":"Modelo opcional, ex.: eleven_text_to_sound_v2."},"output_format":{"type":"string","description":"Ex.: mp3_44100_128 (padrão), mp3_44100_192."},"arquivo":{"type":"string","description":"Nome opcional do arquivo em audio/."}},"required":["texto"]}`,
			Summary: func(a Args) string { return "gerar efeito sonoro" + quoted(a.Str("texto")) }},
		{Name: "elevenlabs_musica", Risk: Write,
			Description: "Compõe música completa (com vocal ou 100% instrumental) a partir de um prompt ou composition_plan e salva em audio/. Consome créditos.",
			Params: `{"type":"object","properties":{"prompt":{"type":"string","maxLength":4100,"description":"Descrição da música (gênero, clima, instrumentos, BPM, letra). Não combine com composition_plan."},"composition_plan":{"type":"object","description":"Plano estruturado de seções da ElevenLabs (alternativa ao prompt)."},"duracao_ms":{"type":"integer","minimum":3000,"maximum":600000,"description":"Duração alvo em milissegundos (3000 a 600000)."},"instrumental":{"type":"boolean","description":"Se true, força música 100% instrumental (sem vocais)."},"model_id":{"type":"string","description":"Ex.: music_v1 (padrão)."},"seed":{"type":"integer","minimum":0,"maximum":2147483647},"output_format":{"type":"string"},"arquivo":{"type":"string"}},"additionalProperties":false}`,
			Summary: func(a Args) string { return "compor música" + quoted(a.Str("prompt")) }},
		{Name: "elevenlabs_mudar_voz", Risk: Write,
			Description: "Voice Changer (Speech-to-Speech): converte a fala de um áudio local (até 25 MiB) para outra voz mantendo entonação e ritmo. Salva em audio/.",
			Params: `{"type":"object","properties":{"arquivo_entrada":{"type":"string","description":"Caminho absoluto do áudio local (MP3, WAV, M4A, AAC, OGG, OPUS, FLAC, WebM)."},"voz":{"type":"string","description":"ID de 20 caracteres ou nome da voz de destino."},"model_id":{"type":"string","description":"Ex.: eleven_multilingual_sts_v2 (padrão) ou eleven_english_sts_v2."},"remover_ruido":{"type":"boolean","description":"Se true, remove ruído de fundo antes da conversão."},"output_format":{"type":"string"},"arquivo":{"type":"string","description":"Nome opcional do arquivo de saída."}},"required":["arquivo_entrada","voz"]}`,
			Summary: func(a Args) string { return "mudar voz de " + filepath.Base(a.Str("arquivo_entrada")) }},
		{Name: "elevenlabs_isolar_voz", Risk: Write,
			Description: "Audio Isolation: remove ruído de fundo, música e eco de um áudio local (até 25 MiB) isolando a voz limpa em audio/.",
			Params: `{"type":"object","properties":{"arquivo_entrada":{"type":"string","description":"Caminho absoluto do áudio local."},"arquivo":{"type":"string","description":"Nome opcional do arquivo de saída."}},"required":["arquivo_entrada"]}`,
			Summary: func(a Args) string { return "isolar voz de " + filepath.Base(a.Str("arquivo_entrada")) }},
		{Name: "elevenlabs_transcrever", Risk: Send,
			Description: "Transcreve áudio local (até 25 MiB) com ElevenLabs Scribe (scribe_v1 ou scribe_v2). Suporta diarização (separar falantes), eventos sonoros e timestamps. Exige API Key com Speech to Text.",
			Params: `{"type":"object","properties":{"arquivo":{"type":"string","description":"Caminho absoluto de áudio local MP3, WAV, M4A, AAC, OGG, OPUS, FLAC ou WebM."},"model_id":{"type":"string","description":"scribe_v1 (padrão) ou scribe_v2."},"language_code":{"type":"string","description":"Código de idioma opcional, ex.: por ou pt."},"diarize":{"type":"boolean","description":"Identificar diferentes falantes."},"tag_audio_events":{"type":"boolean","description":"Marcar eventos como risadas/aplausos."},"timestamps":{"type":"boolean","description":"Se true, retorna JSON completo com timestamps por palavra."}},"required":["arquivo"]}`,
			Summary: func(a Args) string { return "transcrever " + filepath.Base(a.Str("arquivo")) }},
		{Name: "elevenlabs_alinhar", Risk: Send,
			Description: "Forced Alignment: alinha um áudio local (até 25 MiB) a uma transcrição e retorna timestamps exatos por palavra e caractere (ideal para legendas sincronizadas).",
			Params: `{"type":"object","properties":{"arquivo":{"type":"string","description":"Caminho absoluto do áudio local."},"texto":{"type":"string","minLength":1,"description":"Transcrição exata do áudio."}},"required":["arquivo","texto"]}`,
			Summary: func(a Args) string { return "alinhar áudio " + filepath.Base(a.Str("arquivo")) }},
		{Name: "elevenlabs_criar_voz", Risk: Write,
			Description: "Voice Design: cria prévias de voz totalmente novas a partir de uma descrição textual e salva os MP3s em audio/ com seus generated_voice_id.",
			Params: `{"type":"object","properties":{"descricao":{"type":"string","minLength":20,"maxLength":1000,"description":"Descrição detalhada da voz (timbre, idade, sotaque, emoção)."},"texto":{"type":"string","minLength":100,"maxLength":1000,"description":"Texto de prévia (100–1000 chars). Se omitido, a ElevenLabs gera automaticamente."},"model_id":{"type":"string","description":"Ex.: eleven_ttv_v3 ou eleven_multilingual_ttv_v2."},"loudness":{"type":"number","minimum":-1,"maximum":1},"guidance_scale":{"type":"number","minimum":0,"maximum":100},"seed":{"type":"integer","minimum":0,"maximum":2147483647}},"required":["descricao"]}`,
			Summary: func(a Args) string { return "criar voz por descrição" + quoted(a.Str("descricao")) }},
		{Name: "elevenlabs_salvar_voz", Risk: Write,
			Description: "Salva na conta uma voz criada por elevenlabs_criar_voz usando o generated_voice_id retornado.",
			Params: `{"type":"object","properties":{"generated_voice_id":{"type":"string"},"nome":{"type":"string","minLength":1,"maxLength":100},"descricao":{"type":"string","minLength":1,"maxLength":1000}},"required":["generated_voice_id","nome","descricao"]}`,
			Summary: func(a Args) string { return "salvar voz" + quoted(a.Str("nome")) }},
		{Name: "elevenlabs_clonar_voz", Risk: Send,
			Description: "Instant Voice Cloning (IVC): clona uma voz na conta a partir de 1 a 5 arquivos de áudio locais (até 25 MiB cada).",
			Params: `{"type":"object","properties":{"nome":{"type":"string","minLength":1,"maxLength":100},"arquivos":{"type":"array","minItems":1,"maxItems":5,"items":{"type":"string"},"description":"Caminhos absolutos dos áudios de amostra."},"descricao":{"type":"string"},"remover_ruido":{"type":"boolean"}},"required":["nome","arquivos"]}`,
			Summary: func(a Args) string { return "clonar voz" + quoted(a.Str("nome")) }},
		{Name: "elevenlabs_biblioteca_vozes", Risk: Read,
			Description: "Pesquisa vozes públicas na Voice Library da ElevenLabs por termo, idioma, gênero, idade, sotaque ou categoria.",
			Params: `{"type":"object","properties":{"busca":{"type":"string"},"idioma":{"type":"string","description":"Ex.: pt, en, es."},"genero":{"type":"string","description":"male, female ou neutral."},"idade":{"type":"string","description":"young, middle_aged ou old."},"sotaque":{"type":"string"},"categoria":{"type":"string","description":"Ex.: professional, famous, high_quality."},"limite":{"type":"integer","minimum":1,"maximum":100}}}`,
			Summary: func(a Args) string { return "buscar biblioteca de vozes" + quoted(a.Str("busca")) }},
		{Name: "elevenlabs_adicionar_voz", Risk: Write,
			Description: "Adiciona uma voz da Voice Library pública à conta usando public_owner_id e voice_id.",
			Params: `{"type":"object","properties":{"public_owner_id":{"type":"string"},"voice_id":{"type":"string"},"nome":{"type":"string","minLength":1,"maxLength":100}},"required":["public_owner_id","voice_id","nome"]}`,
			Summary: func(a Args) string { return "adicionar voz" + quoted(a.Str("nome")) }},
		{Name: "elevenlabs_dublar", Risk: Send,
			Description: "Inicia um projeto de dublagem de áudio/vídeo (arquivo local até 25 MiB ou URL) para outro idioma. Retorna dubbing_id.",
			Params: `{"type":"object","properties":{"idioma_destino":{"type":"string","minLength":2,"maxLength":16,"description":"Idioma alvo ISO, ex.: pt, en, es."},"idioma_origem":{"type":"string","description":"Idioma de origem opcional (vazio = detectar automaticamente)."},"arquivo":{"type":"string","description":"Caminho absoluto de áudio/vídeo local (MP3, WAV, M4A, MP4, WebM, MOV)."},"url":{"type":"string","description":"URL pública alternativa ao arquivo local."},"nome":{"type":"string"},"num_falantes":{"type":"integer","minimum":0,"maximum":20},"watermark":{"type":"boolean"}},"required":["idioma_destino"]}`,
			Summary: func(a Args) string { return "dublar para " + a.Str("idioma_destino") }},
		{Name: "elevenlabs_dublagem", Risk: Read,
			Description: "Consulta o status de uma dublagem pelo dubbing_id ou baixa o áudio dublado em audio/ quando baixar_idioma é informado.",
			Params: `{"type":"object","properties":{"dubbing_id":{"type":"string"},"baixar_idioma":{"type":"string","description":"Opcional: código do idioma (ex.: pt) para baixar o áudio dublado."},"arquivo":{"type":"string"}},"required":["dubbing_id"]}`,
			Summary: func(a Args) string { return "dublagem " + a.Str("dubbing_id") }},
		{Name: "elevenlabs_historico", Risk: Read, Description: "Lista gerações recentes e IDs para baixar áudio. Requer leitura do histórico.", Params: `{"type":"object","properties":{"limite":{"type":"integer","minimum":1,"maximum":50},"voice_id":{"type":"string"},"apos_id":{"type":"string"}}}`, Summary: func(Args) string { return "histórico de áudio" }},
		{Name: "elevenlabs_baixar", Risk: Write, Description: "Salva em audio/ o áudio de um item do histórico, sem gerar novamente.", Params: `{"type":"object","properties":{"history_item_id":{"type":"string"},"arquivo":{"type":"string"}},"required":["history_item_id"]}`, Summary: func(Args) string { return "baixar áudio do histórico" }},
		{Name: "elevenlabs_historico_excluir", Risk: Delete, Description: "Remove permanentemente um item do histórico da conta.", Params: `{"type":"object","properties":{"history_item_id":{"type":"string"}},"required":["history_item_id"]}`, Summary: func(Args) string { return "excluir item do histórico" }},
		{Name: "elevenlabs_dicionarios", Risk: Read, Description: "Lista dicionários de pronúncia da conta.", Params: `{"type":"object","properties":{"limite":{"type":"integer","minimum":1,"maximum":100}}}`, Summary: func(Args) string { return "dicionários de pronúncia" }},
		{Name: "elevenlabs_mcp_listar", Risk: Read,
			Description: "Lista ferramentas disponíveis no servidor MCP oficial da ElevenLabs (efeitos sonoros, música, imagem, vídeo, Flows, ElevenAgents, vozes) usando contas conectadas por login OAuth.",
			Params: `{"type":"object","properties":{"busca":{"type":"string","description":"Filtro opcional por nome ou descrição."}}}`,
			Summary: func(a Args) string { return "ferramentas MCP ElevenLabs" + quoted(a.Str("busca")) }},
		{Name: "elevenlabs_mcp_chamar", Risk: Write,
			Description: "Executa qualquer ferramenta do servidor MCP oficial da ElevenLabs (ex.: SFX, música, Flows, imagem, vídeo, agentes) usando conta OAuth. Salva mídia retornada automaticamente.",
			Params: `{"type":"object","properties":{"ferramenta":{"type":"string","description":"Nome exato da ferramenta retornado por elevenlabs_mcp_listar."},"argumentos":{"type":"object","description":"Argumentos JSON da ferramenta."}},"required":["ferramenta"]}`,
			Summary: func(a Args) string { return "MCP ElevenLabs: " + a.Str("ferramenta") }},
	}
}

var (
	elevenItemID   = regexp.MustCompile(`^[A-Za-z0-9_-]{1,128}$`)
	elevenFormatRe = regexp.MustCompile(`^[a-z0-9_]{3,40}$`)
)

func elevenOutputFormat(raw string) string {
	s := strings.TrimSpace(raw)
	if s != "" && elevenFormatRe.MatchString(s) {
		return s
	}
	return "mp3_44100_128"
}

func elevenExtFor(outFmt string, data []byte) string {
	if len(data) >= 4 && string(data[:4]) == "RIFF" {
		return ".wav"
	}
	if len(data) >= 4 && string(data[:4]) == "OggS" {
		return ".ogg"
	}
	if len(data) >= 8 && string(data[4:8]) == "ftyp" {
		return ".mp4"
	}
	if strings.HasPrefix(outFmt, "pcm_") || strings.HasPrefix(outFmt, "ulaw_") || strings.HasPrefix(outFmt, "alaw_") {
		return ".wav"
	}
	if strings.HasPrefix(outFmt, "opus_") {
		return ".ogg"
	}
	return ".mp3"
}

func saveElevenAudio(env *Env, requested, prefix, outFmt string, data []byte) (string, error) {
	if env.Files == nil {
		return "", errors.New("pasta de saída indisponível")
	}
	ext := elevenExtFor(outFmt, data)
	file := strings.TrimSpace(requested)
	if file == "" {
		if prefix == "fala" {
			file = "fala-" + env.now().In(env.zone()).Format("2006-01-02-150405") + ext
		} else {
			file = prefix + "-" + env.now().Format("20060102-150405.000000000") + ext
		}
	} else if !strings.Contains(filepath.Base(file), ".") {
		file += ext
	}
	return env.Files.Save("audio/"+strings.TrimPrefix(strings.TrimPrefix(file, "audio/"), `audio\`), data)
}

func whoName(id, name string) string {
	if name != "" {
		return name
	}
	return id
}

func optionalInt(a Args, key string, minV, maxV int64) (int64, bool) {
	raw, ok := a[key]
	if !ok {
		return 0, false
	}
	n, ok := raw.(float64)
	if !ok || math.Trunc(n) != n || n < float64(minV) || n > float64(maxV) {
		return 0, false
	}
	return int64(n), true
}

func (e *ElevenLabs) resolveVoice(ctx context.Context, env *Env, voice string) (string, string, error) {
	voice = strings.TrimSpace(voice)
	if voiceID.MatchString(voice) {
		return voice, "", nil
	}
	vs, err := e.voices(ctx, env, voice)
	if err != nil {
		return "", "", err
	}
	if len(vs) == 0 {
		return "", "", fmt.Errorf("não achei a voz %q; veja elevenlabs_vozes ou informe o ID de 20 caracteres", voice)
	}
	return vs[0].ID, vs[0].Name, nil
}

func (e *ElevenLabs) speechWithTimestamps(ctx context.Context, env *Env, endpoint string, body map[string]any, requested, outFmt, who string) (string, error) {
	var resp struct {
		AudioBase64         string          `json:"audio_base64"`
		Alignment           json.RawMessage `json:"alignment"`
		NormalizedAlignment json.RawMessage `json:"normalized_alignment"`
	}
	if err := e.getJSON(ctx, env, request{Method: "POST", URL: e.base() + endpoint, Body: body}, &resp); err != nil {
		return "", err
	}
	audio, err := base64.StdEncoding.DecodeString(resp.AudioBase64)
	if err != nil || len(audio) == 0 {
		return "", errors.New("a ElevenLabs não retornou áudio válido em base64")
	}
	path, err := saveElevenAudio(env, requested, "fala", outFmt, audio)
	if err != nil {
		return "", err
	}
	out, _ := json.Marshal(map[string]any{
		"arquivo":              path,
		"kb":                   len(audio) >> 10,
		"voz":                  who,
		"modelo":               body["model_id"],
		"alignment":            resp.Alignment,
		"normalized_alignment": resp.NormalizedAlignment,
	})
	return string(out), nil
}

func readLocalMediaFile(file string, allowVideo bool) (string, string, []byte, error) {
	ext := strings.ToLower(filepath.Ext(file))
	if !filepath.IsAbs(file) || strings.HasPrefix(file, `\\`) || strings.HasPrefix(file, "//") {
		return "", "", nil, fmt.Errorf("informe um caminho local absoluto")
	}
	valid := false
	switch ext {
	case ".mp3", ".wav", ".m4a", ".aac", ".ogg", ".opus", ".flac", ".webm":
		valid = true
	case ".mp4", ".mov", ".mkv":
		valid = allowVideo
	}
	if !valid {
		return "", "", nil, fmt.Errorf("formato de arquivo inválido: %s", ext)
	}
	f, err := os.Open(file)
	if err != nil {
		return "", "", nil, err
	}
	defer f.Close()
	const limit = 25 << 20
	info, err := f.Stat()
	if err != nil || !info.Mode().IsRegular() || info.Size() > limit {
		return "", "", nil, fmt.Errorf("use um arquivo de até 25 MiB")
	}
	data, err := io.ReadAll(io.LimitReader(f, limit+1))
	if err != nil {
		return "", "", nil, err
	}
	if len(data) > limit {
		return "", "", nil, fmt.Errorf("arquivo acima de 25 MiB")
	}
	mt := mime.TypeByExtension(ext)
	if mt == "" {
		mt = "application/octet-stream"
	}
	return filepath.Base(file), mt, data, nil
}

func writeMultipartFile(w *multipart.Writer, field, filename, contentType string, data []byte) error {
	h := textproto.MIMEHeader{}
	h.Set("Content-Disposition", `form-data; name="`+field+`"; filename="`+strings.ReplaceAll(orName(filename), `"`, "")+`"`)
	if contentType == "" {
		contentType = "application/octet-stream"
	}
	h.Set("Content-Type", contentType)
	part, err := w.CreatePart(h)
	if err != nil {
		return err
	}
	_, err = part.Write(data)
	return err
}

func wrapElevenPermErr(env *Env, tool string, err error) error {
	var apiErr *APIError
	if errors.As(err, &apiErr) && apiErr.Status == 403 && ByLogin(env.Cred) {
		return fmt.Errorf("%v — Dica: esta conta está conectada por login OAuth e o endpoint REST retornou 403. Tente chamar via elevenlabs_mcp_listar / elevenlabs_mcp_chamar (MCP oficial da ElevenLabs) ou conecte uma API Key com permissão completa em Conexões", err)
	}
	return err
}

func (e *ElevenLabs) callExtra(ctx context.Context, env *Env, tool string, a Args) (string, error) {
	var path string
	switch tool {
	case "elevenlabs_modelos":
		path = "/v1/models"

	case "elevenlabs_voz", "elevenlabs_configuracoes_voz":
		id := a.Str("voice_id")
		if !elevenItemID.MatchString(id) {
			return "", fmt.Errorf("voice_id inválido")
		}
		path = "/v1/voices/" + id
		if tool == "elevenlabs_configuracoes_voz" {
			path += "/settings"
		}

	case "elevenlabs_historico":
		q := url.Values{"page_size": {fmt.Sprint(a.Int("limite", 10, 1, 50))}}
		if v := a.Str("voice_id"); v != "" {
			q.Set("voice_id", v)
		}
		if id := a.Str("apos_id"); id != "" {
			q.Set("start_after_history_item_id", id)
		}
		path = "/v1/history?" + q.Encode()

	case "elevenlabs_historico_excluir":
		id := a.Str("history_item_id")
		if !elevenItemID.MatchString(id) {
			return "", fmt.Errorf("history_item_id inválido")
		}
		if _, err := e.send(ctx, env, request{Method: "DELETE", URL: e.base() + "/v1/history/" + id}); err != nil {
			return "", wrapElevenPermErr(env, tool, err)
		}
		return fmt.Sprintf("Item %s excluído do histórico.", id), nil

	case "elevenlabs_dicionarios":
		q := url.Values{"page_size": {fmt.Sprint(a.Int("limite", 20, 1, 100))}}
		path = "/v1/pronunciation-dictionaries?" + q.Encode()

	case "elevenlabs_biblioteca_vozes":
		q := url.Values{"page_size": {fmt.Sprint(a.Int("limite", 20, 1, 100))}}
		for param, key := range map[string]string{
			"search": "busca", "language": "idioma", "gender": "genero",
			"age": "idade", "accent": "sotaque", "category": "categoria",
		} {
			if v := strings.TrimSpace(a.Str(key)); v != "" {
				q.Set(param, v)
			}
		}
		var r struct {
			Voices []struct {
				PublicOwnerID string `json:"public_owner_id"`
				VoiceID       string `json:"voice_id"`
				Name          string `json:"name"`
				Accent        string `json:"accent"`
				Gender        string `json:"gender"`
				Age           string `json:"age"`
				Language      string `json:"language"`
				UseCase       string `json:"use_case"`
				Description   string `json:"description"`
				PreviewURL    string `json:"preview_url"`
			} `json:"voices"`
		}
		if err := e.getJSON(ctx, env, request{URL: e.base() + "/v1/shared-voices?" + q.Encode()}, &r); err != nil {
			return "", wrapElevenPermErr(env, tool, err)
		}
		if len(r.Voices) == 0 {
			return "Nenhuma voz encontrada na Voice Library.", nil
		}
		lines := make([]string, 0, len(r.Voices))
		for _, v := range r.Voices {
			meta := []string{}
			for _, m := range []string{v.Language, v.Gender, v.Age, v.Accent, v.UseCase} {
				if m != "" {
					meta = append(meta, m)
				}
			}
			line := fmt.Sprintf("%s (voice_id: %s | owner: %s) · %s", v.Name, v.VoiceID, v.PublicOwnerID, strings.Join(meta, ", "))
			if v.Description != "" {
				line += " — " + cut(v.Description, 140)
			}
			lines = append(lines, line)
		}
		return strings.Join(lines, "\n"), nil

	case "elevenlabs_adicionar_voz":
		owner := strings.TrimSpace(a.Str("public_owner_id"))
		vid := strings.TrimSpace(a.Str("voice_id"))
		name, err := a.Need("nome")
		if err != nil {
			return "", err
		}
		if !elevenItemID.MatchString(owner) || !elevenItemID.MatchString(vid) {
			return "", errors.New("public_owner_id ou voice_id inválido")
		}
		var out json.RawMessage
		err = e.getJSON(ctx, env, request{
			Method: "POST",
			URL:    e.base() + "/v1/voices/add/" + url.PathEscape(owner) + "/" + url.PathEscape(vid),
			Body:   map[string]any{"new_name": name},
		}, &out)
		if err != nil {
			return "", wrapElevenPermErr(env, tool, err)
		}
		return string(out), nil

	case "elevenlabs_dialogo":
		rawInputs, ok := a["falas"].([]any)
		if !ok || len(rawInputs) == 0 {
			return "", errors.New("informe ao menos uma fala em falas")
		}
		if len(rawInputs) > 50 {
			return "", errors.New("máximo de 50 falas por diálogo")
		}
		inputs := make([]map[string]string, 0, len(rawInputs))
		totalChars := 0
		for i, item := range rawInputs {
			m, ok := item.(map[string]any)
			if !ok {
				return "", fmt.Errorf("fala #%d inválida", i+1)
			}
			ma := Args(m)
			txt, err := ma.Need("texto")
			if err != nil {
				return "", fmt.Errorf("fala #%d: %v", i+1, err)
			}
			vid, _, err := e.resolveVoice(ctx, env, ma.Str("voz"))
			if err != nil {
				return "", fmt.Errorf("fala #%d: %v", i+1, err)
			}
			totalChars += len([]rune(txt))
			inputs = append(inputs, map[string]string{"text": txt, "voice_id": vid})
		}
		if totalChars > MaxSpeech {
			return "", fmt.Errorf("diálogo grande demais (%d caracteres, máx. %d)", totalChars, MaxSpeech)
		}
		model := strings.TrimSpace(a.Str("model_id"))
		if model == "" {
			model = "eleven_v4"
		}
		body := map[string]any{"inputs": inputs, "model_id": model}
		if lang := strings.TrimSpace(a.Str("language_code")); lang != "" {
			if len(lang) != 2 || strings.Trim(lang, "abcdefghijklmnopqrstuvwxyz") != "" {
				return "", errors.New("language_code deve ter 2 letras minúsculas, ex.: pt")
			}
			body["language_code"] = lang
		}
		if seed, ok := optionalInt(a, "seed", 0, 2147483647); ok {
			body["seed"] = seed
		} else if _, present := a["seed"]; present {
			return "", errors.New("seed inválido")
		}
		outFmt := elevenOutputFormat(a.Str("output_format"))
		data, err := e.send(ctx, env, request{
			Method: "POST",
			URL:    e.base() + "/v1/text-to-dialogue?output_format=" + url.QueryEscape(outFmt),
			Header: map[string]string{"Accept": "audio/mpeg"},
			Body:   body,
		})
		if err != nil {
			return "", wrapElevenPermErr(env, tool, err)
		}
		if len(data) == 0 || json.Valid(data) {
			return "", errors.New("a resposta não contém áudio")
		}
		path, err := saveElevenAudio(env, a.Str("arquivo"), "dialogo", outFmt, data)
		if err != nil {
			return "", err
		}
		return fmt.Sprintf("Diálogo salvo em %s (%d KB, %d falas, modelo %s, %d caracteres).", path, len(data)>>10, len(inputs), model, totalChars), nil

	case "elevenlabs_baixar", "elevenlabs_efeito", "elevenlabs_musica":
		outFmt := elevenOutputFormat(a.Str("output_format"))
		req := request{Header: map[string]string{"Accept": "audio/mpeg"}}
		name := "efeito"
		switch tool {
		case "elevenlabs_baixar":
			id := a.Str("history_item_id")
			if !elevenItemID.MatchString(id) {
				return "", fmt.Errorf("history_item_id inválido")
			}
			req.URL = e.base() + "/v1/history/" + id + "/audio"
			name = "historico-" + id
		case "elevenlabs_efeito":
			text, err := a.Need("texto")
			if err != nil {
				return "", err
			}
			if len([]rune(text)) > 450 {
				return "", fmt.Errorf("use até 450 caracteres")
			}
			body := map[string]any{"text": text}
			if v, ok := a["duracao"]; ok {
				n, valid := v.(float64)
				if !valid || n < 0.5 || n > 30 {
					return "", fmt.Errorf("duração deve estar entre 0,5 e 30 segundos")
				}
				body["duration_seconds"] = n
			}
			if v, ok := a["prompt_influence"]; ok {
				n, valid := v.(float64)
				if !valid || n < 0 || n > 1 {
					return "", fmt.Errorf("prompt_influence deve estar entre 0 e 1")
				}
				body["prompt_influence"] = n
			}
			if v, ok := a["loop"]; ok {
				b, valid := v.(bool)
				if !valid {
					return "", fmt.Errorf("loop deve ser booleano")
				}
				body["loop"] = b
			}
			if m := strings.TrimSpace(a.Str("model_id")); m != "" {
				body["model_id"] = m
			}
			req.Method = "POST"
			req.URL = e.base() + "/v1/sound-generation?output_format=" + url.QueryEscape(outFmt)
			req.Body = body
		case "elevenlabs_musica":
			name = "musica"
			prompt := strings.TrimSpace(a.Str("prompt"))
			plan, hasPlan := a["composition_plan"].(map[string]any)
			if prompt == "" && !hasPlan {
				return "", errors.New("informe prompt ou composition_plan")
			}
			if prompt != "" && hasPlan {
				return "", errors.New("informe apenas prompt OU composition_plan, não ambos")
			}
			if len([]rune(prompt)) > 4100 {
				return "", errors.New("prompt deve ter no máximo 4100 caracteres")
			}
			body := map[string]any{}
			if prompt != "" {
				body["prompt"] = prompt
				if ms, ok := optionalInt(a, "duracao_ms", 3000, 600000); ok {
					body["music_length_ms"] = ms
				} else if _, present := a["duracao_ms"]; present {
					return "", errors.New("duracao_ms deve ser inteiro entre 3000 e 600000")
				}
				if v, ok := a["instrumental"]; ok {
					b, valid := v.(bool)
					if !valid {
						return "", errors.New("instrumental deve ser booleano")
					}
					body["force_instrumental"] = b
				}
			} else {
				body["composition_plan"] = plan
			}
			if m := strings.TrimSpace(a.Str("model_id")); m != "" {
				body["model_id"] = m
			} else {
				body["model_id"] = "music_v1"
			}
			if seed, ok := optionalInt(a, "seed", 0, 2147483647); ok {
				body["seed"] = seed
			} else if _, present := a["seed"]; present {
				return "", errors.New("seed inválido")
			}
			req.Method = "POST"
			req.URL = e.base() + "/v1/music?output_format=" + url.QueryEscape(outFmt)
			req.Body = body
		}
		if env.Files == nil {
			return "", fmt.Errorf("pasta de saída indisponível")
		}
		data, err := e.send(ctx, env, req)
		if err != nil {
			return "", wrapElevenPermErr(env, tool, err)
		}
		if len(data) == 0 || json.Valid(data) {
			return "", fmt.Errorf("a resposta não contém áudio")
		}
		return saveElevenAudio(env, a.Str("arquivo"), name, outFmt, data)

	case "elevenlabs_mudar_voz":
		if env.Files == nil {
			return "", errors.New("pasta de saída indisponível")
		}
		fname, mt, data, err := readLocalMediaFile(a.Str("arquivo_entrada"), false)
		if err != nil {
			return "", err
		}
		vid, vname, err := e.resolveVoice(ctx, env, a.Str("voz"))
		if err != nil {
			return "", err
		}
		var buf bytes.Buffer
		w := multipart.NewWriter(&buf)
		if err := writeMultipartFile(w, "audio", fname, mt, data); err != nil {
			return "", err
		}
		model := strings.TrimSpace(a.Str("model_id"))
		if model == "" {
			model = "eleven_multilingual_sts_v2"
		}
		_ = w.WriteField("model_id", model)
		if a.Bool("remover_ruido") {
			_ = w.WriteField("remove_background_noise", "true")
		}
		_ = w.Close()
		outFmt := elevenOutputFormat(a.Str("output_format"))
		outAudio, err := e.send(ctx, env, request{
			Method:      "POST",
			URL:         e.base() + "/v1/speech-to-speech/" + url.PathEscape(vid) + "?output_format=" + url.QueryEscape(outFmt),
			Header:      map[string]string{"Accept": "audio/mpeg"},
			Body:        buf.Bytes(),
			ContentType: w.FormDataContentType(),
		})
		if err != nil {
			return "", wrapElevenPermErr(env, tool, err)
		}
		if len(outAudio) == 0 || json.Valid(outAudio) {
			return "", errors.New("a resposta não contém áudio")
		}
		path, err := saveElevenAudio(env, a.Str("arquivo"), "voz-convertida", outFmt, outAudio)
		if err != nil {
			return "", err
		}
		return fmt.Sprintf("Voz convertida salva em %s (%d KB, voz %s, modelo %s).", path, len(outAudio)>>10, whoName(vid, vname), model), nil

	case "elevenlabs_isolar_voz":
		if env.Files == nil {
			return "", errors.New("pasta de saída indisponível")
		}
		fname, mt, data, err := readLocalMediaFile(a.Str("arquivo_entrada"), false)
		if err != nil {
			return "", err
		}
		var buf bytes.Buffer
		w := multipart.NewWriter(&buf)
		if err := writeMultipartFile(w, "audio", fname, mt, data); err != nil {
			return "", err
		}
		_ = w.Close()
		outAudio, err := e.send(ctx, env, request{
			Method:      "POST",
			URL:         e.base() + "/v1/audio-isolation",
			Header:      map[string]string{"Accept": "audio/mpeg"},
			Body:        buf.Bytes(),
			ContentType: w.FormDataContentType(),
		})
		if err != nil {
			return "", wrapElevenPermErr(env, tool, err)
		}
		if len(outAudio) == 0 || json.Valid(outAudio) {
			return "", errors.New("a resposta não contém áudio")
		}
		return saveElevenAudio(env, a.Str("arquivo"), "voz-isolada", "mp3_44100_128", outAudio)

	case "elevenlabs_transcrever":
		if ByLogin(env.Cred) {
			return "", ErrNoTranscribe
		}
		fname, mt, data, err := readLocalMediaFile(a.Str("arquivo"), false)
		if err != nil {
			return "", err
		}
		model := strings.TrimSpace(a.Str("model_id"))
		lang := strings.TrimSpace(a.Str("language_code"))
		diarize := a.Bool("diarize")
		tagEvents := a.Bool("tag_audio_events")
		wantTS := a.Bool("timestamps")
		if model == "" && lang == "" && !diarize && !tagEvents && !wantTS {
			return e.Transcribe(ctx, env, fname, mt, data)
		}
		if model == "" {
			model = "scribe_v1"
		}
		var buf bytes.Buffer
		w := multipart.NewWriter(&buf)
		_ = w.WriteField("model_id", model)
		if lang != "" {
			_ = w.WriteField("language_code", lang)
		}
		if diarize {
			_ = w.WriteField("diarize", "true")
		}
		if tagEvents {
			_ = w.WriteField("tag_audio_events", "true")
		} else {
			_ = w.WriteField("tag_audio_events", "false")
		}
		if err := writeMultipartFile(w, "file", fname, mt, data); err != nil {
			return "", err
		}
		_ = w.Close()
		if wantTS || diarize {
			var raw json.RawMessage
			if err := e.getJSON(ctx, env, request{Method: "POST", URL: e.base() + "/v1/speech-to-text", Body: buf.Bytes(), ContentType: w.FormDataContentType()}, &raw); err != nil {
				return "", err
			}
			return string(raw), nil
		}
		var out struct {
			Text string `json:"text"`
		}
		if err := e.getJSON(ctx, env, request{Method: "POST", URL: e.base() + "/v1/speech-to-text", Body: buf.Bytes(), ContentType: w.FormDataContentType()}, &out); err != nil {
			return "", err
		}
		return strings.TrimSpace(out.Text), nil

	case "elevenlabs_alinhar":
		fname, mt, data, err := readLocalMediaFile(a.Str("arquivo"), false)
		if err != nil {
			return "", err
		}
		text, err := a.Need("texto")
		if err != nil {
			return "", err
		}
		var buf bytes.Buffer
		w := multipart.NewWriter(&buf)
		if err := writeMultipartFile(w, "file", fname, mt, data); err != nil {
			return "", err
		}
		_ = w.WriteField("text", text)
		_ = w.Close()
		var raw json.RawMessage
		if err := e.getJSON(ctx, env, request{Method: "POST", URL: e.base() + "/v1/forced-alignment", Body: buf.Bytes(), ContentType: w.FormDataContentType()}, &raw); err != nil {
			return "", wrapElevenPermErr(env, tool, err)
		}
		return string(raw), nil

	case "elevenlabs_criar_voz":
		if env.Files == nil {
			return "", errors.New("pasta de saída indisponível")
		}
		desc, err := a.Need("descricao")
		if err != nil {
			return "", err
		}
		if n := len([]rune(desc)); n < 20 || n > 1000 {
			return "", errors.New("descricao deve ter entre 20 e 1000 caracteres")
		}
		body := map[string]any{"voice_description": desc}
		if txt := strings.TrimSpace(a.Str("texto")); txt != "" {
			if n := len([]rune(txt)); n < 100 || n > 1000 {
				return "", errors.New("texto de prévia deve ter entre 100 e 1000 caracteres (ou omita para gerar automaticamente)")
			}
			body["text"] = txt
		} else {
			body["auto_generate_text"] = true
		}
		if m := strings.TrimSpace(a.Str("model_id")); m != "" {
			body["model_id"] = m
		}
		if v, ok := a["loudness"].(float64); ok && v >= -1 && v <= 1 {
			body["loudness"] = v
		}
		if v, ok := a["guidance_scale"].(float64); ok && v >= 0 && v <= 100 {
			body["guidance_scale"] = v
		}
		if seed, ok := optionalInt(a, "seed", 0, 2147483647); ok {
			body["seed"] = seed
		}
		var resp struct {
			Previews []struct {
				AudioBase64      string  `json:"audio_base_64"`
				GeneratedVoiceID string  `json:"generated_voice_id"`
				DurationSecs     float64 `json:"duration_secs"`
			} `json:"previews"`
			Text string `json:"text"`
		}
		if err := e.getJSON(ctx, env, request{Method: "POST", URL: e.base() + "/v1/text-to-voice/design?output_format=mp3_44100_128", Body: body}, &resp); err != nil {
			return "", wrapElevenPermErr(env, tool, err)
		}
		if len(resp.Previews) == 0 {
			return "", errors.New("nenhuma prévia de voz retornada")
		}
		lines := []string{fmt.Sprintf("Prévias geradas (%d):", len(resp.Previews))}
		for i, p := range resp.Previews {
			audio, err := base64.StdEncoding.DecodeString(p.AudioBase64)
			if err != nil || len(audio) == 0 {
				continue
			}
			saved, err := saveElevenAudio(env, "", fmt.Sprintf("voz-previa-%d", i+1), "mp3_44100_128", audio)
			if err != nil {
				return "", err
			}
			lines = append(lines, fmt.Sprintf("%d. generated_voice_id: %s (%.1fs) -> %s", i+1, p.GeneratedVoiceID, p.DurationSecs, saved))
		}
		lines = append(lines, "Use elevenlabs_salvar_voz com o generated_voice_id escolhido para salvar permanentemente.")
		return strings.Join(lines, "\n"), nil

	case "elevenlabs_salvar_voz":
		gvid, err := a.Need("generated_voice_id")
		if err != nil {
			return "", err
		}
		name, err := a.Need("nome")
		if err != nil {
			return "", err
		}
		desc, err := a.Need("descricao")
		if err != nil {
			return "", err
		}
		var raw json.RawMessage
		err = e.getJSON(ctx, env, request{
			Method: "POST",
			URL:    e.base() + "/v1/text-to-voice",
			Body: map[string]any{
				"voice_name":         name,
				"voice_description":  desc,
				"generated_voice_id": gvid,
			},
		}, &raw)
		if err != nil {
			return "", wrapElevenPermErr(env, tool, err)
		}
		return string(raw), nil

	case "elevenlabs_clonar_voz":
		name, err := a.Need("nome")
		if err != nil {
			return "", err
		}
		files := a.List("arquivos")
		if len(files) == 0 || len(files) > 5 {
			return "", errors.New("informe entre 1 e 5 arquivos de áudio")
		}
		var buf bytes.Buffer
		w := multipart.NewWriter(&buf)
		_ = w.WriteField("name", name)
		if d := strings.TrimSpace(a.Str("descricao")); d != "" {
			_ = w.WriteField("description", d)
		}
		if a.Bool("remover_ruido") {
			_ = w.WriteField("remove_background_noise", "true")
		}
		for _, f := range files {
			fname, mt, data, err := readLocalMediaFile(f, false)
			if err != nil {
				return "", err
			}
			if err := writeMultipartFile(w, "files", fname, mt, data); err != nil {
				return "", err
			}
		}
		_ = w.Close()
		var raw json.RawMessage
		if err := e.getJSON(ctx, env, request{Method: "POST", URL: e.base() + "/v1/voices/add", Body: buf.Bytes(), ContentType: w.FormDataContentType()}, &raw); err != nil {
			return "", wrapElevenPermErr(env, tool, err)
		}
		return string(raw), nil

	case "elevenlabs_dublar":
		target, err := a.Need("idioma_destino")
		if err != nil {
			return "", err
		}
		localFile := strings.TrimSpace(a.Str("arquivo"))
		srcURL := strings.TrimSpace(a.Str("url"))
		if localFile == "" && srcURL == "" {
			return "", errors.New("informe arquivo local ou url")
		}
		var buf bytes.Buffer
		w := multipart.NewWriter(&buf)
		_ = w.WriteField("target_lang", target)
		if s := strings.TrimSpace(a.Str("idioma_origem")); s != "" {
			_ = w.WriteField("source_lang", s)
		}
		if n := strings.TrimSpace(a.Str("nome")); n != "" {
			_ = w.WriteField("name", n)
		}
		if spk, ok := optionalInt(a, "num_falantes", 0, 20); ok {
			_ = w.WriteField("num_speakers", fmt.Sprint(spk))
		}
		if v, ok := a["watermark"].(bool); ok && v {
			_ = w.WriteField("watermark", "true")
		}
		if localFile != "" {
			fname, mt, data, err := readLocalMediaFile(localFile, true)
			if err != nil {
				return "", err
			}
			if err := writeMultipartFile(w, "file", fname, mt, data); err != nil {
				return "", err
			}
		} else {
			_ = w.WriteField("source_url", srcURL)
		}
		_ = w.Close()
		var raw json.RawMessage
		if err := e.getJSON(ctx, env, request{Method: "POST", URL: e.base() + "/v1/dubbing", Body: buf.Bytes(), ContentType: w.FormDataContentType()}, &raw); err != nil {
			return "", wrapElevenPermErr(env, tool, err)
		}
		return string(raw), nil

	case "elevenlabs_dublagem":
		id := strings.TrimSpace(a.Str("dubbing_id"))
		if !elevenItemID.MatchString(id) {
			return "", errors.New("dubbing_id inválido")
		}
		if lang := strings.TrimSpace(a.Str("baixar_idioma")); lang != "" {
			if !elevenItemID.MatchString(lang) {
				return "", errors.New("baixar_idioma inválido")
			}
			data, err := e.send(ctx, env, request{
				URL:    e.base() + "/v1/dubbing/" + url.PathEscape(id) + "/audio/" + url.PathEscape(lang),
				Header: map[string]string{"Accept": "audio/mpeg"},
			})
			if err != nil {
				return "", wrapElevenPermErr(env, tool, err)
			}
			if len(data) == 0 || json.Valid(data) {
				return "", errors.New("a dublagem ainda não retornou áudio pronto")
			}
			return saveElevenAudio(env, a.Str("arquivo"), "dublagem-"+id+"-"+lang, "mp3_44100_128", data)
		}
		path = "/v1/dubbing/" + url.PathEscape(id)

	case "elevenlabs_mcp_listar":
		return e.callHostedMCP(ctx, env, "", a)

	case "elevenlabs_mcp_chamar":
		name, err := a.Need("ferramenta")
		if err != nil {
			return "", err
		}
		return e.callHostedMCP(ctx, env, name, a)

	default:
		return "", fmt.Errorf("ferramenta desconhecida %s", tool)
	}

	var data json.RawMessage
	if err := e.getJSON(ctx, env, request{URL: e.base() + path}, &data); err != nil {
		var apiErr *APIError
		if tool == "elevenlabs_modelos" && errors.As(err, &apiErr) && apiErr.Status == 403 && strings.Contains(apiErr.Body, "models_read") {
			return `{"fonte":"https://elevenlabs.io/docs/overview/models","catalogo_da_conta":false,"aviso":"403 models_read ao listar. IDs públicos, sem confirmação de acesso da conta. A listagem é opcional. Para narração já autorizada use elevenlabs_falar diretamente com o modelo escolhido. Não troque o modelo sem autorização.","modelos_referencia":[{"model_id":"eleven_v4","portugues":true,"language_code":"pt","rota":"text-to-dialogue"},{"model_id":"eleven_v3"},{"model_id":"eleven_multilingual_v2"},{"model_id":"eleven_flash_v2_5"}]}`, nil
		}
		return "", wrapElevenPermErr(env, tool, err)
	}
	return string(data), nil
}

func (e *ElevenLabs) callHostedMCP(ctx context.Context, env *Env, toolName string, a Args) (string, error) {
	if !ByLogin(env.Cred) {
		return "", errors.New("o servidor MCP oficial da ElevenLabs exige uma conta conectada por login OAuth; contas com API Key usam as ferramentas REST diretamente")
	}
	m := e.mcpApp()
	client := m.mcpClient(env)
	if toolName == "" {
		var tools []mcp.Tool
		err := m.with(ctx, env, func(tok string) error {
			if _, err := client.Initialize(ctx, tok); err != nil {
				return err
			}
			var err error
			tools, err = client.ListTools(ctx, tok)
			return err
		})
		if err != nil {
			return "", err
		}
		q := strings.ToLower(strings.TrimSpace(a.Str("busca")))
		lines := []string{}
		for _, t := range tools {
			if q != "" && !strings.Contains(strings.ToLower(t.Name+" "+t.Description), q) {
				continue
			}
			lines = append(lines, fmt.Sprintf("## %s\n%s\nArgumentos: %s", t.Name, shortDesc(t.Description, 400), schema(t)))
		}
		sort.Strings(lines)
		if len(lines) == 0 {
			return "Nenhuma ferramenta encontrada no MCP oficial da ElevenLabs.", nil
		}
		return fmt.Sprintf("MCP oficial ElevenLabs (%d ferramenta(s)):\n\n%s", len(lines), strings.Join(lines, "\n\n")), nil
	}
	argsMap := map[string]any{}
	if v, ok := a["argumentos"].(map[string]any); ok {
		argsMap = v
	}
	rawArgs, _ := json.Marshal(argsMap)
	var res mcp.CallResult
	err := m.with(ctx, env, func(tok string) error {
		if _, err := client.Initialize(ctx, tok); err != nil {
			return err
		}
		var err error
		res, err = client.CallTool(ctx, tok, toolName, rawArgs)
		return err
	})
	if err != nil {
		return "", err
	}
	text := m.resultText(env, res)
	if res.IsError {
		return "", fmt.Errorf("MCP ElevenLabs (%s): %s", toolName, cut(text, 1500))
	}
	return text, nil
}
