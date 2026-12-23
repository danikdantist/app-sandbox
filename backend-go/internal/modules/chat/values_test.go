package chat

import (
	"errors"
	"testing"

	"github.com/google/uuid"
)

func TestParseRoomIDCanonicalisesAndRejectsNonUUIDs(t *testing.T) {
	raw := uuid.NewString()
	id, err := ParseRoomID("{" + upper(raw) + "}")
	if err != nil {
		t.Fatal(err)
	}
	if id != RoomID(raw) {
		t.Fatalf("id = %q, want canonical %q", id, raw)
	}
	if _, err := ParseRoomID("not-a-uuid"); !errors.Is(err, ErrBadInput) {
		t.Fatalf("err = %v, want ErrBadInput", err)
	}
}

func TestParseTitleAndBodyTrimAndRejectBlank(t *testing.T) {
	if title, err := ParseTitle("  Lobby  "); err != nil || title != "Lobby" {
		t.Fatalf("title = %q, %v", title, err)
	}
	if _, err := ParseTitle(" \t "); !errors.Is(err, ErrBadInput) {
		t.Fatalf("blank title err = %v", err)
	}
	if body, err := ParseBody(" hi "); err != nil || body != "hi" {
		t.Fatalf("body = %q, %v", body, err)
	}
	if _, err := ParseBody(""); !errors.Is(err, ErrBadInput) {
		t.Fatalf("blank body err = %v", err)
	}
}

func TestParseTopicNamesOnlyConversations(t *testing.T) {
	id := uuid.NewString()
	topic, err := ParseTopic("private:sandbox:chat:" + id)
	if err != nil || topic.kind != KindRoom || topic.roomID != RoomID(id) {
		t.Fatalf("room topic = %+v, %v", topic, err)
	}
	dm, err := ParseTopic("presence:sandbox:dm:alice_bob")
	if err != nil || dm.kind != KindDM || dm.pairKey != "alice_bob" {
		t.Fatalf("dm topic = %+v, %v", dm, err)
	}
	if dm.String() != "presence:sandbox:dm:alice_bob" {
		t.Fatalf("String = %q, want the raw topic", dm.String())
	}
	for _, raw := range []string{"", "users:55:events", "private:sandbox:chat:not-a-uuid", "private:sandbox:dm:a:b", "private:sandbox:dm:"} {
		if _, err := ParseTopic(raw); !errors.Is(err, ErrForbiddenTopic) {
			t.Fatalf("ParseTopic(%q) = %v, want ErrForbiddenTopic", raw, err)
		}
	}
}

func upper(s string) string {
	out := []byte(s)
	for i, c := range out {
		if c >= 'a' && c <= 'f' {
			out[i] = c - 'a' + 'A'
		}
	}
	return string(out)
}

func TestParseCursor(t *testing.T) {
	for _, blank := range []string{"", "   "} {
		cursor, err := ParseCursor(blank)
		if err != nil {
			t.Fatalf("ParseCursor(%q) = %v", blank, err)
		}
		if _, ok := cursor.Before(); ok {
			t.Fatalf("ParseCursor(%q) names a message, want the first page", blank)
		}
	}

	id := uuid.NewString()
	cursor, err := ParseCursor(upper(id))
	if err != nil {
		t.Fatal(err)
	}
	if got, ok := cursor.Before(); !ok || got != MessageID(id) {
		t.Fatalf("Before() = %q, %v, want the canonical %q", got, ok, id)
	}

	if _, err := ParseCursor("not-a-uuid"); !errors.Is(err, ErrBadInput) {
		t.Fatalf("ParseCursor(garbage) = %v, want ErrBadInput", err)
	}
}
