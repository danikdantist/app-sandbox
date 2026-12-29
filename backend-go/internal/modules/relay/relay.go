// Package relay asks the sibling backend (Go <-> Rust) for a greeting and wraps its answer.
package relay

import (
	"context"
	"errors"
	"fmt"

	"dim/app-sandbox-backend/internal/platform/delegation"
)

// ErrPeerUnavailable means the sibling backend is not configured or could not be reached.
var ErrPeerUnavailable = errors.New("peer backend is unavailable")

// PeerGreeter calls the sibling backend's Hello service on behalf of the caller.
type PeerGreeter interface {
	GreetPeer(ctx context.Context, caller delegation.Caller) (string, error)
}

// Answer carries the wrapped greeting and the raw greeting returned by the peer.
type Answer struct {
	message     string
	peerMessage string
}

// Message is the combined greeting shown to the user.
func (a Answer) Message() string { return a.message }

// PeerMessage is the raw greeting returned by the peer backend.
func (a Answer) PeerMessage() string { return a.peerMessage }

// Deps are the explicit dependencies of the relay module.
type Deps struct {
	Self    string
	Peer    string
	Greeter PeerGreeter
}

// Module forwards a greeting request to the sibling backend.
type Module struct {
	self    string
	peer    string
	greeter PeerGreeter
}

// New constructs the relay module. Self, Peer and Greeter are required.
func New(deps Deps) (*Module, error) {
	switch {
	case deps.Self == "":
		return nil, errors.New("relay: Self is required")
	case deps.Peer == "":
		return nil, errors.New("relay: Peer is required")
	case deps.Greeter == nil:
		return nil, errors.New("relay: Greeter is required")
	}
	return &Module{self: deps.Self, peer: deps.Peer, greeter: deps.Greeter}, nil
}

// AskPeer asks the sibling backend to greet the caller and returns the combined greeting.
func (m *Module) AskPeer(ctx context.Context, caller delegation.Caller) (Answer, error) {
	peerMsg, err := m.greeter.GreetPeer(ctx, caller)
	if err != nil {
		return Answer{}, fmt.Errorf("%w: %w", ErrPeerUnavailable, err)
	}
	return Answer{
		message:     fmt.Sprintf("Привет, я %s, который попросил %s: %s", m.self, m.peer, peerMsg),
		peerMessage: peerMsg,
	}, nil
}
