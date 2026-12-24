package connect

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
	"time"
)

func TestTinderProfileMatchesDoubleDateAndMessages(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Header.Get("Origin") != "https://tinder.com" || r.Header.Get("X-Auth-Token") != "tok-ok" {
			w.WriteHeader(403)
			return
		}
		switch {
		case r.URL.Path == "/v2/profile":
			fmt.Fprint(w, `{"data":{"user":{"_id":"me1234567890123456789012","name":"Ana","bio":"Dev e música","birth_date":"1998-05-10T00:00:00.000Z","gender":0,"age_filter_min":20,"age_filter_max":30,"distance_filter":30,"gender_filter":1,"discoverable":true,"city":{"name":"Paraíso"},"photos":[{"url":"https://img/1.jpg"},{"url":"https://img/2.jpg"},{"url":"https://img/3.jpg"}]},"likes":{"likes_remaining":42},"super_likes":{"remaining":2},"boost":{"remaining":1}}}`)
		case r.URL.Path == "/v2/matches" && r.URL.Query().Get("message") == "1":
			if r.URL.Query().Get("include_conversations") != "true" {
				t.Errorf("expected include_conversations=true, got %q", r.URL.RawQuery)
			}
			fmt.Fprint(w, `{"data":{"matches":[{"_id":"dd-group-match-01","type":"group_match","created_date":"2026-12-20T18:30:00.000Z","last_activity_date":"2026-12-22T15:00:00.000Z","duo":{"partners":["u11111111111111111111111"]},"other_group_participants":[{"_id":"u11111111111111111111111","name":"Ana","birth_date":"2000-01-01T00:00:00.000Z","bio":"Café"},{"_id":"u22222222222222222222222","name":"Bia","birth_date":"1999-02-02T00:00:00.000Z","bio":"Praia"}],"messages":[{"from":"u22222222222222222222222","message":"Oi gente!","sent_date":"2026-12-22T15:00:00.000Z"}]}]}}`)
		case r.URL.Path == "/v2/matches" && r.URL.Query().Get("message") == "0":
			fmt.Fprint(w, `{"data":{"matches":[{"_id":"abcdef1234567890abcdef12","created_date":"2026-12-21T20:00:00.000Z","last_activity_date":"2026-12-21T20:00:00.000Z","is_super_like":true,"person":{"_id":"u33333333333333333333333","name":"Clara","birth_date":"2001-03-03T00:00:00.000Z","bio":"Livros"}}]}}`)
		case r.URL.Path == "/v2/matches/dd-group-match-01":
			fmt.Fprint(w, `{"data":{"_id":"dd-group-match-01","type":"group_match","created_date":"2026-12-20T18:30:00.000Z","last_activity_date":"2026-12-22T15:00:00.000Z","duo":{"partners":["u11111111111111111111111"]},"other_group_participants":[{"_id":"u11111111111111111111111","name":"Ana","bio":"Café"},{"_id":"u22222222222222222222222","name":"Bia","bio":"Praia"}]}}`)
		case r.URL.Path == "/v1/conversations/messages" && r.Method == "GET":
			if r.URL.Query().Get("conversation_id") != "dd-group-match-01" {
				t.Errorf("wrong conversation_id: %s", r.URL.RawQuery)
			}
			fmt.Fprint(w, `{"messages":[{"message_id":"m3","user_id":"u22222222222222222222222","text":"","type":"gif","fixed_height":{"url":"https://giphy/1.gif"},"created_date":"2026-12-22T15:00:00.000Z"},{"message_id":"m1","user_id":"u11111111111111111111111","text":"Bora sair?","created_date":"2026-12-22T14:00:00.000Z"},{"message_id":"m2","user_id":"me1234567890123456789012","text":"Bora!","created_date":"2026-12-22T14:05:00.000Z"}]}`)
		case r.URL.Path == "/v1/conversations/messages" && r.Method == "POST":
			fmt.Fprint(w, `{"message_id":"m4"}`)
		case r.URL.Path == "/v2/fast-match/count":
			fmt.Fprint(w, `{"data":{"count":12,"is_range":false}}`)
		case r.URL.Path == "/v2/fast-match/teasers":
			fmt.Fprint(w, `{"data":{"results":[{"user":{"photos":[{"url":"https://img/teaser.jpg"}]}}]}}`)
		case r.Method == "DELETE" && r.URL.Path == "/user/matches/dd-group-match-01":
			fmt.Fprint(w, `{}`)
		default:
			w.WriteHeader(404)
		}
	}))
	defer srv.Close()

	d := &Tinder{BaseURL: srv.URL}
	env := &Env{Cred: &Cred{Token: "tok-ok"}, Now: func() time.Time { return time.Date(2026, 12, 22, 18, 0, 0, 0, time.UTC) }}

	prof, err := d.Call(context.Background(), env, "tinder_perfil", nil)
	if err != nil || !strings.Contains(prof, "Foto 3:") || !strings.Contains(prof, "Curtidas restantes: 42") || !strings.Contains(prof, "20–30 anos") {
		t.Fatalf("perfil: %q %v", prof, err)
	}

	allMatches, err := d.Call(context.Background(), env, "tinder_matches", Args{"filtro": "todos"})
	if err != nil || !strings.Contains(allMatches, "Ana & Bia") || !strings.Contains(allMatches, "Clara") || !strings.Contains(allMatches, "Match em:") || !strings.Contains(allMatches, "Dupla/Grupo") {
		t.Fatalf("matches todos: %q %v", allMatches, err)
	}

	duoOnly, err := d.Call(context.Background(), env, "tinder_matches", Args{"filtro": "dupla"})
	if err != nil || !strings.Contains(duoOnly, "Ana & Bia") || strings.Contains(duoOnly, "Clara") {
		t.Fatalf("matches dupla: %q %v", duoOnly, err)
	}

	msgs, err := d.Call(context.Background(), env, "tinder_mensagens", Args{"match_id": "dd-group-match-01"})
	if err != nil || !strings.Contains(msgs, "Ana (sua dupla): Bora sair?") || !strings.Contains(msgs, "Você: Bora!") || !strings.Contains(msgs, "O usuário é Ana (id me1234567890123456789012)") || !strings.Contains(msgs, "Bia: [gif] https://giphy/1.gif") {
		t.Fatalf("mensagens: %q %v", msgs, err)
	}
	if strings.Index(msgs, "Ana (sua dupla): Bora sair?") > strings.Index(msgs, "Você: Bora!") || strings.Index(msgs, "Você: Bora!") > strings.Index(msgs, "Bia: [gif]") {
		t.Fatalf("wrong chronological order: %s", msgs)
	}
	if sent, err := d.Call(context.Background(), env, "tinder_enviar", Args{"match_id": "dd-group-match-01", "texto": "Fechou!"}); err != nil || !strings.Contains(sent, "dupla") {
		t.Fatalf("enviar dupla: %q %v", sent, err)
	}

	likes, err := d.Call(context.Background(), env, "tinder_curtidas_recebidas", nil)
	if err != nil || !strings.Contains(likes, "12 pessoa(s)") {
		t.Fatalf("curtidas: %q %v", likes, err)
	}

	if _, err := d.Call(context.Background(), env, "tinder_desfazer_match", Args{"match_id": "dd-group-match-01"}); err != nil {
		t.Fatalf("unmatch: %v", err)
	}
}

