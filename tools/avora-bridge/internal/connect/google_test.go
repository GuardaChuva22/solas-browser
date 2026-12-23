package connect

import (
	"context"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

type seen struct{ method, uri, body string }

func fakeGoogle(t *testing.T, answers map[string]string) (*Google, *Env, *[]seen) {
	t.Helper()
	log := &[]seen{}
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		b, _ := io.ReadAll(r.Body)
		*log = append(*log, seen{r.Method, r.URL.RequestURI(), string(b)})
		for k, v := range answers {
			m, p, _ := strings.Cut(k, " ")
			if r.Method == m && strings.HasPrefix(r.URL.EscapedPath(), p) {
				io.WriteString(w, v)
				return
			}
		}
		io.WriteString(w, "{}")
	}))
	t.Cleanup(srv.Close)
	now := time.Date(2026, 12, 22, 12, 0, 0, 0, time.UTC)
	return &Google{API: srv.URL}, &Env{Cred: &Cred{Token: "t", Expiry: now.Add(time.Hour)}, Loc: time.FixedZone("BRT", -3*3600), Now: func() time.Time { return now }}, log
}

func TestGoogleAppsPartitionTools(t *testing.T) {
	g := &Google{}
	names, total := map[string]bool{}, 0
	for _, tool := range g.Tools() {
		if names[tool.Name] {
			t.Errorf("ferramenta repetida: %s", tool.Name)
		}
		names[tool.Name] = true
		if !json.Valid([]byte(tool.Params)) {
			t.Errorf("schema inválido: %s", tool.Name)
		}
	}
	for _, c := range GoogleApps(g) {
		n := len(c.Tools())
		if n < 2 || c.Info().Via != "google" || Backed[c.Info().Kind] != "google" {
			t.Errorf("app incompleto: %+v", c.Info())
		}
		t.Logf("%s: %d", c.Info().Kind, n)
		total += n
	}
	if total != len(names) {
		t.Errorf("ferramentas sem app: %d de %d", total, len(names))
	}
}

func TestGoogleEveryToolIsRouted(t *testing.T) {
	for _, tool := range (&Google{}).Tools() {
		g, env, _ := fakeGoogle(t, nil)
		if _, err := g.Call(context.Background(), env, tool.Name, Args{}); err != nil && strings.Contains(err.Error(), "desconhecida") {
			t.Errorf("%s: %v", tool.Name, err)
		}
	}
}

func TestGoogleAPIStaysInsideTheApp(t *testing.T) {
	app := func(k string) gapp {
		for _, p := range googleApps {
			if p.Kind == k {
				return p
			}
		}
		t.Fatal(k)
		return gapp{}
	}
	for _, bad := range []string{"https://evil.com/gmail/v1/x", "https://gmail.googleapis.com.evil.com/gmail/v1/x", "http://gmail.googleapis.com/gmail/v1/x",
		"https://u@gmail.googleapis.com/gmail/v1/x", "/gmail/v1/../../x", "/gmail/v1/%2e%2e/%2e%2e/x", "/drive/v3/files", "//evil.com/gmail/v1/x"} {
		if u, err := app("gmail").apiURL(bad, nil); err == nil && !strings.HasPrefix(u, "https://gmail.googleapis.com/") {
			t.Errorf("aceitou %s → %s", bad, u)
		} else if err == nil && !strings.HasPrefix(u, "https://gmail.googleapis.com/gmail/v1/") {
			t.Errorf("saiu do app: %s", u)
		}
	}
	if _, err := app("agenda").apiURL("/drive/v3/files", nil); err == nil {
		t.Error("agenda alcançou o Drive")
	}
	u, err := app("searchconsole").apiURL("/webmasters/v3/sites/https%3A%2F%2Fx.com%2F/sitemaps", map[string]any{"a": []any{"1", "2"}, "n": float64(3)})
	if err != nil || u != "https://searchconsole.googleapis.com/webmasters/v3/sites/https%3A%2F%2Fx.com%2F/sitemaps?a=1&a=2&n=3" {
		t.Errorf("%s %v", u, err)
	}
	g, env, _ := fakeGoogle(t, nil)
	if _, err := GoogleApps(g)[0].Call(context.Background(), env, "drive_buscar", Args{}); err == nil {
		t.Error("gmail executou ferramenta do drive")
	}
}

func TestGmailSendsAttachments(t *testing.T) {
	f := filepath.Join(t.TempDir(), "orçamento.pdf")
	os.WriteFile(f, []byte("pdf"), 0o644)
	g, env, log := fakeGoogle(t, map[string]string{"POST /upload": `{"id":"1"}`})
	if _, err := g.Call(context.Background(), env, "gmail_enviar", Args{"para": "a@b.c", "assunto": "Olá", "corpo": "oi", "anexos": []any{f}}); err != nil {
		t.Fatal(err)
	}
	b := (*log)[0].body
	for _, want := range []string{"message/rfc822", "To: a@b.c", "multipart/mixed; boundary=", "attachment; filename=", "cGRm"} {
		if !strings.Contains(b, want) {
			t.Errorf("faltou %q em:\n%s", want, b)
		}
	}
}

func TestCalendarEditKeepsDuration(t *testing.T) {
	g, env, log := fakeGoogle(t, map[string]string{"GET /calendar": `{"start":{"dateTime":"2026-12-23T10:00:00-03:00"},"end":{"dateTime":"2026-12-23T12:30:00-03:00"},"attendees":[{"email":"a@x.com"},{"email":"b@x.com"}]}`})
	if _, err := g.Call(context.Background(), env, "agenda_editar", Args{"id": "e1", "inicio": "2026-12-24 15:00", "remover_convidados": []any{"a@x.com"}}); err != nil {
		t.Fatal(err)
	}
	last := (*log)[len(*log)-1]
	if last.method != "PATCH" || !strings.Contains(last.body, "2026-12-24T17:30:00-03:00") || strings.Contains(last.body, "a@x.com") || !strings.Contains(last.body, "b@x.com") {
		t.Errorf("%+v", last)
	}
}

func TestOrganizeMailBySearch(t *testing.T) {
	g, env, log := fakeGoogle(t, map[string]string{"GET /gmail/v1/users/me/messages": `{"messages":[{"id":"m1"},{"id":"m2"}]}`, "GET /gmail/v1/users/me/labels": `{"labels":[]}`, "POST /gmail/v1/users/me/labels": `{"id":"L9"}`})
	out, err := g.Call(context.Background(), env, "gmail_organizar", Args{"busca": "from:x", "acao": "arquivar", "adicionar": []any{"Clientes"}})
	last := (*log)[len(*log)-1]
	if err != nil || !strings.Contains(out, "2 e-mail") || last.body != `{"addLabelIds":["L9"],"ids":["m1","m2"],"removeLabelIds":["INBOX"]}` {
		t.Errorf("%s %v %+v", out, err, last)
	}
}

func TestSaveLocalStaysInFolder(t *testing.T) {
	d := t.TempDir()
	p1, err := saveLocal(d, `..\..\a.txt`, []byte("1"))
	p2, err2 := saveLocal(d, `..\..\a.txt`, []byte("2"))
	if err != nil || err2 != nil || filepath.Dir(p1) != d || p1 == p2 {
		t.Error(p1, p2, err, err2)
	}
}

func TestMissingScopeAsksToReconnect(t *testing.T) {
	err := explainGoogle("forms_ler", &APIError{Status: 403, Body: `{"status":"PERMISSION_DENIED","reason":"ACCESS_TOKEN_SCOPE_INSUFFICIENT"}`})
	if !strings.Contains(err.Error(), "reconecta") {
		t.Error(err)
	}
}
