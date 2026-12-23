// Package wscommon exercises ws-common from the sandbox: Echo, Broadcast, and a presence lab ticket.
package wscommon

import (
	"context"
	"errors"
	"fmt"
	"time"

	"dim/app-sandbox-backend/internal/platform/auth"
	"dim/app-sandbox-backend/internal/platform/session"
	"dim/app-sandbox-backend/internal/topics"
)

// ErrBadInput means the request fields are invalid.
var ErrBadInput = errors.New("bad input")

// LabTopic is the presence channel for who is on the /ws-common page.
const LabTopic = "presence:" + topics.Namespace + ":wscommon:lab"

// EventName is the user-topic event browsers listen for.
const EventName = "echo"

// Echo is one echo the lab page shows: its text, the backend that sent it and the time.
type Echo struct {
	Text   string
	Via    string
	SentAt time.Time
}

// Pusher delivers echoes to one user or to many. Both report how many sockets received the echo.
type Pusher interface {
	SendEcho(ctx context.Context, userID auth.UserID, echo Echo) (bool, error)
	BroadcastEcho(ctx context.Context, userIDs []auth.UserID, echo Echo) (uint32, error)
}

// TicketIssuer signs the topic tickets that ws-common verifies.
type TicketIssuer interface {
	Issue(sessionID, topic string) (ticket []byte, expUnix int64, err error)
}

// Module pushes echo events and issues the lab presence ticket.
type Module struct {
	pusher Pusher
	issuer TicketIssuer
	via    string
	now    func() time.Time
}

// Deps are the explicit dependencies of the wscommon module.
type Deps struct {
	Pusher Pusher
	Issuer TicketIssuer
	// Via is the backend label in EchoEvent, e.g. "Go".
	Via string
	Now func() time.Time
}

// New constructs the module. Pusher and Issuer are required.
func New(deps Deps) (*Module, error) {
	switch {
	case deps.Pusher == nil:
		return nil, errors.New("wscommon: Pusher is required")
	case deps.Issuer == nil:
		return nil, errors.New("wscommon: Issuer is required")
	}
	now := deps.Now
	if now == nil {
		now = time.Now
	}
	via := deps.Via
	if via == "" {
		via = "Go"
	}
	return &Module{pusher: deps.Pusher, issuer: deps.Issuer, via: via, now: now}, nil
}

// Echo pushes an echo to userID and reports whether a socket received it.
func (m *Module) Echo(ctx context.Context, userID auth.UserID) (bool, error) {
	return m.pusher.SendEcho(ctx, userID, m.echo(fmt.Sprintf("Эхо через %s (%s)", m.via, m.now().Format("15:04:05"))))
}

// EchoMany broadcasts an echo to the listed users. Every raw id is checked here, once: one blank id refuses the
// whole request, and nothing is sent.
func (m *Module) EchoMany(ctx context.Context, rawUserIDs []string) (uint32, error) {
	if len(rawUserIDs) == 0 {
		return 0, nil
	}
	userIDs := make([]auth.UserID, 0, len(rawUserIDs))
	for _, raw := range rawUserIDs {
		id, err := auth.ParseUserID(raw)
		if err != nil {
			return 0, fmt.Errorf("%w: %w", ErrBadInput, err)
		}
		userIDs = append(userIDs, id)
	}
	return m.pusher.BroadcastEcho(ctx, userIDs, m.echo(fmt.Sprintf("Эхо всем на странице через %s (%s)", m.via, m.now().Format("15:04:05"))))
}

// AuthorizeLab returns a ticket for the presence lab topic. The raw session id is checked here, once.
func (m *Module) AuthorizeLab(rawSession string) (ticketBytes []byte, expUnix int64, err error) {
	sid, err := session.ParseID(rawSession)
	if err != nil {
		return nil, 0, fmt.Errorf("%w: %w", ErrBadInput, err)
	}
	return m.issuer.Issue(sid.String(), LabTopic)
}

func (m *Module) echo(text string) Echo {
	return Echo{Text: text, Via: m.via, SentAt: m.now()}
}
