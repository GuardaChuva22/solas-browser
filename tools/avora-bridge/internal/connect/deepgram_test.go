package connect

import (
	"context"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"testing"
)

func TestDeepgram(t *testing.T) {
	status := 0
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Header.Get("Authorization") != "Token chave1234" {
			t.Errorf("authorization = %q", r.Header.Get("Authorization"))
		}
		if status != 0 {
			w.WriteHeader(status)
			return
		}
		switch r.URL.Path {
		case "/v1/auth/grant":
			_, _ = io.WriteString(w, `{"access_token":"jwt","expires_in":30}`)
		case "/v1/projects":
			_, _ = io.WriteString(w, `{"projects":[{"project_id":"p1","name":"Projeto"}]}`)
		case "/v1/projects/p1/balances":
			_, _ = io.WriteString(w, `{"balances":[{"balance_id":"b","amount":150.5,"units":"usd"}]}`)
		case "/v1/listen":
			b, _ := io.ReadAll(r.Body)
			if string(b) != "som" || r.Header.Get("Content-Type") != "audio/wav" || r.URL.Query().Get("language") != "pt-BR" || r.URL.Query().Get("model") != "nova-3" {
				t.Errorf("listen: %q %q %q", b, r.Header.Get("Content-Type"), r.URL.RawQuery)
			}
			_, _ = io.WriteString(w, `{"results":{"channels":[{"alternatives":[{"transcript":"Oi, tudo bem?"}]}]}}`)
		default:
			t.Errorf("rota inesperada: %s", r.URL.Path)
		}
	}))
	defer srv.Close()
	d := &Deepgram{BaseURL: srv.URL}
	var _ Pooled = d
	var _ UsageReader = d
	env := &Env{Cred: &Cred{Token: "chave1234"}}
	ctx := context.Background()

	if acc, err := d.Check(ctx, env); err != nil || acc != "Projeto · …1234" {
		t.Fatalf("check = %q, %v", acc, err)
	}
	if u, err := d.Usage(ctx, env); err != nil || u.Used != 50 || u.Limit != 200 {
		t.Fatalf("usage = %+v, %v", u, err)
	}
	if text, err := d.Transcribe(ctx, env, "a.wav", "audio/wav", []byte("som")); err != nil || text != "Oi, tudo bem?" {
		t.Fatalf("transcribe = %q, %v", text, err)
	}
	status = 402
	var ce *CreditError
	if _, err := d.Transcribe(ctx, env, "a.wav", "audio/wav", []byte("som")); !errors.As(err, &ce) {
		t.Fatalf("402 deveria ser falta de crédito: %v", err)
	}
	for _, s := range []int{401, 403} {
		status = s
		if _, err := d.Check(ctx, env); !IsAuth(err) {
			t.Fatalf("%d deveria pedir outra chave: %v", s, err)
		}
	}
}
