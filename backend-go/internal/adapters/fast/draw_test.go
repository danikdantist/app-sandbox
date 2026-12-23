package fast

import (
	"encoding/binary"
	"encoding/hex"
	"testing"

	"google.golang.org/protobuf/proto"

	"dim/app-sandbox-backend/internal/modules/draw"
)

// TestDrawEventsKeepTheirWireForm pins the bytes a client receives. The expected hex is written by hand from the
// field numbers in draw.proto, so a change of the encoding, or of the proto, breaks this test.
func TestDrawEventsKeepTheirWireForm(t *testing.T) {
	cases := []struct {
		name string
		evt  draw.Event
		want string
	}{
		{
			name: "snapshot: player 3, two online, strokes 0102 and 03",
			evt:  draw.Snapshot{PlayerID: 3, Online: 2, Strokes: [][]byte{{1, 2}, {3}}},
			want: "0803" + "1002" + "1a020102" + "1a0103",
		},
		{
			name: "stroke committed: player 3, stroke 0908",
			evt:  draw.StrokeCommitted{PlayerID: 3, Stroke: []byte{9, 8}},
			want: "0803" + "120209" + "08",
		},
		{
			name: "online changed: five",
			evt:  draw.OnlineChanged{Count: 5},
			want: "0805",
		},
	}
	for _, c := range cases {
		msg, err := encodeDrawEvent(c.evt)
		if err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		raw, err := proto.MarshalOptions{Deterministic: true}.Marshal(msg)
		if err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		if got := hex.EncodeToString(raw); got != c.want {
			t.Errorf("%s: wire = %s, want %s", c.name, got, c.want)
		}
	}
}

func TestEncodeRefusesAnEventItDoesNotKnow(t *testing.T) {
	if _, err := encodeDrawEvent(nil); err == nil {
		t.Fatal("encoded a nil event")
	}
}

// snapshotPeer keeps the snapshot the room sends it.
type snapshotPeer struct {
	snapshot chan draw.Snapshot
}

func (p *snapshotPeer) ID() string { return "late" }
func (p *snapshotPeer) Emit(evt draw.Event) error {
	if s, ok := evt.(draw.Snapshot); ok {
		p.snapshot <- s
	}
	return nil
}
func (p *snapshotPeer) SendFast([]byte) error { return nil }
func (p *snapshotPeer) Close() error          { return nil }
func (p *snapshotPeer) Reply(evt draw.Event) error {
	return p.Emit(evt)
}
func (p *snapshotPeer) Reject(string, string) error { return nil }

// TestSnapshotOfAFullBoardFitsItsBudget checks the room's idea of what a stroke costs in a snapshot against the
// real encoding: a board filled to its budget must encode into no more than the budget plus the snapshot's own
// small fields.
func TestSnapshotOfAFullBoardFitsItsBudget(t *testing.T) {
	const budget = 100
	room := draw.NewRoom(budget)
	author := &snapshotPeer{snapshot: make(chan draw.Snapshot, 1)}
	room.Join(author, author)
	<-author.snapshot
	for i := 0; i < 6; i++ {
		// A three point stroke is 19 bytes; the strokes of the later ones push the earlier ones out.
		raw := make([]byte, 19)
		binary.LittleEndian.PutUint16(raw[1:], uint16(i))
		raw[0] = 3
		raw[5] = 4
		binary.LittleEndian.PutUint16(raw[9:], 3)
		stroke, err := draw.ParseStroke(raw)
		if err != nil {
			t.Fatal(err)
		}
		if err := room.Commit(author, stroke, author); err != nil {
			t.Fatal(err)
		}
	}

	late := &snapshotPeer{snapshot: make(chan draw.Snapshot, 1)}
	room.Join(late, late)
	snap := <-late.snapshot

	msg, err := encodeDrawEvent(snap)
	if err != nil {
		t.Fatal(err)
	}
	const ownFields = 8 // player id and online count: two small varints with their tags
	if size := proto.Size(msg); size > budget+ownFields {
		t.Fatalf("snapshot encodes to %d bytes, want at most %d", size, budget+ownFields)
	}
	if len(snap.Strokes) == 0 {
		t.Fatal("the board kept no strokes")
	}
}
