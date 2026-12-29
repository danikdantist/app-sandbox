// Package contract runs one set of scenarios against every implementation of an interface, so the in-memory
// store used by the blackbox tests and the Postgres store cannot drift apart.
package contract_test

import (
	"context"
	"errors"
	"testing"
	"time"

	"github.com/google/uuid"

	"dim/app-sandbox-backend/internal/modules/chat"
	"dim/app-sandbox-backend/test/support"
	"dim/auth"
)

var (
	alice = support.User("alice")
	bob   = support.User("bob")
	carol = support.User("carol")
)

// storeFactory returns an empty store. Every scenario gets its own, so scenarios do not see each other's rows.
type storeFactory func(t *testing.T) chat.Store

// runChatStoreSuite holds the behaviour every chat.Store must show.
func runChatStoreSuite(t *testing.T, newStore storeFactory) {
	t.Run("ListRooms returns only rooms, in creation order", func(t *testing.T) {
		store := newStore(t)
		ctx := context.Background()
		mustNoErr(t, store.CreateRoom(ctx, newRoom("first", at(1))))
		mustNoErr(t, store.CreateRoom(ctx, newRoom("second", at(2))))
		mustNoErr(t, store.CreateDM(ctx, newDM(t, alice, bob, at(3))))

		rooms, err := store.ListRooms(ctx)
		mustNoErr(t, err)
		if got := titles(rooms); len(got) != 2 || got[0] != "first" || got[1] != "second" {
			t.Fatalf("rooms = %v, want [first second]", got)
		}
	})

	t.Run("an unknown room is reported as not found", func(t *testing.T) {
		store := newStore(t)
		_, err := store.GetRoom(context.Background(), chat.RoomID(uuid.NewString()))
		if !errors.Is(err, chat.ErrNotFound) {
			t.Fatalf("err = %v, want ErrNotFound", err)
		}
	})

	t.Run("a DM is found by its pair and listed for both members", func(t *testing.T) {
		store := newStore(t)
		ctx := context.Background()
		dm := newDM(t, alice, bob, at(1))
		mustNoErr(t, store.CreateDM(ctx, dm))

		found, err := store.FindDMByPair(ctx, dm.PairKey())
		mustNoErr(t, err)
		if found.ID() != dm.ID() || !equal(found.Members(), []auth.UserID{alice, bob}) {
			t.Fatalf("found = %+v", found)
		}
		if _, err := store.FindDMByPair(ctx, "nobody_nowhere"); !errors.Is(err, chat.ErrNotFound) {
			t.Fatalf("missing pair err = %v, want ErrNotFound", err)
		}

		for _, user := range []auth.UserID{alice, bob} {
			listed, err := store.ListDMs(ctx, user)
			mustNoErr(t, err)
			if len(listed) != 1 || listed[0].ID() != dm.ID() {
				t.Fatalf("ListDMs(%s) = %+v", user, listed)
			}
		}
		outsider, err := store.ListDMs(ctx, carol)
		mustNoErr(t, err)
		if len(outsider) != 0 {
			t.Fatalf("ListDMs(carol) = %+v, want none", outsider)
		}
	})

	t.Run("ListDMs carries every member of each DM the user is in", func(t *testing.T) {
		store := newStore(t)
		ctx := context.Background()
		ab := newDM(t, alice, bob, at(1))
		ac := newDM(t, alice, carol, at(2))
		bc := newDM(t, bob, carol, at(3))
		for _, dm := range []chat.Room{ab, ac, bc} {
			mustNoErr(t, store.CreateDM(ctx, dm))
		}

		listed, err := store.ListDMs(ctx, alice)
		mustNoErr(t, err)
		if len(listed) != 2 {
			t.Fatalf("ListDMs(alice) = %d rooms, want 2", len(listed))
		}
		if listed[0].ID() != ab.ID() || !equal(listed[0].Members(), []auth.UserID{alice, bob}) {
			t.Fatalf("first DM = %s %v, want alice+bob", listed[0].ID(), listed[0].Members())
		}
		if listed[1].ID() != ac.ID() || !equal(listed[1].Members(), []auth.UserID{alice, carol}) {
			t.Fatalf("second DM = %s %v, want alice+carol", listed[1].ID(), listed[1].Members())
		}
	})

	t.Run("messages come oldest first and page backwards from a cursor", func(t *testing.T) {
		store := newStore(t)
		ctx := context.Background()
		room := newRoom("lobby", at(0))
		mustNoErr(t, store.CreateRoom(ctx, room))

		empty, err := store.ListMessages(ctx, room.ID(), chat.FromNewest, 50)
		mustNoErr(t, err)
		if len(empty) != 0 {
			t.Fatalf("empty room has %d messages", len(empty))
		}

		a := newMessage(room.ID(), "a", at(1))
		b := newMessage(room.ID(), "b", at(2))
		c := newMessage(room.ID(), "c", at(3))
		for _, m := range []chat.Message{a, b, c} {
			mustNoErr(t, store.InsertMessage(ctx, m))
		}

		all, err := store.ListMessages(ctx, room.ID(), chat.FromNewest, 50)
		mustNoErr(t, err)
		if got := bodies(all); !equal(got, []string{"a", "b", "c"}) {
			t.Fatalf("all = %v, want [a b c]", got)
		}

		older, err := store.ListMessages(ctx, room.ID(), cursorBefore(t, c), 50)
		mustNoErr(t, err)
		if got := bodies(older); !equal(got, []string{"a", "b"}) {
			t.Fatalf("before c = %v, want [a b]", got)
		}

		latest, err := store.ListMessages(ctx, room.ID(), chat.FromNewest, 2)
		mustNoErr(t, err)
		if got := bodies(latest); !equal(got, []string{"b", "c"}) {
			t.Fatalf("limit 2 = %v, want the two latest, oldest first: [b c]", got)
		}
	})

	t.Run("a cursor that names no message of the room gives an empty page", func(t *testing.T) {
		store := newStore(t)
		ctx := context.Background()
		lobby := newRoom("lobby", at(0))
		other := newRoom("other", at(0))
		mustNoErr(t, store.CreateRoom(ctx, lobby))
		mustNoErr(t, store.CreateRoom(ctx, other))
		mine := newMessage(lobby.ID(), "mine", at(1))
		foreign := newMessage(other.ID(), "foreign", at(2))
		mustNoErr(t, store.InsertMessage(ctx, mine))
		mustNoErr(t, store.InsertMessage(ctx, foreign))

		unknown, err := chat.ParseCursor(uuid.NewString())
		mustNoErr(t, err)
		page, err := store.ListMessages(ctx, lobby.ID(), unknown, 50)
		mustNoErr(t, err)
		if len(page) != 0 {
			t.Fatalf("unknown cursor gave %v, want an empty page", bodies(page))
		}

		page, err = store.ListMessages(ctx, lobby.ID(), cursorBefore(t, foreign), 50)
		mustNoErr(t, err)
		if len(page) != 0 {
			t.Fatalf("cursor of another room gave %v, want an empty page", bodies(page))
		}
	})

	t.Run("nicknames are replaced, and users without one are absent", func(t *testing.T) {
		store := newStore(t)
		ctx := context.Background()
		mustNoErr(t, store.SetNickname(ctx, alice, "Alice"))
		mustNoErr(t, store.SetNickname(ctx, alice, "Ali"))

		names, err := store.Nicknames(ctx, []auth.UserID{alice, bob})
		mustNoErr(t, err)
		if names[alice] != "Ali" {
			t.Fatalf("alice = %q, want Ali after the replace", names[alice])
		}
		if _, ok := names[bob]; ok {
			t.Fatalf("bob has a nickname he never set: %q", names[bob])
		}
	})
}

