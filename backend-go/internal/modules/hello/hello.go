// Package hello builds the greeting returned by the Hello Connect service.
package hello

import (
	"errors"
	"fmt"
	"time"
)

// Module greets callers with the backend name and the current clock time.
type Module struct {
	backend string
	now     func() time.Time
}

// Deps are the explicit dependencies of the hello module.
type Deps struct {
	// Backend is the short name shown in the greeting, for example "Go".
	Backend string
	// Now is the clock; nil means time.Now.
	Now func() time.Time
}

// New constructs the hello module. Backend is required.
func New(deps Deps) (*Module, error) {
	if deps.Backend == "" {
		return nil, errors.New("hello: Backend is required")
	}
	now := deps.Now
	if now == nil {
		now = time.Now
	}
	return &Module{backend: deps.Backend, now: now}, nil
}

// Greet returns the full greeting string for the current moment.
func (m *Module) Greet() string {
	return fmt.Sprintf("Привет, я %s, сейчас %s", m.backend, m.now().Format("15:04:05"))
}
