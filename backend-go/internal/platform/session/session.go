// Package session names the browser session that a ws-common ticket is bound to.
package session

import (
	"errors"
	"strings"
)

// ErrRequired means the request carried no session id.
var ErrRequired = errors.New("session id is required")

// ID is the browser session id the client sent. Only ParseID makes one, so a ticket is never bound to "".
type ID string

// ParseID keeps the id as the client sent it. It rejects an id that is empty or only spaces.
func ParseID(raw string) (ID, error) {
	if strings.TrimSpace(raw) == "" {
		return "", ErrRequired
	}
	return ID(raw), nil
}

// String returns the id in the form the ticket signer takes.
func (id ID) String() string {
	return string(id)
}
