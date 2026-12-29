package api

import (
	"context"
	"errors"
	"net/http"

	"connectrpc.com/connect"

	relayv1 "dim/app-sandbox-backend/gen/sandbox/relay/v1"
	"dim/app-sandbox-backend/internal/modules/relay"
	"dim/app-sandbox-backend/internal/platform/delegation"
)

var relayRules = ErrorRules{
	Mappings: []Mapping{
		{Err: relay.ErrPeerUnavailable, Code: connect.CodeUnavailable},
	},
	Unknown:     connect.CodeUnavailable,
	UnknownText: "peer backend is unavailable",
}

// CallerSource names the caller of an authenticated request in a form that the peer adapter can act on behalf of.
// Only the relay needs it.
type CallerSource interface {
	Caller(header http.Header) (delegation.Caller, bool)
}

// RelayHandler is the thin Connect adapter over the relay module.
type RelayHandler struct {
	module  RelayService
	callers CallerSource
}

// NewRelayHandler returns a Connect handler for sandbox.relay.v1.Relay.
func NewRelayHandler(module RelayService, callers CallerSource) *RelayHandler {
	return &RelayHandler{module: module, callers: callers}
}

// AskPeer asks the sibling backend for its greeting via internal gRPC.
func (h *RelayHandler) AskPeer(ctx context.Context, req *connect.Request[relayv1.AskPeerRequest]) (*connect.Response[relayv1.AskPeerResponse], error) {
	caller, ok := h.callers.Caller(req.Header())
	if !ok {
		return nil, connect.NewError(connect.CodeUnauthenticated, errors.New("no caller to act for"))
	}
	answer, err := h.module.AskPeer(ctx, caller)
	if err != nil {
		return nil, connectError(ctx, "relay.AskPeer", err, relayRules)
	}
	return connect.NewResponse(&relayv1.AskPeerResponse{
		Message:     answer.Message(),
		PeerMessage: answer.PeerMessage(),
	}), nil
}
