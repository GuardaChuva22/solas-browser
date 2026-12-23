package connect

import (
	"context"
	"fmt"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"
)

func TestElevenLoginRefresh(t *testing.T) {
	for _, tc := range []struct {
		code          string
		auth, changed bool
	}{
		{"invalid_grant", true, false}, {"temporarily_unavailable", false, false}, {"", false, true},
	} {
		t.Run("refresh_"+tc.code, func(t *testing.T) {
			srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				if r.URL.Path == "/token" {
					if tc.code != "" {
						w.WriteHeader(400)
						fmt.Fprintf(w, `{"error":%q}`, tc.code)
						return
					}
					fmt.Fprint(w, `{"access_token":"new","refresh_token":"rotated","expires_in":3600}`)
					return
				}
				w.WriteHeader(403)
			}))
			defer srv.Close()
			env := &Env{Cred: &Cred{Token: "old", Refresh: "fixture", Expiry: time.Now().Add(-time.Hour), Extra: map[string]string{"login": "oauth", "token_endpoint": srv.URL + "/token", "client_id": "test"}}}
			_, err := (&ElevenLabs{BaseURL: srv.URL, HTTP: srv.Client()}).Check(context.Background(), env)
			if err == nil || IsAuth(err) != tc.auth || env.Changed != tc.changed {
				t.Fatalf("auth=%t changed=%t err=%v", IsAuth(err), env.Changed, err)
			}
			if tc.changed && env.Cred.Refresh != "rotated" {
				t.Fatal("lost refresh")
			}
		})
	}
}
func TestElevenQuotaIsNotLogout(t *testing.T) {
	var _ Pooled = (*ElevenLabs)(nil)
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(401)
		fmt.Fprint(w, `{"detail":{"status":"quota_exceeded"}}`)
	}))
	defer srv.Close()
	_, err := (&ElevenLabs{BaseURL: srv.URL, HTTP: srv.Client()}).Call(context.Background(), &Env{Cred: &Cred{Token: "fixture"}}, "elevenlabs_modelos", nil)
	if !IsCredit(err) || IsAuth(err) {
		t.Fatal(err)
	}
}
