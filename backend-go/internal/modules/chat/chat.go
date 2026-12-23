// Package chat owns open rooms and 1:1 DMs: Postgres history, tickets, Publish to ws-common.
package chat

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"time"

	"github.com/google/uuid"

	"dim/app-sandbox-backend/internal/platform/auth"
	"dim/app-sandbox-backend/internal/platform/session"
)

var (
	// ErrForbiddenTopic means the caller may not get a ticket for this topic.
	ErrForbiddenTopic = errors.New("topic is not allowed")
	// ErrNotFound means the room or message does not exist.
	ErrNotFound = errors.New("not found")
	// ErrForbidden means the caller may not use this room (e.g. foreign DM).
	ErrForbidden = errors.New("forbidden")
	// ErrBadInput means the request fields are invalid.
	ErrBadInput = errors.New("bad input")
	// ErrNicknameRequired means the author has no nickname yet, so nothing is written.
	ErrNicknameRequired = errors.New("nickname required")
)

// Module is the chat domain.
type Module struct {
	store     Store
	issuer    TicketIssuer
	publisher LinePublisher
	notifier  DMNotifier
	now       func() time.Time
	newID     func() string
}

// Deps are the explicit dependencies of the chat module.
type Deps struct {
	Store     Store
	Issuer    TicketIssuer
	Publisher LinePublisher
	// Notifier pushes DM notices to the recipient. Optional.
	Notifier DMNotifier
	Now      func() time.Time
	NewID    func() string
}

// New constructs the module. Store, Issuer and Publisher are required.
func New(deps Deps) (*Module, error) {
	switch {
	case deps.Store == nil:
		return nil, errors.New("chat: Store is required")
	case deps.Issuer == nil:
		return nil, errors.New("chat: Issuer is required")
	case deps.Publisher == nil:
		return nil, errors.New("chat: Publisher is required")
	}
	now := deps.Now
	if now == nil {
		now = time.Now
	}
	newID := deps.NewID
	if newID == nil {
		newID = func() string { return uuid.NewString() }
	}
	return &Module{
		store:     deps.Store,
		issuer:    deps.Issuer,
		publisher: deps.Publisher,
		notifier:  deps.Notifier,
		now:       now,
		newID:     newID,
	}, nil
}

// ListRooms returns every open room.
func (m *Module) ListRooms(ctx context.Context) ([]Room, error) {
	return m.store.ListRooms(ctx)
}

// CreateRoom creates an open room with the given title.
func (m *Module) CreateRoom(ctx context.Context, userID auth.UserID, rawTitle string) (Room, error) {
	title, err := ParseTitle(rawTitle)
	if err != nil {
		return Room{}, err
	}
	id, err := ParseRoomID(m.newID())
	if err != nil {
		return Room{}, err
	}
	room := NewRoom(id, title, userID, m.now().UTC())
	if err := m.store.CreateRoom(ctx, room); err != nil {
		return Room{}, err
	}
	return room, nil
}

// ListDMs returns DMs that include userID.
func (m *Module) ListDMs(ctx context.Context, userID auth.UserID) ([]Room, error) {
	return m.store.ListDMs(ctx, userID)
}

// OpenDM finds or creates the DM between userID and the user named by rawOtherUserID.
func (m *Module) OpenDM(ctx context.Context, userID auth.UserID, rawOtherUserID string) (Room, error) {
	other, err := auth.ParseUserID(rawOtherUserID)
	if err != nil {
		return Room{}, fmt.Errorf("%w: other user", ErrBadInput)
	}
	id, err := ParseRoomID(m.newID())
	if err != nil {
		return Room{}, err
	}
	candidate, err := NewDM(id, userID, other, m.now().UTC())
	if err != nil {
		return Room{}, err
	}
	existing, err := m.store.FindDMByPair(ctx, candidate.PairKey())
	if err == nil {
		return existing, nil
	}
	if !errors.Is(err, ErrNotFound) {
		return Room{}, err
	}
	if err := m.store.CreateDM(ctx, candidate); err != nil {
		// Race: another tab created the same pair.
		again, findErr := m.store.FindDMByPair(ctx, candidate.PairKey())
		if findErr == nil {
			return again, nil
		}
		return Room{}, err
	}
	return candidate, nil
}

// AuthorizeTopic issues a ticket when the caller may join the topic. The raw topic and session id are checked
// here, once: an empty session never reaches the ticket signer.
func (m *Module) AuthorizeTopic(ctx context.Context, userID auth.UserID, rawTopic, rawSession string) (ticketBytes []byte, expUnix int64, err error) {
	topic, err := ParseTopic(rawTopic)
	if err != nil {
		return nil, 0, err
	}
	sid, err := session.ParseID(rawSession)
	if err != nil {
		return nil, 0, fmt.Errorf("%w: %w", ErrBadInput, err)
	}
	room, err := m.conversation(ctx, topic)
	if errors.Is(err, ErrNotFound) {
		return nil, 0, ErrForbiddenTopic
	}
	if err != nil {
		return nil, 0, err
	}
	if !room.Admits(topic.kind) || !room.OpenTo(userID) {
		return nil, 0, ErrForbiddenTopic
	}
	return m.issuer.Issue(sid.String(), topic.String())
}

// conversation loads the room a topic names.
func (m *Module) conversation(ctx context.Context, topic Topic) (Room, error) {
	if topic.kind == KindDM {
		return m.store.FindDMByPair(ctx, topic.pairKey)
	}
	return m.store.GetRoom(ctx, topic.roomID)
}

