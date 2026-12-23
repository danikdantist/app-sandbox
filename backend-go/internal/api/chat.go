package api

import (
	"context"

	"connectrpc.com/connect"

	chatv1 "dim/app-sandbox-backend/gen/sandbox/chat/v1"
	"dim/app-sandbox-backend/internal/adapters/chatwire"
	"dim/app-sandbox-backend/internal/modules/chat"
)

// ChatHandler is the thin Connect adapter over the chat module.
type ChatHandler struct {
	module ChatService
}

// NewChatHandler returns a Connect handler for sandbox.chat.v1.Chat.
func NewChatHandler(module ChatService) *ChatHandler {
	return &ChatHandler{module: module}
}

// ListRooms returns every open room.
func (h *ChatHandler) ListRooms(ctx context.Context, _ *connect.Request[chatv1.ListRoomsRequest]) (*connect.Response[chatv1.ListRoomsResponse], error) {
	userID, err := principalFrom(ctx)
	if err != nil {
		return nil, err
	}
	rooms, err := h.module.ListRooms(ctx)
	if err != nil {
		return nil, connectError(ctx, "list rooms", err, chatRules)
	}
	out := make([]*chatv1.Conversation, 0, len(rooms))
	for _, r := range rooms {
		out = append(out, chatwire.Conversation(r, userID))
	}
	return connect.NewResponse(&chatv1.ListRoomsResponse{Rooms: out}), nil
}

// CreateRoom creates an open room.
func (h *ChatHandler) CreateRoom(ctx context.Context, req *connect.Request[chatv1.CreateRoomRequest]) (*connect.Response[chatv1.CreateRoomResponse], error) {
	userID, err := principalFrom(ctx)
	if err != nil {
		return nil, err
	}
	room, err := h.module.CreateRoom(ctx, userID, req.Msg.GetTitle())
	if err != nil {
		return nil, connectError(ctx, "create room", err, chatRules)
	}
	return connect.NewResponse(&chatv1.CreateRoomResponse{Room: chatwire.Conversation(room, userID)}), nil
}

// ListDms returns the DMs of the caller.
func (h *ChatHandler) ListDms(ctx context.Context, _ *connect.Request[chatv1.ListDmsRequest]) (*connect.Response[chatv1.ListDmsResponse], error) {
	userID, err := principalFrom(ctx)
	if err != nil {
		return nil, err
	}
	dms, err := h.module.ListDMs(ctx, userID)
	if err != nil {
		return nil, connectError(ctx, "list dms", err, chatRules)
	}
	out := make([]*chatv1.Conversation, 0, len(dms))
	for _, r := range dms {
		out = append(out, chatwire.Conversation(r, userID))
	}
	return connect.NewResponse(&chatv1.ListDmsResponse{Dms: out}), nil
}

// OpenDm finds or creates the DM between the caller and another user.
func (h *ChatHandler) OpenDm(ctx context.Context, req *connect.Request[chatv1.OpenDmRequest]) (*connect.Response[chatv1.OpenDmResponse], error) {
	userID, err := principalFrom(ctx)
	if err != nil {
		return nil, err
	}
	dm, err := h.module.OpenDM(ctx, userID, req.Msg.GetOtherUserId())
	if err != nil {
		return nil, connectError(ctx, "open dm", err, chatRules)
	}
	return connect.NewResponse(&chatv1.OpenDmResponse{Dm: chatwire.Conversation(dm, userID)}), nil
}

// AuthorizeTopic issues a ticket for a conversation topic the caller may join.
func (h *ChatHandler) AuthorizeTopic(ctx context.Context, req *connect.Request[chatv1.AuthorizeTopicRequest]) (*connect.Response[chatv1.AuthorizeTopicResponse], error) {
	userID, err := principalFrom(ctx)
	if err != nil {
		return nil, err
	}
	raw, exp, err := h.module.AuthorizeTopic(ctx, userID, req.Msg.GetTopic(), req.Msg.GetSessionId())
	if err != nil {
		return nil, connectError(ctx, "authorize chat topic", err, chatRules)
	}
	return connect.NewResponse(&chatv1.AuthorizeTopicResponse{Ticket: raw, ExpUnix: exp}), nil
}

