package api

import (
	"context"
	"errors"
	"log/slog"

	"connectrpc.com/connect"
)

// Mapping says which Connect code a domain error gets. The first mapping whose error matches wins.
type Mapping struct {
	Err  error
	Code connect.Code
}

// ErrorRules is the table of one module's handlers: the mappings for the errors the module names, and the answer
// for an error that no mapping names.
type ErrorRules struct {
	Mappings []Mapping
	// Unknown is the code of an error nobody expected: Internal for the module's own store, Unavailable for an
	// external service.
	Unknown connect.Code
	// UnknownText is the only message an unknown error shows the browser. The cause goes to the log.
	UnknownText string
}

// connectError maps a module error to the Connect error the browser sees. A named error keeps its message, which
// the module wrote for the client. Anything else is logged under op and answered with rules.Unknown and
// rules.UnknownText, so internal details never reach the browser.
func connectError(ctx context.Context, op string, err error, rules ErrorRules) error {
	for _, m := range rules.Mappings {
		if errors.Is(err, m.Err) {
			return connect.NewError(m.Code, err)
		}
	}
	slog.ErrorContext(ctx, op, "err", err)
	return connect.NewError(rules.Unknown, errors.New(rules.UnknownText))
}
