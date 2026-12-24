package connect

import (
	"context"
	"encoding/json"
	"image"
	"image/png"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

func igServer(t *testing.T) (*Instagram, *Env, *[]string) {
	log := []string{}
	mux := http.NewServeMux()
	say := func(p, body string) {
		mux.HandleFunc(p, func(w http.ResponseWriter, r *http.Request) {
			b, _ := io.ReadAll(r.Body)
			if len(b) > 600 {
				b = b[:600]
			}
			log = append(log, r.Method+" "+r.URL.Path+" "+r.Header.Get("Authorization")+" "+string(b))
			_, _ = w.Write([]byte(body))
		})
	}
	v := "/" + igVersion
	say(v+"/777", `{"access_token":"PAGE"}`)
	say(v+"/777/photos", `{"id":"55555"}`)
	say(v+"/55555", `{"images":[{"source":"https://cdn/x.jpg","width":10}]}`)
	say(v+"/11111/media", `{"id":"99999"}`)
	say(v+"/99999", `{"status_code":"FINISHED"}`)
	say(v+"/11111/media_publish", `{"id":"88888"}`)
	say(v+"/88888", `{"permalink":"https://instagram.com/p/x"}`)
	say(v+"/777/messages", `{}`)
	say("/ig-api-upload"+v+"/99999", `{"success":true}`)
	say(v+"/11111/tags", `{"data":[],"paging":{"next":"https://x/?access_token=SECRET&a=1"},"access_token":"SECRET"}`)
	srv := httptest.NewServer(mux)
	t.Cleanup(srv.Close)
	env := &Env{Cred: &Cred{Token: "EAAuser", Extra: map[string]string{"ig_id": "11111", "page_id": "777"}}}
	return &Instagram{FacebookURL: srv.URL, Sleep: func(time.Duration) {}}, env, &log
}

func TestInstagramLocalCarousel(t *testing.T) {
	g, env, log := igServer(t)
	dir := t.TempDir()
	pic, clip := filepath.Join(dir, "a.png"), filepath.Join(dir, "b.mp4")
	f, _ := os.Create(pic)
	_ = png.Encode(f, image.NewRGBA(image.Rect(0, 0, 4, 4)))
	f.Close()
	_ = os.WriteFile(clip, []byte("video"), 0o600)
	out, err := g.Call(context.Background(), env, "instagram_publicar", Args{"imagens": []any{pic, clip}, "legenda": "oi", "colaboradores": []any{"@ana"}})
	if err != nil || !strings.Contains(out, "88888") {
		t.Fatal(out, err)
	}
	all := strings.Join(*log, "\n")
	for _, want := range []string{"/777/photos Bearer PAGE", `"image_url":"https://cdn/x.jpg"`, `"upload_type":"resumable"`, "OAuth EAAuser video",
		`"children":"99999,99999"`, `"collaborators":["ana"]`, "DELETE /" + igVersion + "/55555"} {
		if !strings.Contains(all, want) {
			t.Errorf("falta %q em\n%s", want, all)
		}
	}
}

func TestInstagramDMUsesPageToken(t *testing.T) {
	g, env, log := igServer(t)
	if _, err := g.Call(context.Background(), env, "instagram_dm", Args{"para_id": "123456", "texto": "oi"}); err != nil {
		t.Fatal(err)
	}
	if all := strings.Join(*log, "\n"); !strings.Contains(all, "/777/messages Bearer PAGE") || env.Cred.Token != "EAAuser" {
		t.Error(all)
	}
}

func TestInstagramAPIHidesTokens(t *testing.T) {
	g, env, _ := igServer(t)
	out, err := g.Call(context.Background(), env, "instagram_api_ler", Args{"caminho": "/{conta}/tags"})
	if err != nil || strings.Contains(out, "SECRET") {
		t.Fatal(out, err)
	}
	for _, p := range []string{"/777?fields=access_token", "https://evil.com/x", "//evil.com/x/../y", "/oauth/access_token"} {
		if out, err := g.Call(context.Background(), env, "instagram_api_ler", Args{"caminho": p}); err == nil {
			t.Errorf("%s passou: %s", p, out)
		}
	}
}

func TestInstagramSchemas(t *testing.T) {
	seen := map[string]bool{}
	for _, tool := range (&Instagram{}).Tools() {
		if seen[tool.Name] || !json.Valid([]byte(tool.Params)) {
			t.Errorf("%s repetida ou com schema inválido", tool.Name)
		}
		seen[tool.Name] = true
		_ = tool.SummaryFor(Args{})
	}
}

func TestInstagramSaysWhyTokenDied(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		w.WriteHeader(http.StatusUnauthorized)
		_, _ = w.Write([]byte(`{"error":{"message":"Session has expired","code":190,"error_subcode":463}}`))
	}))
	defer srv.Close()
	env := &Env{Cred: &Cred{Token: "EAA", Extra: map[string]string{"ig_id": "11111"}}}
	_, err := (&Instagram{FacebookURL: srv.URL}).Call(context.Background(), env, "instagram_perfil", Args{})
	if !IsAuth(err) || !strings.Contains(err.Error(), "venceu") || !strings.Contains(err.Error(), "Session has expired") {
		t.Fatal(err)
	}
}