// ListMessages returns up to limit messages (oldest first), ending before the message rawBeforeID names.
// A blank rawBeforeID is the newest page.
func (m *Module) ListMessages(ctx context.Context, userID auth.UserID, rawRoomID, rawBeforeID string, limit int) ([]Message, error) {
	roomID, err := ParseRoomID(rawRoomID)
	if err != nil {
		return nil, err
	}
	before, err := ParseCursor(rawBeforeID)
	if err != nil {
		return nil, err
	}
	if _, err := m.requireAccess(ctx, userID, roomID); err != nil {
		return nil, err
	}
	if limit <= 0 || limit > 100 {
		limit = 50
	}
	return m.store.ListMessages(ctx, roomID, before, limit)
}

// maxProfileLookup bounds one Profiles call, so a single request cannot ask for the whole user table.
const maxProfileLookup = 100

// GetProfile returns the chat profile of userID. A user without a nickname gets an empty one.
func (m *Module) GetProfile(ctx context.Context, userID auth.UserID) (Profile, error) {
	nicknames, err := m.store.Nicknames(ctx, []auth.UserID{userID})
	if err != nil {
		return Profile{}, err
	}
	return NewProfile(userID, nicknames[userID]), nil
}

// Profiles returns one profile per distinct user id, in the order asked. Blank ids are skipped and a user
// without a nickname gets an empty one. More than maxProfileLookup distinct ids is rejected.
func (m *Module) Profiles(ctx context.Context, rawUserIDs []string) ([]Profile, error) {
	ids := distinctUserIDs(rawUserIDs)
	if len(ids) > maxProfileLookup {
		return nil, fmt.Errorf("%w: at most %d user ids", ErrBadInput, maxProfileLookup)
	}
	nicknames, err := m.store.Nicknames(ctx, ids)
	if err != nil {
		return nil, err
	}
	out := make([]Profile, 0, len(ids))
	for _, id := range ids {
		out = append(out, NewProfile(id, nicknames[id]))
	}
	return out, nil
}

// distinctUserIDs parses the ids, drops blank ones and repeats, and keeps the first-seen order.
func distinctUserIDs(raw []string) []auth.UserID {
	seen := make(map[auth.UserID]bool, len(raw))
	out := make([]auth.UserID, 0, len(raw))
	for _, s := range raw {
		id, err := auth.ParseUserID(s)
		if err != nil || seen[id] {
			continue
		}
		seen[id] = true
		out = append(out, id)
	}
	return out
}

// SetNickname validates raw and stores it as the nickname of userID.
func (m *Module) SetNickname(ctx context.Context, userID auth.UserID, raw string) (Profile, error) {
	nickname, err := ParseNickname(raw)
	if err != nil {
		return Profile{}, err
	}
	if err := m.store.SetNickname(ctx, userID, nickname); err != nil {
		return Profile{}, err
	}
	return NewProfile(userID, nickname), nil
}

// SendMessage stores a line under the author's nickname and publishes it on the private topic.
func (m *Module) SendMessage(ctx context.Context, userID auth.UserID, rawRoomID, rawBody string) (Message, bool, error) {
	roomID, err := ParseRoomID(rawRoomID)
	if err != nil {
		return Message{}, false, err
	}
	body, err := ParseBody(rawBody)
	if err != nil {
		return Message{}, false, err
	}
	room, err := m.requireAccess(ctx, userID, roomID)
	if err != nil {
		return Message{}, false, err
	}
	profile, err := m.GetProfile(ctx, userID)
	if err != nil {
		return Message{}, false, err
	}
	if !profile.HasNickname() {
		return Message{}, false, ErrNicknameRequired
	}
	msgID, err := ParseMessageID(m.newID())
	if err != nil {
		return Message{}, false, err
	}
	msg := NewMessage(msgID, room.ID(), userID, body, m.now().UTC())
	if err := m.store.InsertMessage(ctx, msg); err != nil {
		return Message{}, false, err
	}
	// The line is already stored, so a publish failure must not look like a failed send:
	// the client would retry and write a duplicate. It is reported as stored but not delivered.
	delivered, err := m.publisher.PublishLine(ctx, room, msg)
	if err != nil {
		slog.WarnContext(ctx, "chat publish failed after store", "room", room.ID(), "message", msg.ID(), "err", err)
		return msg, false, nil
	}
	if room.IsDM() && m.notifier != nil {
		m.noticeOtherMembers(ctx, room, msg, profile.Nickname())
	}
	return msg, delivered, nil
}

// noticeOtherMembers sends the DM toast to every member except the author. The toast carries the author's
// nickname at send time: it is a one-off notice, not a stored copy of the name.
func (m *Module) noticeOtherMembers(ctx context.Context, room Room, msg Message, authorName Nickname) {
	notice := DMNotice{
		RoomID:      room.ID(),
		FromUserID:  msg.AuthorID(),
		DisplayName: authorName,
		Preview:     msg.Preview(120),
		SentAt:      msg.CreatedAt(),
	}
	for _, member := range room.RecipientsExcept(msg.AuthorID()) {
		if _, err := m.notifier.NotifyDM(ctx, member, notice); err != nil {
			// The line is stored and published; a failed toast must not fail the send.
			slog.WarnContext(ctx, "chat dm notice failed", "room", room.ID(), "message", msg.ID(), "err", err)
		}
	}
}

// requireAccess loads the room and checks that userID may use it.
func (m *Module) requireAccess(ctx context.Context, userID auth.UserID, roomID RoomID) (Room, error) {
	room, err := m.store.GetRoom(ctx, roomID)
	if err != nil {
		return Room{}, err
	}
	if !room.OpenTo(userID) {
		return Room{}, ErrForbidden
	}
	return room, nil
}
