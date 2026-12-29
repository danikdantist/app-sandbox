package api

import (
	"context"
	"errors"
	"net/http"
	"strings"

	"dim/app-sandbox-backend/internal/platform/delegation"
	"dim/auth"
)

// TokenVerifier checks one access token. The verifier of dim/auth satisfies it.
type TokenVerifier interface {
	Verify(ctx context.Context, token string) (auth.Principal, error)
}

// BearerAuthenticator is the Authenticator for requests that carry an SSO access token in the Authorization header.
type BearerAuthenticator struct {
	verifier TokenVerifier
	peers    *delegation.Link
}

// NewBearerAuthenticator returns an authenticator that trusts the tokens the verifier accepts. It seals the tokens it
// passes on with peers.
func NewBearerAuthenticator(verifier TokenVerifier, peers *delegation.Link) *BearerAuthenticator {
	return &BearerAuthenticator{verifier: verifier, peers: peers}
}

// Authenticate verifies the bearer token of the request.
func (a *BearerAuthenticator) Authenticate(ctx context.Context, header http.Header) (auth.UserID, error) {
	token, ok := bearerToken(header)
	if !ok {
		return auth.UserID{}, errors.New("no bearer token")
	}
	principal, err := a.verifier.Verify(ctx, token)
	if err != nil {
		return auth.UserID{}, err
	}
	return principal.User(), nil
}

// Caller returns the sealed token of the request. It implements the port of the relay handler.
func (a *BearerAuthenticator) Caller(header http.Header) (delegation.Caller, bool) {
	token, ok := bearerToken(header)
	if !ok {
		return delegation.Caller{}, false
	}
	return a.peers.Seal(token), true
}

func bearerToken(header http.Header) (string, bool) {
	raw, ok := strings.CutPrefix(header.Get("Authorization"), "Bearer ")
	token := strings.TrimSpace(raw)
	return token, ok && token != ""
}
