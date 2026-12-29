package chat

import (
	"errors"
	"strings"
	"testing"
	"time"

	"github.com/google/uuid"

	"dim/auth"
)

var (
	alice   = user("alice")
	bob     = user("bob")
	carol   = user("carol")
	mallory = user("mallory")
)

func user(raw string) auth.UserID {
	id, err := auth.ParseUserID(raw)
	if err != nil {
		panic(err)
	}
	return id
}

func TestNewDMCanonicalisesPairAndMembers(t *testing.T) {
	dm, err := NewDM(RoomID(uuid.NewString()), bob, alice, time.Unix(0, 0))
	if err != nil {
		t.Fatal(err)
	}
	if dm.PairKey() != "alice_bob" {
		t.Fatalf("pair = %q, want alice_bob", dm.PairKey())
	}
	if got := dm.Members(); len(got) != 2 || got[0] != alice || got[1] != bob {
		t.Fatalf("members = %v, want [alice bob]", got)
	}
	if dm.CreatedBy() != bob {
		t.Fatalf("created by = %q, want the opener", dm.CreatedBy())
	}
	if _, err := NewDM(RoomID(uuid.NewString()), alice, alice, time.Unix(0, 0)); !errors.Is(err, ErrBadInput) {
		t.Fatalf("DM with oneself err = %v, want ErrBadInput", err)
	}
}

func TestRoomAnswersQuestionsAboutMembership(t *testing.T) {
	dm, err := NewDM(RoomID(uuid.NewString()), alice, bob, time.Unix(0, 0))
	if err != nil {
		t.Fatal(err)
	}
	if !dm.OpenTo(alice) || dm.OpenTo(carol) {
		t.Fatal("a DM is open to its members only")
	}
	if other, ok := dm.OtherMember(alice); !ok || other != bob {
		t.Fatalf("the other member for alice = %q, %v, want bob", other, ok)
	}
	if other, ok := dm.OtherMember(bob); !ok || other != alice {
		t.Fatalf("the other member for bob = %q, %v, want alice", other, ok)
	}
	if got := dm.RecipientsExcept(alice); len(got) != 1 || got[0] != bob {
		t.Fatalf("recipients = %v, want [bob]", got)
	}
	if !dm.Admits(KindDM) || dm.Admits(KindRoom) {
		t.Fatal("Admits must follow the kind")
	}

	room := NewRoom(RoomID(uuid.NewString()), "Lobby", alice, time.Unix(0, 0))
	if !room.OpenTo(carol) || room.Members() != nil {
		t.Fatal("an open room is open to every user and has no members")
	}
	if _, ok := room.OtherMember(carol); ok {
		t.Fatal("an open room has no other member")
	}
}

func TestMembersAreCopiedOutOfTheRoom(t *testing.T) {
	dm, err := NewDM(RoomID(uuid.NewString()), alice, bob, time.Unix(0, 0))
	if err != nil {
		t.Fatal(err)
	}
	dm.Members()[0] = mallory
	if !dm.OpenTo(alice) || dm.OpenTo(mallory) {
		t.Fatal("changing the copy must not change the room")
	}
}

func TestPreviewCutsByCharacters(t *testing.T) {
	short := NewMessage(MessageID(uuid.NewString()), RoomID(uuid.NewString()), alice, "привет", time.Unix(0, 0))
	if short.Preview(120) != "привет" {
		t.Fatalf("preview = %q", short.Preview(120))
	}
	long := NewMessage(MessageID(uuid.NewString()), RoomID(uuid.NewString()), alice, Body(strings.Repeat("я", 130)), time.Unix(0, 0))
	got := long.Preview(120)
	if !strings.HasSuffix(got, "…") || len([]rune(got)) != 121 {
		t.Fatalf("preview has %d runes, want 120 and an ellipsis", len([]rune(got)))
	}
}
