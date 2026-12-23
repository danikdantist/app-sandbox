package api

import (
	"context"
	"errors"
	"strings"

	"connectrpc.com/connect"

	"dim/app-sandbox-backend/internal/platform/auth"
)

type principalKey struct{}
type tokenKey struct{}

// TokenVerifier checks the bearer token of an incoming Connect request.
type TokenVerifier interface {
	Verify(ctx context.Context, raw string) (auth.Principal, error)
}

// principalFrom returns the user of the principal put there by NewAuthInterceptor. The interceptor rejects
// unauthenticated calls first, so the error only guards a handler that is mounted without it.
func principalFrom(ctx context.Context) (auth.UserID, error) {
	p, ok := ctx.Value(principalKey{}).(auth.Principal)
	if !ok {
		return "", connect.NewError(connect.CodeUnauthenticated, errors.New("no principal"))
	}
	return p.Subject, nil
}

// bearerTokenFrom returns the verified bearer token of the incoming request for forwarding to a peer service.
func bearerTokenFrom(ctx context.Context) (string, error) {
	tok, ok := ctx.Value(tokenKey{}).(string)
	if !ok || tok == "" {
		return "", connect.NewError(connect.CodeUnauthenticated, errors.New("no bearer token"))
	}
	return tok, nil
}

// NewAuthInterceptor requires a valid bearer token on every unary RPC.
func NewAuthInterceptor(verifier TokenVerifier) connect.UnaryInterceptorFunc {
	return func(next connect.UnaryFunc) connect.UnaryFunc {
		return func(ctx context.Context, req connect.AnyRequest) (connect.AnyResponse, error) {
			if req.Spec().IsClient {
				return next(ctx, req)
			}
			raw, ok := bearerToken(req.Header().Get("Authorization"))
			if !ok {
				return nil, connect.NewError(connect.CodeUnauthenticated, errors.New("missing bearer token"))
			}
			principal, err := verifier.Verify(ctx, raw)
			if err != nil {
				if errors.Is(err, auth.ErrKeysUnavailable) {
					return nil, connect.NewError(connect.CodeUnavailable, err)
				}
				return nil, connect.NewError(connect.CodeUnauthenticated, err)
			}
			ctx = context.WithValue(ctx, principalKey{}, principal)
			ctx = context.WithValue(ctx, tokenKey{}, raw)
			return next(ctx, req)
		}
	}
}

func bearerToken(header string) (string, bool) {
	const prefix = "Bearer "
	if !strings.HasPrefix(header, prefix) {
		return "", false
	}
	token := strings.TrimSpace(strings.TrimPrefix(header, prefix))
	return token, token != ""
}
