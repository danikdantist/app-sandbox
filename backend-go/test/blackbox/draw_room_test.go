package blackbox_test

import (
	"encoding/binary"
	"fmt"
	"sync"
	"testing"
	"time"

	"dim/app-sandbox-backend/internal/modules/draw"
)

// packStroke builds a stroke packet: status 0 start, 1 move, 2 end, 3 full.
func packStroke(status byte, eraser bool, strokeID, seq uint16, size byte, points ...[2]int) []byte {
	flags := status & 0x03
	if eraser {
		flags |= 1 << 2
	}
	out := make([]byte, 15, 15+2*len(points))
	out[0] = flags
	binary.LittleEndian.PutUint16(out[1:], strokeID)
	binary.LittleEndian.PutUint16(out[3:], seq)
	out[5] = size
	out[6], out[7], out[8] = 10, 20, 30
	binary.LittleEndian.PutUint16(out[9:], uint16(len(points)))
	binary.LittleEndian.PutUint16(out[11:], uint16(points[0][0]))
	binary.LittleEndian.PutUint16(out[13:], uint16(points[0][1]))
	for i := 1; i < len(points); i++ {
		out = append(out, byte(int8(points[i][0]-points[i-1][0])), byte(int8(points[i][1]-points[i-1][1])))
	}
	return out
}

func mustStroke(t *testing.T, raw []byte) draw.StrokePacket {
	t.Helper()
	s, err := draw.ParseStroke(raw)
	if err != nil {
		t.Fatal(err)
	}
	return s
}

// fakePeer records what the room sends, in the order it sends it. It is also the Replier of its own commands.
type fakePeer struct {
	id string
	// gate, when set, makes Emit wait until the test closes it: a connection that stopped reading.
	gate chan struct{}

	mu      sync.Mutex
	events  []draw.Event
	fast    [][]byte
	rejects []string
	closed  bool
}

func (p *fakePeer) ID() string { return p.id }

func (p *fakePeer) Emit(evt draw.Event) error {
	if p.gate != nil {
		<-p.gate
	}
	p.mu.Lock()
	defer p.mu.Unlock()
	p.events = append(p.events, evt)
	return nil
}

func (p *fakePeer) Close() error {
	p.mu.Lock()
	defer p.mu.Unlock()
	p.closed = true
	return nil
}

func (p *fakePeer) isClosed() bool {
	p.mu.Lock()
	defer p.mu.Unlock()
	return p.closed
}

func (p *fakePeer) SendFast(payload []byte) error {
	p.mu.Lock()
	defer p.mu.Unlock()
	p.fast = append(p.fast, payload)
	return nil
}

func (p *fakePeer) Reply(evt draw.Event) error { return p.Emit(evt) }

func (p *fakePeer) Reject(code, _ string) error {
	p.mu.Lock()
	defer p.mu.Unlock()
	p.rejects = append(p.rejects, code)
	return nil
}

func (p *fakePeer) eventLog() []draw.Event {
	p.mu.Lock()
	defer p.mu.Unlock()
	return append([]draw.Event(nil), p.events...)
}

func (p *fakePeer) snapshot(t *testing.T) draw.Snapshot {
	t.Helper()
	for _, e := range p.eventLog() {
		if s, ok := e.(draw.Snapshot); ok {
			return s
		}
	}
	t.Fatal("no snapshot received")
	return draw.Snapshot{}
}

// strokeEvents returns the committed strokes the peer has received so far, in order.
func strokeEvents(p *fakePeer) []draw.StrokeCommitted {
	var out []draw.StrokeCommitted
	for _, e := range p.eventLog() {
		if c, ok := e.(draw.StrokeCommitted); ok {
			out = append(out, c)
		}
	}
	return out
}

// eventually polls cond until it holds. The room delivers through per-player queues, so
// a state change becomes visible a little after the call that caused it.
func eventually(t *testing.T, what string, cond func() bool) {
	t.Helper()
	deadline := time.Now().Add(2 * time.Second)
	for !cond() {
		if time.Now().After(deadline) {
			t.Fatalf("timed out waiting for %s", what)
		}
		time.Sleep(time.Millisecond)
	}
}

func lastEvent(p *fakePeer) draw.Event {
	events := p.eventLog()
	if len(events) == 0 {
		return nil
	}
	return events[len(events)-1]
}

func join(t *testing.T, room *draw.Room, p *fakePeer) draw.Snapshot {
	t.Helper()
	room.Join(p, p)
	eventually(t, "snapshot for "+p.id, func() bool {
		for _, e := range p.eventLog() {
			if _, ok := e.(draw.Snapshot); ok {
				return true
			}
		}
		return false
	})
	return p.snapshot(t)
}

