package api

import (
	"context"

	"dim/fast"
)

// FastAuthenticator lets the fast transport check the access token that arrives in the AuthRequest.
type FastAuthenticator struct {
	Verifier TokenVerifier
}

// Authenticate returns the subject of a valid access token and the moment the token expires.
func (a FastAuthenticator) Authenticate(ctx context.Context, credentials []byte) (fast.Identity, error) {
	principal, err := a.Verifier.Verify(ctx, string(credentials))
	if err != nil {
		return fast.Identity{}, err
	}
	return fast.Identity{Subject: string(principal.Subject), ExpiresAt: principal.ExpiresAt}, nil
}