// ListMessages returns a page of history of a room the caller may read.
func (h *ChatHandler) ListMessages(ctx context.Context, req *connect.Request[chatv1.ListMessagesRequest]) (*connect.Response[chatv1.ListMessagesResponse], error) {
	userID, err := principalFrom(ctx)
	if err != nil {
		return nil, err
	}
	msgs, err := h.module.ListMessages(ctx, userID, req.Msg.GetRoomId(), req.Msg.GetBeforeId(), int(req.Msg.GetLimit()))
	if err != nil {
		return nil, connectError(ctx, "list messages", err, chatRules)
	}
	out := make([]*chatv1.ChatMessage, 0, len(msgs))
	for _, m := range msgs {
		out = append(out, chatwire.Message(m))
	}
	return connect.NewResponse(&chatv1.ListMessagesResponse{Messages: out}), nil
}

// SendMessage stores a line under the caller's nickname and publishes it.
func (h *ChatHandler) SendMessage(ctx context.Context, req *connect.Request[chatv1.SendMessageRequest]) (*connect.Response[chatv1.SendMessageResponse], error) {
	userID, err := principalFrom(ctx)
	if err != nil {
		return nil, err
	}
	msg, delivered, err := h.module.SendMessage(ctx, userID, req.Msg.GetRoomId(), req.Msg.GetBody())
	if err != nil {
		return nil, connectError(ctx, "send message", err, chatRules)
	}
	return connect.NewResponse(&chatv1.SendMessageResponse{
		Message:   chatwire.Message(msg),
		Delivered: delivered,
	}), nil
}

// GetProfile returns the caller's chat profile.
func (h *ChatHandler) GetProfile(ctx context.Context, _ *connect.Request[chatv1.GetProfileRequest]) (*connect.Response[chatv1.GetProfileResponse], error) {
	userID, err := principalFrom(ctx)
	if err != nil {
		return nil, err
	}
	profile, err := h.module.GetProfile(ctx, userID)
	if err != nil {
		return nil, connectError(ctx, "get chat profile", err, chatRules)
	}
	return connect.NewResponse(&chatv1.GetProfileResponse{Profile: chatwire.Profile(profile)}), nil
}

// GetProfiles returns the nicknames of the listed users. Users without a nickname come back with an empty one.
func (h *ChatHandler) GetProfiles(ctx context.Context, req *connect.Request[chatv1.GetProfilesRequest]) (*connect.Response[chatv1.GetProfilesResponse], error) {
	if _, err := principalFrom(ctx); err != nil {
		return nil, err
	}
	profiles, err := h.module.Profiles(ctx, req.Msg.GetUserIds())
	if err != nil {
		return nil, connectError(ctx, "get chat profiles", err, chatRules)
	}
	out := make([]*chatv1.Profile, 0, len(profiles))
	for _, p := range profiles {
		out = append(out, chatwire.Profile(p))
	}
	return connect.NewResponse(&chatv1.GetProfilesResponse{Profiles: out}), nil
}

// SetNickname sets the caller's chat nickname.
func (h *ChatHandler) SetNickname(ctx context.Context, req *connect.Request[chatv1.SetNicknameRequest]) (*connect.Response[chatv1.SetNicknameResponse], error) {
	userID, err := principalFrom(ctx)
	if err != nil {
		return nil, err
	}
	profile, err := h.module.SetNickname(ctx, userID, req.Msg.GetNickname())
	if err != nil {
		return nil, connectError(ctx, "set chat nickname", err, chatRules)
	}
	return connect.NewResponse(&chatv1.SetNicknameResponse{Profile: chatwire.Profile(profile)}), nil
}

// chatRules is the error table of the chat handlers. Storage failures are internal: the browser gets a generic
// message and the cause goes to the log.
var chatRules = ErrorRules{
	Mappings: []Mapping{
		{Err: chat.ErrBadInput, Code: connect.CodeInvalidArgument},
		{Err: chat.ErrNicknameRequired, Code: connect.CodeFailedPrecondition},
		{Err: chat.ErrNotFound, Code: connect.CodeNotFound},
		{Err: chat.ErrForbidden, Code: connect.CodePermissionDenied},
		{Err: chat.ErrForbiddenTopic, Code: connect.CodePermissionDenied},
	},
	Unknown:     connect.CodeInternal,
	UnknownText: "chat request failed",
}
