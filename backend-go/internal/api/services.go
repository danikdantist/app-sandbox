package api

import (
	"context"

	"dim/app-sandbox-backend/internal/modules/chat"
	"dim/app-sandbox-backend/internal/modules/relay"
	"dim/app-sandbox-backend/internal/platform/delegation"
	"dim/auth"
)

// The handlers depend on these ports, which list only the calls each handler makes. They are declared here,
// next to the consumer, so the HTTP layer never names a concrete module. Each module satisfies its port, and the
// composition root passes the modules in.

// HelloService greets callers.
type HelloService interface {
	Greet() string
}

// RelayService asks the sibling backend for its greeting.
type RelayService interface {
	AskPeer(ctx context.Context, caller delegation.Caller) (relay.Answer, error)
}

// NotifyService sends toasts to the caller's tabs.
type NotifyService interface {
	SendToast(ctx context.Context, userID auth.UserID) (bool, error)
}

// RoomService issues demo-room tickets and publishes into the demo room and the lobby.
type RoomService interface {
	AuthorizeTopic(rawTopic, rawSession string) (ticketBytes []byte, expUnix int64, err error)
	PublishDemo(ctx context.Context) (bool, error)
	PublishLobby(ctx context.Context) (bool, error)
}

// WsCommonService exercises ws-common: echoes and the lab presence ticket.
type WsCommonService interface {
	Echo(ctx context.Context, userID auth.UserID) (bool, error)
	EchoMany(ctx context.Context, userIDs []string) (uint32, error)
	AuthorizeLab(rawSession string) (ticketBytes []byte, expUnix int64, err error)
}

// ChatService is open rooms and DMs.
type ChatService interface {
	ListRooms(ctx context.Context) ([]chat.Room, error)
	CreateRoom(ctx context.Context, userID auth.UserID, rawTitle string) (chat.Room, error)
	ListDMs(ctx context.Context, userID auth.UserID) ([]chat.Room, error)
	OpenDM(ctx context.Context, userID auth.UserID, rawOtherUserID string) (chat.Room, error)
	AuthorizeTopic(ctx context.Context, userID auth.UserID, rawTopic, rawSession string) (ticketBytes []byte, expUnix int64, err error)
	ListMessages(ctx context.Context, userID auth.UserID, rawRoomID, beforeID string, limit int) ([]chat.Message, error)
	SendMessage(ctx context.Context, userID auth.UserID, rawRoomID, rawBody string) (chat.Message, bool, error)
	GetProfile(ctx context.Context, userID auth.UserID) (chat.Profile, error)
	Profiles(ctx context.Context, rawUserIDs []string) ([]chat.Profile, error)
	SetNickname(ctx context.Context, userID auth.UserID, raw string) (chat.Profile, error)
}
