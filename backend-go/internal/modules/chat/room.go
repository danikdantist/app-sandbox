package chat

import (
	"fmt"
	"slices"
	"time"

	"dim/auth"
)

// RoomKind tells an open room from a 1:1 DM.
type RoomKind string

const (
	// KindRoom is an open room that every signed-in user may read and write.
	KindRoom RoomKind = "room"
	// KindDM is a conversation between exactly two users.
	KindDM RoomKind = "dm"
)

// Members is the set of user ids that take part in a DM, in canonical order (ascending).
type Members []auth.UserID

// Contains reports whether id is one of the members.
func (ms Members) Contains(id auth.UserID) bool {
	return slices.Contains(ms, id)
}

// Other returns the member who is not viewer. It reports false when there is none.
func (ms Members) Other(viewer auth.UserID) (auth.UserID, bool) {
	for _, m := range ms {
		if m != viewer {
			return m, true
		}
	}
	return auth.UserID{}, false
}

// Except returns the members other than id, in the same order.
func (ms Members) Except(id auth.UserID) Members {
	out := make(Members, 0, len(ms))
	for _, m := range ms {
		if m != id {
			out = append(out, m)
		}
	}
	return out
}

// Room is one open room or one DM conversation. Its fields are private: a Room is built by NewRoom, NewDM or
// RestoreRoom, and callers ask it questions instead of reading the fields.
type Room struct {
	id        RoomID
	kind      RoomKind
	title     Title
	pairKey   string
	createdBy auth.UserID
	createdAt time.Time
	members   Members
}

// NewRoom returns an open room with the given title.
func NewRoom(id RoomID, title Title, createdBy auth.UserID, createdAt time.Time) Room {
	return Room{id: id, kind: KindRoom, title: title, createdBy: createdBy, createdAt: createdAt}
}

// NewDM returns the DM between a and b. The pair key and the member order are canonical here and nowhere else.
// A DM with oneself is ErrBadInput.
func NewDM(id RoomID, a, b auth.UserID, createdAt time.Time) (Room, error) {
	if a == b {
		return Room{}, fmt.Errorf("%w: a DM needs two different users", ErrBadInput)
	}
	low, high := a, b
	if low.String() > high.String() {
		low, high = high, low
	}
	return Room{
		id:        id,
		kind:      KindDM,
		pairKey:   low.String() + "_" + high.String(),
		createdBy: a,
		createdAt: createdAt,
		members:   Members{low, high},
	}, nil
}

// RestoreRoom rebuilds a room that a store read back. Stores use it; the module never does.
func RestoreRoom(id RoomID, kind RoomKind, title Title, pairKey string, createdBy auth.UserID, createdAt time.Time) Room {
	return Room{id: id, kind: kind, title: title, pairKey: pairKey, createdBy: createdBy, createdAt: createdAt}
}

// withMembers returns a copy of the room that carries the given DM members.
func (r Room) withMembers(members Members) Room {
	r.members = slices.Clone(members)
	return r
}

// ID returns the room id.
func (r Room) ID() RoomID { return r.id }

// Title returns the title of an open room; a DM has none.
func (r Room) Title() Title { return r.title }

// CreatedBy returns the user who opened the room.
func (r Room) CreatedBy() auth.UserID { return r.createdBy }

// CreatedAt returns the creation time.
func (r Room) CreatedAt() time.Time { return r.createdAt }

// PairKey returns the canonical key of a DM, or "" for an open room.
func (r Room) PairKey() string { return r.pairKey }

// Members returns a copy of the DM members; an open room has none.
func (r Room) Members() Members { return slices.Clone(r.members) }

// IsDM reports whether the room is a 1:1 conversation.
func (r Room) IsDM() bool {
	return r.kind == KindDM
}

// Admits reports whether the room is of the given kind.
func (r Room) Admits(kind RoomKind) bool {
	return r.kind == kind
}

// OpenTo reports whether userID may read and write the room.
// Open rooms are open to every signed-in user; a DM only to its members.
func (r Room) OpenTo(userID auth.UserID) bool {
	if !r.IsDM() {
		return true
	}
	return r.members.Contains(userID)
}

// OtherMember returns the DM member who is not viewerID. It reports false when there is none.
func (r Room) OtherMember(viewerID auth.UserID) (auth.UserID, bool) {
	return r.members.Other(viewerID)
}

// RecipientsExcept returns the DM members who are not the author of a line.
func (r Room) RecipientsExcept(authorID auth.UserID) Members {
	return r.members.Except(authorID)
}
