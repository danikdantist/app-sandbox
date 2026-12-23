// Package notify builds the toast that the SendToast Connect method pushes to the caller's tabs.
package notify

import (
	"context"
	"errors"
	"fmt"
	"time"

	"dim/app-sandbox-backend/internal/platform/auth"
)

// EventName is the event the browser listens to for toasts.
const EventName = "notify"

// Toast is the text a user is pinged with and the time it was sent.
type Toast struct {
	Text   string
	SentAt time.Time
}

// Toaster delivers a toast to the open sockets of one user. It reports false when nobody was online.
type Toaster interface {
	SendToast(ctx context.Context, userID auth.UserID, toast Toast) (bool, error)
}

// Module sends toasts to users.
type Module struct {
	toaster Toaster
	now     func() time.Time
}

// Deps are the explicit dependencies of the notify module.
type Deps struct {
	Toaster Toaster
	// Now is the clock; nil means time.Now.
	Now func() time.Time
}

// New constructs the notify module. Toaster is required.
func New(deps Deps) (*Module, error) {
	if deps.Toaster == nil {
		return nil, errors.New("notify: Toaster is required")
	}
	now := deps.Now
	if now == nil {
		now = time.Now
	}
	return &Module{toaster: deps.Toaster, now: now}, nil
}

// SendToast pushes a toast with the current time to userID and reports whether a tab received it.
func (m *Module) SendToast(ctx context.Context, userID auth.UserID) (bool, error) {
	at := m.now()
	return m.toaster.SendToast(ctx, userID, Toast{
		Text:   fmt.Sprintf("Привет, я пришёл из WS (%s)", at.Format("15:04:05")),
		SentAt: at,
	})
}