func TestTinderAutoRefreshFromSolas(t *testing.T) {
	apiSrv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Header.Get("X-Auth-Token") != "fresh-tok" {
			w.WriteHeader(401)
			return
		}
		if r.Header.Get("persistent-device-id") != "dev-xyz" {
			t.Errorf("missing device_id header")
		}
		fmt.Fprint(w, `{"data":{"user":{"_id":"me1","name":"Ana"}}}`)
	}))
	defer apiSrv.Close()

	wfSrv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if !strings.HasSuffix(r.URL.Path, "/__cdp/tinder/Runtime.evaluate") {
			w.WriteHeader(404)
			return
		}
		val, _ := json.Marshal(solasTinderSession{Token: "fresh-tok", DeviceID: "dev-xyz", UA: "SolasEdge/136"})
		out, _ := json.Marshal(map[string]any{"result": map[string]any{"value": string(val)}})
		w.Write(out)
	}))
	defer wfSrv.Close()

	u, _ := url.Parse(wfSrv.URL)
	port, _ := strconv.Atoi(u.Port())
	cfgPath := filepath.Join(t.TempDir(), "webfetch.json")
	_ = os.WriteFile(cfgPath, []byte(fmt.Sprintf(`{"port":%d,"secret":"sec123"}`, port)), 0600)

	d := &Tinder{BaseURL: apiSrv.URL, WebFetchFile: cfgPath}
	env := &Env{Cred: &Cred{Token: "expired-tok"}}
	name, err := d.Check(context.Background(), env)
	if err != nil || name != "Ana" || !env.Changed || env.Cred.Token != "fresh-tok" || env.Cred.Extra["device_id"] != "dev-xyz" {
		t.Fatalf("got name=%q err=%v changed=%v cred=%+v", name, err, env.Changed, env.Cred)
	}
}
