package api

import (
	"context"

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

// RelayHandler is the thin Connect adapter over the relay module.
type RelayHandler struct {
	module RelayService
}

// NewRelayHandler returns a Connect handler for sandbox.relay.v1.Relay.
func NewRelayHandler(module RelayService) *RelayHandler {
	return &RelayHandler{module: module}
}

// AskPeer asks the sibling backend for its greeting via internal gRPC.
func (h *RelayHandler) AskPeer(ctx context.Context, _ *connect.Request[relayv1.AskPeerRequest]) (*connect.Response[relayv1.AskPeerResponse], error) {
	token, err := bearerTokenFrom(ctx)
	if err != nil {
		return nil, err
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