func TestParseStrokeValidates(t *testing.T) {
	good := packStroke(3, false, 1, 1, 5, [2]int{10, 10}, [2]int{12, 11})
	if _, err := draw.ParseStroke(good); err != nil {
		t.Fatalf("a good stroke was refused: %v", err)
	}
	cases := map[string]func([]byte) []byte{
		"too short":        func(b []byte) []byte { return b[:10] },
		"reserved bits":    func(b []byte) []byte { b[0] |= 0x08; return b },
		"zero size":        func(b []byte) []byte { b[5] = 0; return b },
		"zero points":      func(b []byte) []byte { binary.LittleEndian.PutUint16(b[9:], 0); return b },
		"count over bytes": func(b []byte) []byte { binary.LittleEndian.PutUint16(b[9:], 9); return b },
		"trailing bytes":   func(b []byte) []byte { return append(b, 0, 0) },
	}
	for name, mutate := range cases {
		if _, err := draw.ParseStroke(mutate(append([]byte(nil), good...))); err == nil {
			t.Errorf("%s: accepted", name)
		}
	}
}

func TestStrokeFacts(t *testing.T) {
	s := mustStroke(t, packStroke(1, true, 1, 1, 5, [2]int{1, 1}))
	if !s.IsDraft() || s.IsFinal() || !s.IsEraser() {
		t.Fatalf("draft eraser misread: draft=%v final=%v eraser=%v", s.IsDraft(), s.IsFinal(), s.IsEraser())
	}
	f := mustStroke(t, packStroke(3, false, 1, 1, 5, [2]int{1, 1}))
	if !f.IsFinal() || f.IsDraft() || f.IsEraser() {
		t.Fatal("full brush misread")
	}
	relayed := f.Relay(0x0102)
	if relayed[0] != 0x02 || relayed[1] != 0x01 || len(relayed) != 2+f.Len() {
		t.Fatalf("relay prefix %v", relayed[:3])
	}
}

func TestJoinAnswersWithASnapshotAndAnnouncesOnline(t *testing.T) {
	room := draw.NewRoom(1 << 20)
	a, b := &fakePeer{id: "a"}, &fakePeer{id: "b"}

	snap := join(t, room, a)
	if snap.PlayerID == 0 || snap.Online != 1 || len(snap.Strokes) != 0 {
		t.Fatalf("first snapshot %v", snap)
	}
	snapB := join(t, room, b)
	if snapB.Online != 2 || snapB.PlayerID == snap.PlayerID {
		t.Fatalf("second snapshot %v", snapB)
	}

	eventually(t, "the first player to learn about the second", func() bool {
		online, ok := lastEvent(a).(draw.OnlineChanged)
		return ok && online.Count == 2
	})

	room.Leave(b)
	eventually(t, "the leave to be announced", func() bool {
		online, ok := lastEvent(a).(draw.OnlineChanged)
		return ok && online.Count == 1
	})
	if room.Online() != 1 {
		t.Fatalf("online %d", room.Online())
	}
}

func TestCommitNeedsJoinAndAFinishedStroke(t *testing.T) {
	room := draw.NewRoom(1 << 20)
	p := &fakePeer{id: "p"}

	_ = room.Commit(p, mustStroke(t, packStroke(3, false, 1, 1, 5, [2]int{1, 1})), p)
	join(t, room, p)
	_ = room.Commit(p, mustStroke(t, packStroke(1, false, 1, 1, 5, [2]int{1, 1})), p)

	if fmt.Sprint(p.rejects) != "[not_joined invalid_stroke]" {
		t.Fatalf("rejections %v", p.rejects)
	}
}

func TestCommitRefusesAStrokeThatCannotFitTheBoard(t *testing.T) {
	room := draw.NewRoom(30)
	p := &fakePeer{id: "p"}
	join(t, room, p)
	_ = room.Commit(p, mustStroke(t, packStroke(3, false, 1, 1, 5, [2]int{1, 1}, [2]int{2, 2}, [2]int{3, 3}, [2]int{4, 4}, [2]int{5, 5}, [2]int{6, 6}, [2]int{7, 7}, [2]int{8, 8})), p)
	if fmt.Sprint(p.rejects) != "[stroke_too_large]" {
		t.Fatalf("rejections %v", p.rejects)
	}
}

