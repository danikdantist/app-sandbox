package blackbox_test

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"testing"

	"dim/app-sandbox-backend/internal/server"
	"dim/app-sandbox-backend/test/support"
)

func probe(t *testing.T, handler http.Handler, path string) int {
	t.Helper()
	rec := httptest.NewRecorder()
	handler.ServeHTTP(rec, httptest.NewRequest(http.MethodGet, path, nil))
	return rec.Code
}

func TestHealthzAnswersWithoutDependencies(t *testing.T) {
	handler := server.New(server.Options{Authenticator: support.NewAuthenticator(t, support.NewSSO(t))})
	if code := probe(t, handler, "/healthz"); code != http.StatusOK {
		t.Fatalf("/healthz = %d, want 200", code)
	}
}

func TestReadyzFollowsItsCheck(t *testing.T) {
	sso := support.NewSSO(t)
	up := server.New(server.Options{Authenticator: support.NewAuthenticator(t, sso), Ready: func(context.Context) error { return nil }})
	if code := probe(t, up, "/readyz"); code != http.StatusOK {
		t.Fatalf("/readyz with a passing check = %d, want 200", code)
	}

	down := server.New(server.Options{Authenticator: support.NewAuthenticator(t, sso), Ready: func(context.Context) error { return errors.New("db down") }})
	if code := probe(t, down, "/readyz"); code != http.StatusServiceUnavailable {
		t.Fatalf("/readyz with a failing check = %d, want 503", code)
	}
}
