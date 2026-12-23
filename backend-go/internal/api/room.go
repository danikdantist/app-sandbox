package api

import (
	"context"

	"connectrpc.com/connect"

	roomv1 "dim/app-sandbox-backend/gen/sandbox/room/v1"
	"dim/app-sandbox-backend/internal/modules/room"
)

// RoomHandler is the thin Connect adapter over the room module.
type RoomHandler struct {
	module RoomService
}

// NewRoomHandler returns a Connect handler for sandbox.room.v1.Room.
func NewRoomHandler(module RoomService) *RoomHandler {
	return &RoomHandler{module: module}
}

// AuthorizeTopic returns a ticket for the caller's browser session.
func (h *RoomHandler) AuthorizeTopic(ctx context.Context, req *connect.Request[roomv1.AuthorizeTopicRequest]) (*connect.Response[roomv1.AuthorizeTopicResponse], error) {
	if _, err := principalFrom(ctx); err != nil {
		return nil, err
	}
	raw, exp, err := h.module.AuthorizeTopic(req.Msg.GetTopic(), req.Msg.GetSessionId())
	if err != nil {
		return nil, connectError(ctx, "authorize room topic", err, roomRules)
	}
	return connect.NewResponse(&roomv1.AuthorizeTopicResponse{Ticket: raw, ExpUnix: exp}), nil
}

// PublishDemo pushes a message into the private demo room.
func (h *RoomHandler) PublishDemo(ctx context.Context, _ *connect.Request[roomv1.PublishDemoRequest]) (*connect.Response[roomv1.PublishDemoResponse], error) {
	if _, err := principalFrom(ctx); err != nil {
		return nil, err
	}
	delivered, err := h.module.PublishDemo(ctx)
	if err != nil {
		return nil, connectError(ctx, "publish demo room", err, roomRules)
	}
	return connect.NewResponse(&roomv1.PublishDemoResponse{Delivered: delivered}), nil
}

// PublishLobby pushes a message into the public demo lobby.
func (h *RoomHandler) PublishLobby(ctx context.Context, _ *connect.Request[roomv1.PublishDemoRequest]) (*connect.Response[roomv1.PublishDemoResponse], error) {
	if _, err := principalFrom(ctx); err != nil {
		return nil, err
	}
	delivered, err := h.module.PublishLobby(ctx)
	if err != nil {
		return nil, connectError(ctx, "publish demo lobby", err, roomRules)
	}
	return connect.NewResponse(&roomv1.PublishDemoResponse{Delivered: delivered}), nil
}

// roomRules is the error table of the room handlers. A failure of ws-common or the ticket signer is unavailable.
var roomRules = ErrorRules{
	Mappings: []Mapping{
		{Err: room.ErrBadInput, Code: connect.CodeInvalidArgument},
		{Err: room.ErrForbiddenTopic, Code: connect.CodePermissionDenied},
	},
	Unknown:     connect.CodeUnavailable,
	UnknownText: "ws-common is unavailable",
}