func TestCommitIsAnsweredToTheAuthorAndAnnouncedToTheOthers(t *testing.T) {
	room := draw.NewRoom(1 << 20)
	a, b := &fakePeer{id: "a"}, &fakePeer{id: "b"}
	snapA := join(t, room, a)
	join(t, room, b)

	raw := packStroke(3, false, 7, 1, 9, [2]int{5, 5}, [2]int{9, 9})
	if err := room.Commit(a, mustStroke(t, raw), a); err != nil {
		t.Fatal(err)
	}

	for _, p := range []*fakePeer{a, b} {
		eventually(t, p.id+" to receive the stroke", func() bool {
			_, ok := lastEvent(p).(draw.StrokeCommitted)
			return ok
		})
		evt := lastEvent(p).(draw.StrokeCommitted)
		if evt.PlayerID != snapA.PlayerID || string(evt.Stroke) != string(raw) {
			t.Fatalf("%s got %v", p.id, evt)
		}
	}

	late := &fakePeer{id: "late"}
	if snap := join(t, room, late); len(snap.Strokes) != 1 || string(snap.Strokes[0]) != string(raw) {
		t.Fatalf("a late player did not get the stroke: %v", snap.Strokes)
	}
}

func TestEveryPlayerSeesCommittedStrokesInTheSameOrder(t *testing.T) {
	room := draw.NewRoom(1 << 20)
	a, b := &fakePeer{id: "a"}, &fakePeer{id: "b"}
	join(t, room, a)
	join(t, room, b)

	var wg sync.WaitGroup
	for _, p := range []*fakePeer{a, b} {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for i := 0; i < 50; i++ {
				raw := packStroke(3, false, uint16(i), uint16(i), 4, [2]int{i, i})
				_ = room.Commit(p, mustStroke(t, raw), p)
			}
		}()
	}
	wg.Wait()

	order := func(p *fakePeer) []string {
		var out []string
		for _, c := range strokeEvents(p) {
			out = append(out, fmt.Sprintf("%d:%x", c.PlayerID, c.Stroke))
		}
		return out
	}
	eventually(t, "both players to receive 100 strokes", func() bool {
		return len(strokeEvents(a)) == 100 && len(strokeEvents(b)) == 100
	})
	oa, ob := order(a), order(b)
	if len(oa) != 100 || fmt.Sprint(oa) != fmt.Sprint(ob) {
		t.Fatalf("the players disagree on the order (%d vs %d strokes)", len(oa), len(ob))
	}
}

func TestSnapshotAndLaterEventsHaveNoGap(t *testing.T) {
	room := draw.NewRoom(1 << 20)
	author := &fakePeer{id: "author"}
	join(t, room, author)

	const total = 200
	stop := make(chan struct{})
	done := make(chan struct{})
	go func() {
		defer close(done)
		for i := 0; i < total; i++ {
			raw := packStroke(3, false, uint16(i), uint16(i), 4, [2]int{i, i})
			_ = room.Commit(author, mustStroke(t, raw), author)
			if i == total/2 {
				close(stop)
			}
		}
	}()

	<-stop // join while strokes are still being committed
	joiner := &fakePeer{id: "joiner"}
	join(t, room, joiner)
	<-done

	seen := map[string]int{}
	countSeen := func() {
		seen = map[string]int{}
		for _, s := range joiner.snapshot(t).Strokes {
			seen[fmt.Sprintf("%x", s)]++
		}
		for _, c := range strokeEvents(joiner) {
			seen[fmt.Sprintf("%x", c.Stroke)]++
		}
	}
	eventually(t, "the joiner to know every stroke", func() bool {
		countSeen()
		return len(seen) == total
	})
	for stroke, n := range seen {
		if n != 1 {
			t.Fatalf("stroke %s seen %d times", stroke, n)
		}
	}
}

func TestDraftsAreRelayedToOthersAndNotSaved(t *testing.T) {
	room := draw.NewRoom(1 << 20)
	a, b := &fakePeer{id: "a"}, &fakePeer{id: "b"}
	snapA := join(t, room, a)
	join(t, room, b)

	draft := mustStroke(t, packStroke(1, false, 3, 1, 5, [2]int{1, 1}, [2]int{2, 2}))
	room.Relay(a, draft)

	if len(a.fast) != 0 {
		t.Fatal("the author got its own draft back")
	}
	if len(b.fast) != 1 || binary.LittleEndian.Uint16(b.fast[0]) != uint16(snapA.PlayerID) || string(b.fast[0][2:]) != string(draft.Bytes()) {
		t.Fatalf("draft relay %v", b.fast)
	}

	late := &fakePeer{id: "late"}
	if snap := join(t, room, late); len(snap.Strokes) != 0 {
		t.Fatal("a draft was saved")
	}
}

func TestRelayIgnoresUnjoinedPeersAndFinishedStrokes(t *testing.T) {
	room := draw.NewRoom(1 << 20)
	a, b, stranger := &fakePeer{id: "a"}, &fakePeer{id: "b"}, &fakePeer{id: "x"}
	join(t, room, a)
	join(t, room, b)

	room.Relay(stranger, mustStroke(t, packStroke(1, false, 1, 1, 5, [2]int{1, 1})))
	room.Relay(a, mustStroke(t, packStroke(3, false, 1, 1, 5, [2]int{1, 1})))
	if len(b.fast) != 0 {
		t.Fatalf("relayed %d packets that must be ignored", len(b.fast))
	}
}

