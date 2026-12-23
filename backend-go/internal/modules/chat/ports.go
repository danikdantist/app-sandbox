package chat

import (
	"context"
	"time"

	"dim/app-sandbox-backend/internal/platform/auth"
)

// LinePublisher delivers a stored line to every socket subscribed to the room's private topic. It reports
// whether any socket received it. The adapter decides how the line is encoded on the wire.
type LinePublisher interface {
	PublishLine(ctx context.Context, room Room, msg Message) (bool, error)
}

// DMNotice is the fact a DM member needs to hear about a new line: who wrote it, under which nickname, and a
// short preview. It is a one-off notice, not a stored copy of the name.
type DMNotice struct {
	RoomID      RoomID
	FromUserID  auth.UserID
	DisplayName Nickname
	Preview     string
	SentAt      time.Time
}

// DMNotifier tells one user about a new DM line. It reports whether a tab received it.
type DMNotifier interface {
	NotifyDM(ctx context.Context, userID auth.UserID, notice DMNotice) (bool, error)
}

// TicketIssuer signs the topic tickets that ws-common verifies.
type TicketIssuer interface {
	Issue(sessionID, topic string) (ticket []byte, expUnix int64, err error)
}
