// Package blackbox tests the sandbox API through its Connect surface only.
// A fake SSO serves the JWKS, so no Hydra or Caddy is needed.
package blackbox_test

import (
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"errors"
	"net/http"
	"strings"
	"testing"
	"time"

	"connectrpc.com/connect"

	hellov1 "dim/app-sandbox-backend/gen/sandbox/hello/v1"
	"dim/app-sandbox-backend/gen/sandbox/hello/v1/hellov1connect"
	"dim/app-sandbox-backend/internal/modules/hello"
	"dim/app-sandbox-backend/internal/platform/auth"
	"dim/app-sandbox-backend/internal/server"
	"dim/app-sandbox-backend/test/support"
)

func newAPI(t *testing.T, sso *support.SSO) http.Handler {
	t.Helper()
	module, err := hello.New(hello.Deps{Backend: "Go", Now: func() time.Time { return support.FixedNow }})
	if err != nil {
		t.Fatal(err)
	}
	return server.New(server.Options{
		Verifier: support.NewVerifier(sso),
		Hello:    module,
	})
}

func helloClient(handler http.Handler) hellov1connect.HelloClient {
	return hellov1connect.NewHelloClient(support.HandlerClient(handler), support.APIBase)
}

func callGreet(t *testing.T, client hellov1connect.HelloClient, authorization string) (*hellov1.GreetResponse, error) {
	t.Helper()
	req := connect.NewRequest(&hellov1.GreetRequest{})
	if authorization != "" {
		req.Header().Set("Authorization", authorization)
	}
	resp, err := client.Greet(context.Background(), req)
	if err != nil {
		return nil, err
	}
	return resp.Msg, nil
}

func TestHelloAcceptsValidToken(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	client := helloClient(newAPI(t, sso))

	msg, err := callGreet(t, client, "Bearer "+sso.Token(t, "k1", signer, "user-1"))
	if err != nil {
		t.Fatal(err)
	}
	want := "Привет, я Go, сейчас 10:00:07"
	if msg.GetMessage() != want {
		t.Errorf("message = %q, want %q", msg.GetMessage(), want)
	}
}

func TestHelloRejectsBadTokens(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	client := helloClient(newAPI(t, sso))

	otherSigner, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	valid := support.TokenSpec{
		Kid:      "k1",
		Signer:   signer,
		Issuer:   sso.URL,
		Audience: support.Audience,
		Expires:  time.Now().Add(5 * time.Minute),
	}
	// bearerWith signs the valid spec with one field changed.
	bearerWith := func(change func(*support.TokenSpec)) string {
		spec := valid
		change(&spec)
		return "Bearer " + support.Mint(t, spec)
	}

	cases := map[string]string{
		"no header":      "",
		"not bearer":     "Basic abc",
		"empty bearer":   "Bearer ",
		"garbage token":  "Bearer not.a.jwt",
		"wrong audience": bearerWith(func(s *support.TokenSpec) { s.Audience = "api://other" }),
		"wrong issuer":   bearerWith(func(s *support.TokenSpec) { s.Issuer = "http://evil.localhost" }),
		"expired":        bearerWith(func(s *support.TokenSpec) { s.Expires = time.Now().Add(-time.Minute) }),
		"unknown kid":    bearerWith(func(s *support.TokenSpec) { s.Kid = "missing" }),
		"forged signature": bearerWith(func(s *support.TokenSpec) {
			s.Signer = otherSigner
		}),
	}
	for name, authorization := range cases {
		t.Run(name, func(t *testing.T) {
			_, err := callGreet(t, client, authorization)
			if connect.CodeOf(err) != connect.CodeUnauthenticated {
				t.Fatalf("code = %v, want unauthenticated; err %v", connect.CodeOf(err), err)
			}
		})
	}
}

func TestHelloPicksUpRotatedKey(t *testing.T) {
	sso := support.NewSSO(t)
	oldSigner := sso.Publish(t, "old")
	client := helloClient(newAPI(t, sso))

	if _, err := callGreet(t, client, "Bearer "+sso.Token(t, "old", oldSigner, "user-1")); err != nil {
		t.Fatalf("setup: %v", err)
	}

	newSigner := sso.Publish(t, "new")
	if _, err := callGreet(t, client, "Bearer "+sso.Token(t, "new", newSigner, "user-1")); err != nil {
		t.Fatalf("rotated key: %v", err)
	}
}

func TestHelloReturnsUnavailableWhenSSOUnreachable(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	token := sso.Token(t, "k1", signer, "user-1")
	sso.Close()

	keys := auth.NewKeyCache(auth.KeyCacheConfig{JWKSURL: sso.JWKSURL(), Client: http.DefaultClient})
	module, err := hello.New(hello.Deps{Backend: "Go"})
	if err != nil {
		t.Fatal(err)
	}
	client := helloClient(server.New(server.Options{
		Verifier: auth.NewVerifier(keys, sso.URL, support.Audience),
		Hello:    module,
	}))

	_, err = callGreet(t, client, "Bearer "+token)
	if connect.CodeOf(err) != connect.CodeUnavailable {
		t.Fatalf("code = %v, want unavailable; err %v", connect.CodeOf(err), err)
	}
	if !errors.Is(err, auth.ErrKeysUnavailable) && !strings.Contains(err.Error(), "unavailable") {
		t.Fatalf("unexpected error: %v", err)
	}
}
