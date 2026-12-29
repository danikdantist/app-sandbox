package api

import (
	"context"
	"errors"
	"net/http"

	"connectrpc.com/connect"

	relayv1 "dim/app-sandbox-backend/gen/sandbox/relay/v1"
	"dim/app-sandbox-backend/internal/modules/relay"
)

var relayRules = ErrorRules{
	Mappings: []Mapping{
		{Err: relay.ErrPeerUnavailable, Code: connect.CodeUnavailable},
	},
	Unknown:     connect.CodeUnavailable,
	UnknownText: "peer backend is unavailable",
}

// CallerTokenSource finds the original access token in the headers of an authenticated request. Only the relay needs
// it, to call the sibling backend on behalf of the user.
type CallerTokenSource interface {
	CallerToken(header http.Header) (string, bool)
}

// RelayHandler is the thin Connect adapter over the relay module.
type RelayHandler struct {
	module RelayService
	tokens CallerTokenSource
}

// NewRelayHandler returns a Connect handler for sandbox.relay.v1.Relay.
func NewRelayHandler(module RelayService, tokens CallerTokenSource) *RelayHandler {
	return &RelayHandler{module: module, tokens: tokens}
}

// AskPeer asks the sibling backend for its greeting via internal gRPC.
func (h *RelayHandler) AskPeer(ctx context.Context, req *connect.Request[relayv1.AskPeerRequest]) (*connect.Response[relayv1.AskPeerResponse], error) {
	token, ok := h.tokens.CallerToken(req.Header())
	if !ok {
		return nil, connect.NewError(connect.CodeUnauthenticated, errors.New("no token to forward"))
	}
	answer, err := h.module.AskPeer(ctx, token)
	if err != nil {
		return nil, connectError(ctx, "relay.AskPeer", err, relayRules)
	}
	return connect.NewResponse(&relayv1.AskPeerResponse{
		Message:     answer.Message(),
		PeerMessage: answer.PeerMessage(),
	}), nil
}
