package api

import (
	"context"
	"errors"
	"log/slog"
	"net/http"

	"connectrpc.com/connect"

	"dim/auth"
)

// Authenticator answers who sent a request. How the request proves it is known only to the implementation, which
// the composition root chooses.
type Authenticator interface {
	Authenticate(ctx context.Context, header http.Header) (auth.Principal, error)
}

type principalKey struct{}

// principalFrom returns the user of the principal put there by NewAuthInterceptor. The interceptor rejects
// unauthenticated calls first, so the error only guards a handler that is mounted without it.
func principalFrom(ctx context.Context) (auth.UserID, error) {
	p, ok := ctx.Value(principalKey{}).(auth.Principal)
	if !ok {
		return auth.UserID{}, connect.NewError(connect.CodeUnauthenticated, errors.New("no principal"))
	}
	return p.User(), nil
}

// NewAuthInterceptor lets a unary RPC through only when the authenticator names its caller.
func NewAuthInterceptor(authenticator Authenticator) connect.UnaryInterceptorFunc {
	return func(next connect.UnaryFunc) connect.UnaryFunc {
		return func(ctx context.Context, req connect.AnyRequest) (connect.AnyResponse, error) {
			if req.Spec().IsClient {
				return next(ctx, req)
			}
			principal, err := authenticator.Authenticate(ctx, req.Header())
			if err != nil {
				return nil, refusal(ctx, err)
			}
			return next(context.WithValue(ctx, principalKey{}, principal), req)
		}
	}
}

// refusal is what a caller that was not authenticated sees. The cause goes to the log only.
func refusal(ctx context.Context, err error) error {
	if auth.IsTemporary(err) {
		slog.WarnContext(ctx, "cannot authenticate", "err", err)
		return connect.NewError(connect.CodeUnavailable, errors.New("authentication service is unavailable"))
	}
	slog.DebugContext(ctx, "request refused", "err", err)
	return connect.NewError(connect.CodeUnauthenticated, errors.New("authentication failed"))
}