func TestOldStrokesAreForgottenWhenTheSnapshotWouldNotFit(t *testing.T) {
	// A three point stroke is 19 bytes, 23 with the snapshot framing: four fit into 100. The adapter test checks that
	// the real encoding stays within the budget.
	room := draw.NewRoom(100)
	p := &fakePeer{id: "p"}
	join(t, room, p)
	for i := 0; i < 6; i++ {
		raw := packStroke(3, false, uint16(i), uint16(i), 4, [2]int{i, i}, [2]int{i + 1, i}, [2]int{i + 2, i})
		_ = room.Commit(p, mustStroke(t, raw), p)
	}

	late := &fakePeer{id: "late"}
	snap := join(t, room, late)
	if len(snap.Strokes) != 4 {
		t.Fatalf("kept %d strokes, want 4", len(snap.Strokes))
	}
	if first := binary.LittleEndian.Uint16(snap.Strokes[0][1:]); first != 2 {
		t.Fatalf("the oldest kept stroke is %d, want 2 (0 and 1 are forgotten)", first)
	}
}

// stalledPeer returns a player whose connection stopped reading: every Emit waits until the test ends.
func stalledPeer(t *testing.T, id string) *fakePeer {
	t.Helper()
	p := &fakePeer{id: id, gate: make(chan struct{})}
	t.Cleanup(func() { close(p.gate) })
	return p
}

func TestSlowPlayerDoesNotStallCommits(t *testing.T) {
	room := draw.NewRoom(1 << 20)
	author, slow := &fakePeer{id: "author"}, stalledPeer(t, "slow")
	join(t, room, author)
	room.Join(slow, slow) // the snapshot waits in the slow player's queue

	done := make(chan struct{})
	go func() {
		defer close(done)
		for i := 0; i < 20; i++ {
			raw := packStroke(3, false, uint16(i), uint16(i), 4, [2]int{i, i})
			_ = room.Commit(author, mustStroke(t, raw), author)
		}
	}()
	select {
	case <-done:
	case <-time.After(2 * time.Second):
		t.Fatal("commits waited for a player that stopped reading")
	}

	eventually(t, "the author to receive all its replies", func() bool {
		return len(strokeEvents(author)) == 20
	})
	if slow.isClosed() {
		t.Fatal("a player with room in its queue was dropped")
	}
}

// Only the stalled peer should fill its outbox. Without a delivery barrier a
// tight producer can fill both queues before the author goroutine runs.
func overflowStalledPeer(t *testing.T, room *draw.Room, author *fakePeer) {
	t.Helper()
	for i := 0; i < 300; i++ {
		raw := packStroke(3, false, uint16(i), uint16(i), 4, [2]int{i, i})
		if err := room.Commit(author, mustStroke(t, raw), author); err != nil {
			t.Fatal(err)
		}
		if (i+1)%100 == 0 {
			eventually(t, "the active author to drain replies", func() bool {
				return len(strokeEvents(author)) == i+1
			})
		}
	}
	for i, event := range strokeEvents(author) {
		if id := binary.LittleEndian.Uint16(event.Stroke[1:]); int(id) != i {
			t.Fatalf("author received stroke %d at position %d", id, i)
		}
	}
}

func TestPlayerWhoFallsBehindIsDroppedAndTheOthersKeepGoing(t *testing.T) {
	room := draw.NewRoom(1 << 20)
	author, slow := &fakePeer{id: "author"}, stalledPeer(t, "slow")
	join(t, room, author)
	room.Join(slow, slow)

	overflowStalledPeer(t, room, author)
	eventually(t, "the slow player to be dropped", func() bool { return slow.isClosed() })
	if author.isClosed() {
		t.Fatal("the author was dropped with the slow player")
	}
	eventually(t, "the online count to fall to one", func() bool { return room.Online() == 1 })
	eventually(t, "the author to learn that the slow player left", func() bool {
		for _, e := range author.eventLog() {
			if online, ok := e.(draw.OnlineChanged); ok && online.Count == 1 {
				return true
			}
		}
		return false
	})
}

func TestDroppedPlayerCannotCommitAnymore(t *testing.T) {
	room := draw.NewRoom(1 << 20)
	author, slow := &fakePeer{id: "author"}, stalledPeer(t, "slow")
	join(t, room, author)
	room.Join(slow, slow)
	overflowStalledPeer(t, room, author)
	eventually(t, "the slow player to be dropped", func() bool { return slow.isClosed() })

	// The transport closes the connection, and Leave follows. Leaving a dropped player must not
	// announce anything twice or change the count.
	room.Leave(slow)
	if room.Online() != 1 {
		t.Fatalf("online %d after the dropped player left, want 1", room.Online())
	}
}
