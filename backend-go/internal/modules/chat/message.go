package chat

import (
	"time"

	"dim/app-sandbox-backend/internal/platform/auth"
)

// Message is one chat line. Its fields are private; NewMessage builds it, and stores read it back through the
// same constructor.
type Message struct {
	id        MessageID
	roomID    RoomID
	authorID  auth.UserID
	body      Body
	createdAt time.Time
}

// NewMessage returns one chat line.
func NewMessage(id MessageID, roomID RoomID, authorID auth.UserID, body Body, createdAt time.Time) Message {
	return Message{id: id, roomID: roomID, authorID: authorID, body: body, createdAt: createdAt}
}

// ID returns the message id.
func (m Message) ID() MessageID { return m.id }

// RoomID returns the room the line was written in.
func (m Message) RoomID() RoomID { return m.roomID }

// AuthorID returns the user who wrote the line.
func (m Message) AuthorID() auth.UserID { return m.authorID }

// Body returns the text of the line.
func (m Message) Body() Body { return m.body }

// CreatedAt returns the time the line was stored.
func (m Message) CreatedAt() time.Time { return m.createdAt }

// Preview returns the body cut to at most maxRunes characters. A cut body ends with an ellipsis.
func (m Message) Preview(maxRunes int) string {
	runes := []rune(string(m.body))
	if len(runes) <= maxRunes {
		return string(m.body)
	}
	return string(runes[:maxRunes]) + "…"
}