// at returns a fixed instant on a fixed day. Whole seconds survive the round trip through Postgres.
func at(n int) time.Time {
	return time.Date(2026, 11, 21, 10, 0, n, 0, time.UTC)
}

func newRoom(title string, created time.Time) chat.Room {
	return chat.NewRoom(chat.RoomID(uuid.NewString()), chat.Title(title), alice, created)
}

// newDM builds a DM between a and b through the same constructor the module uses.
func newDM(t *testing.T, a, b auth.UserID, created time.Time) chat.Room {
	t.Helper()
	dm, err := chat.NewDM(chat.RoomID(uuid.NewString()), a, b, created)
	mustNoErr(t, err)
	return dm
}

func newMessage(roomID chat.RoomID, body string, created time.Time) chat.Message {
	return chat.NewMessage(chat.MessageID(uuid.NewString()), roomID, alice, chat.Body(body), created)
}

// cursorBefore is the cursor a client would send to read the page that ends before m.
func cursorBefore(t *testing.T, m chat.Message) chat.Cursor {
	t.Helper()
	cursor, err := chat.ParseCursor(string(m.ID()))
	mustNoErr(t, err)
	return cursor
}

func titles(rooms []chat.Room) []string {
	out := make([]string, 0, len(rooms))
	for _, r := range rooms {
		out = append(out, string(r.Title()))
	}
	return out
}

func bodies(messages []chat.Message) []string {
	out := make([]string, 0, len(messages))
	for _, m := range messages {
		out = append(out, string(m.Body()))
	}
	return out
}

func equal[T comparable](got, want []T) bool {
	if len(got) != len(want) {
		return false
	}
	for i := range got {
		if got[i] != want[i] {
			return false
		}
	}
	return true
}

func mustNoErr(t *testing.T, err error) {
	t.Helper()
	if err != nil {
		t.Fatal(err)
	}
}
