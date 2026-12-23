package session_test

import (
	"errors"
	"testing"

	"dim/app-sandbox-backend/internal/platform/session"
)

func TestParseIDRejectsBlankAndKeepsTheRest(t *testing.T) {
	for _, raw := range []string{"", "   "} {
		if _, err := session.ParseID(raw); !errors.Is(err, session.ErrRequired) {
			t.Fatalf("ParseID(%q) = %v, want ErrRequired", raw, err)
		}
	}
	id, err := session.ParseID(" s-1 ")
	if err != nil {
		t.Fatal(err)
	}
	if id.String() != " s-1 " {
		t.Fatalf("id = %q, want the id exactly as sent", id)
	}
}
