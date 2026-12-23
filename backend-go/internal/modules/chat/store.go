package chat

import (
	"context"

	"dim/app-sandbox-backend/internal/platform/auth"
)

// Store persists rooms, messages and nicknames. The module does not know about SQL.
type Store interface {
	ListRooms(ctx context.Context) ([]Room, error)
	CreateRoom(ctx context.Context, room Room) error
	ListDMs(ctx context.Context, userID auth.UserID) ([]Room, error)
	// FindDMByPair returns the DM with the pair key, or ErrNotFound.
	FindDMByPair(ctx context.Context, pairKey string) (Room, error)
	// CreateDM stores the DM together with its members.
	CreateDM(ctx context.Context, room Room) error
	// GetRoom returns the room with its members when it is a DM, or ErrNotFound.
	GetRoom(ctx context.Context, id RoomID) (Room, error)
	InsertMessage(ctx context.Context, msg Message) error
	// ListMessages returns up to limit messages of the room, oldest first, ending at the cursor. A cursor that names
	// no message of this room gives an empty page.
	ListMessages(ctx context.Context, roomID RoomID, before Cursor, limit int) ([]Message, error)
	// Nicknames returns the chat nickname of each listed user that has one. Users without a nickname are absent.
	Nicknames(ctx context.Context, userIDs []auth.UserID) (map[auth.UserID]Nickname, error)
	// SetNickname stores the chat nickname of userID, replacing a previous one.
	SetNickname(ctx context.Context, userID auth.UserID, nickname Nickname) error
}
