package api

import (
	"context"
	"errors"
	"net/http"
	"strings"

	"dim/auth"
)

// TokenVerifier checks one access token. The verifier of dim/auth satisfies it.
type TokenVerifier interface {
	Verify(ctx context.Context, token string) (auth.Principal, error)
}

// BearerAuthenticator is the Authenticator for requests that carry an SSO access token in the Authorization header.
type BearerAuthenticator struct {
	verifier TokenVerifier
}

// NewBearerAuthenticator returns an authenticator that trusts the tokens the verifier accepts.
func NewBearerAuthenticator(verifier TokenVerifier) *BearerAuthenticator {
	return &BearerAuthenticator{verifier: verifier}
}

// Authenticate verifies the bearer token of the request.
func (a *BearerAuthenticator) Authenticate(ctx context.Context, header http.Header) (auth.Principal, error) {
	token, ok := a.CallerToken(header)
	if !ok {
		return auth.Principal{}, errors.New("no bearer token")
	}
	return a.verifier.Verify(ctx, token)
}

// CallerToken returns the token as the caller sent it. It implements the port of the relay handler.
func (a *BearerAuthenticator) CallerToken(header http.Header) (string, bool) {
	raw, ok := strings.CutPrefix(header.Get("Authorization"), "Bearer ")
	token := strings.TrimSpace(raw)
	return token, ok && token != ""
}
