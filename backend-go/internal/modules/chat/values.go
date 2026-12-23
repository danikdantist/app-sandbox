package chat

import (
	"fmt"
	"strings"

	"github.com/google/uuid"
)

// RoomID is the canonical uuid text of a room. Only ParseRoomID makes one.
type RoomID string

// ParseRoomID accepts a uuid in any text form and returns the canonical lowercase one.
func ParseRoomID(raw string) (RoomID, error) {
	id, err := uuid.Parse(raw)
	if err != nil {
		return "", fmt.Errorf("%w: room id is not a uuid", ErrBadInput)
	}
	return RoomID(id.String()), nil
}

// MessageID is the canonical uuid text of a chat line. Only ParseMessageID makes one.
type MessageID string

// ParseMessageID accepts a uuid in any text form and returns the canonical lowercase one.
func ParseMessageID(raw string) (MessageID, error) {
	id, err := uuid.Parse(raw)
	if err != nil {
		return "", fmt.Errorf("%w: message id is not a uuid", ErrBadInput)
	}
	return MessageID(id.String()), nil
}

// Cursor says where a page of history ends: it starts right before one message. The zero Cursor starts at the
// newest message.
type Cursor struct {
	before MessageID
	set    bool
}

// FromNewest is the cursor of the first page.
var FromNewest = Cursor{}

// ParseCursor reads the before_id a client sent. A blank text is the first page; anything else must be a
// message id.
func ParseCursor(raw string) (Cursor, error) {
	if strings.TrimSpace(raw) == "" {
		return FromNewest, nil
	}
	id, err := ParseMessageID(raw)
	if err != nil {
		return Cursor{}, err
	}
	return Cursor{before: id, set: true}, nil
}

// Before returns the message the page ends before. It reports false for the first page.
func (c Cursor) Before() (MessageID, bool) { return c.before, c.set }

// Title is the trimmed name of an open room. Only ParseTitle makes one.
type Title string

// ParseTitle trims raw and rejects an empty title.
func ParseTitle(raw string) (Title, error) {
	s := strings.TrimSpace(raw)
	if s == "" {
		return "", fmt.Errorf("%w: empty title", ErrBadInput)
	}
	return Title(s), nil
}

// Body is the trimmed text of one chat line. Only ParseBody makes one.
type Body string

// ParseBody trims raw and rejects an empty line.
func ParseBody(raw string) (Body, error) {
	s := strings.TrimSpace(raw)
	if s == "" {
		return "", fmt.Errorf("%w: empty body", ErrBadInput)
	}
	return Body(s), nil
}
