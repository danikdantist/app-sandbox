// Package room issues tickets for the demo topic and publishes short messages into it.
package room

import (
	"context"
	"errors"
	"fmt"
	"time"

	"dim/app-sandbox-backend/internal/platform/session"
	"dim/app-sandbox-backend/internal/topics"
)

// DemoTopic is the private demo room.
const DemoTopic = "private:" + topics.Namespace + ":demo:room"

// PresenceTopic is the presence demo room (same place, presence class).
const PresenceTopic = "presence:" + topics.Namespace + ":demo:room"

// PublicLobby is the public demo lobby (no ticket).
const PublicLobby = "public:" + topics.Namespace + ":demo:lobby"

// EventName is the event browsers listen for on the demo topic.
const EventName = "room"

// ErrForbiddenTopic means the caller asked for a topic this module does not own.
var ErrForbiddenTopic = errors.New("topic is not allowed")

// ErrBadInput means the request fields are invalid.
var ErrBadInput = errors.New("bad input")

// Topic is a demo topic this module owns. Only ParseTopic makes one.
type Topic string

// ParseTopic accepts the two demo topics. Any other topic is ErrForbiddenTopic.
func ParseTopic(raw string) (Topic, error) {
	if raw != DemoTopic && raw != PresenceTopic {
		return "", ErrForbiddenTopic
	}
	return Topic(raw), nil
}

// Notice is the short message the demo room publishes into a topic.
type Notice struct {
	Text   string
	SentAt time.Time
}

// Publisher delivers a notice to the open sockets of one topic. It reports whether any socket received it.
type Publisher interface {
	PublishNotice(ctx context.Context, topic string, notice Notice) (bool, error)
}

// TicketIssuer signs the topic tickets that ws-common verifies.
type TicketIssuer interface {
	Issue(sessionID, topic string) (ticket []byte, expUnix int64, err error)
}

// Module authorises the demo room and publishes into it.
type Module struct {
	issuer    TicketIssuer
	publisher Publisher
	now       func() time.Time
}

// Deps are the explicit dependencies of the room module.
type Deps struct {
	Issuer    TicketIssuer
	Publisher Publisher
	Now       func() time.Time
}

// New constructs the room module. Issuer and Publisher are required.
func New(deps Deps) (*Module, error) {
	switch {
	case deps.Issuer == nil:
		return nil, errors.New("room: Issuer is required")
	case deps.Publisher == nil:
		return nil, errors.New("room: Publisher is required")
	}
	now := deps.Now
	if now == nil {
		now = time.Now
	}
	return &Module{issuer: deps.Issuer, publisher: deps.Publisher, now: now}, nil
}

// AuthorizeTopic returns a ticket for the session when the topic is a demo private/presence room. The raw topic
// and session id are checked here, once.
func (m *Module) AuthorizeTopic(rawTopic, rawSession string) (ticketBytes []byte, expUnix int64, err error) {
	topic, err := ParseTopic(rawTopic)
	if err != nil {
		return nil, 0, err
	}
	sid, err := session.ParseID(rawSession)
	if err != nil {
		return nil, 0, fmt.Errorf("%w: %w", ErrBadInput, err)
	}
	return m.issuer.Issue(sid.String(), string(topic))
}

// PublishDemo pushes a toast-shaped message into the private demo room.
func (m *Module) PublishDemo(ctx context.Context) (bool, error) {
	return m.publish(ctx, DemoTopic)
}

// PublishLobby pushes a toast-shaped message into the public lobby.
func (m *Module) PublishLobby(ctx context.Context) (bool, error) {
	return m.publish(ctx, PublicLobby)
}

func (m *Module) publish(ctx context.Context, topic string) (bool, error) {
	at := m.now()
	return m.publisher.PublishNotice(ctx, topic, Notice{
		Text:   fmt.Sprintf("Сообщение в комнату (%s)", at.Format("15:04:05")),
		SentAt: at,
	})
}
