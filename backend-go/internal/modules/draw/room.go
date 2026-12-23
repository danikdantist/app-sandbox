// Package draw is the shared drawing board: players, saved strokes, and who sees what.
package draw

import "sync"

// Peer is one connected player. It is what the room needs from the transport, nothing more.
type Peer interface {
	ID() string
	// Emit sends an event on the reliable lane. It may wait for the player to read, so the room
	// calls it only from the player's own outbox goroutine, never under its lock.
	Emit(evt Event) error
	// SendFast sends a raw payload on the fast lane; it may be dropped and never waits.
	SendFast(payload []byte) error
	// Close drops the connection of a player that cannot keep up.
	Close() error
}

// Replier answers the command that caused a room call. The answer is queued like an event,
// so it keeps its order with the events other players cause.
type Replier interface {
	Reply(evt Event) error
	Reject(code, message string) error
}

// SnapshotBudget is how many bytes of strokes one snapshot may carry when the transport sends at most
// maxReliable bytes in one reliable message. The rest of the message is left for the snapshot's own fields.
func SnapshotBudget(maxReliable int) int {
	return maxReliable / 8 * 7
}

// strokeOverhead is what the wire encoding of a snapshot adds around one stroke (a tag and a length). It is a fact
// about the transport that the budget must account for; the adapter's test checks it against the real encoding.
const strokeOverhead = 4

// Room is one board shared by every player.
type Room struct {
	maxBytes int

	mu         sync.Mutex
	members    map[string]*member
	lastPlayer uint16
	strokes    [][]byte
	stored     int
}

type member struct {
	peer     Peer
	playerID uint16
	box      *outbox
}

// NewRoom makes a room that keeps at most maxSnapshotBytes of strokes. Older strokes are forgotten first.
// The caller derives the number from the largest reliable message the transport can send, so a snapshot
// always fits one message.
func NewRoom(maxSnapshotBytes int) *Room {
	return &Room{maxBytes: maxSnapshotBytes, members: map[string]*member{}}
}

// Online is the number of players on the board.
func (r *Room) Online() int {
	r.mu.Lock()
	defer r.mu.Unlock()
	return len(r.members)
}

// Join puts the peer on the board and queues the snapshot as the answer. Everyone else learns the new online count.
// The snapshot is queued before any later event, so the player sees the board first and then the changes.
func (r *Room) Join(peer Peer, cmd Replier) {
	r.mu.Lock()
	defer r.mu.Unlock()

	m, ok := r.members[peer.ID()]
	if !ok {
		m = &member{peer: peer, playerID: r.newPlayerID(), box: newOutbox()}
		r.members[peer.ID()] = m
	}
	snapshot := Snapshot{
		PlayerID: m.playerID,
		Online:   len(r.members),
		Strokes:  append([][]byte(nil), r.strokes...),
	}
	r.sendLocked(m, func() { _ = cmd.Reply(snapshot) })
	if !ok {
		r.announceOnlineLocked(peer.ID())
	}
}

// Leave removes the peer. Everyone else learns the new online count.
func (r *Room) Leave(peer Peer) {
	r.mu.Lock()
	defer r.mu.Unlock()
	m, ok := r.members[peer.ID()]
	if !ok {
		return
	}
	r.removeLocked(m)
	r.announceOnlineLocked("")
}

// Commit saves a finished stroke and announces it. The author gets it as the answer to the command,
// the others as an event, in the same order everywhere.
func (r *Room) Commit(peer Peer, stroke StrokePacket, cmd Replier) error {
	if !stroke.IsFinal() {
		return cmd.Reject(RejectInvalidStroke, "only a finished stroke can be committed")
	}
	if stroke.Len()+strokeOverhead > r.maxBytes {
		return cmd.Reject(RejectStrokeTooLarge, "the stroke does not fit the board")
	}

	r.mu.Lock()
	author, ok := r.members[peer.ID()]
	if !ok {
		r.mu.Unlock()
		return cmd.Reject(RejectNotJoined, "join the board first")
	}

	r.store(stroke.Bytes())
	evt := StrokeCommitted{PlayerID: author.playerID, Stroke: stroke.Bytes()}
	for id, m := range r.members {
		if id == peer.ID() {
			continue
		}
		r.sendLocked(m, func() { _ = m.peer.Emit(evt) })
	}
	r.sendLocked(author, func() { _ = cmd.Reply(evt) })
	r.mu.Unlock()
	return nil
}

// Relay passes a draft packet to the other players on the fast lane. Drafts are not saved.
// A draft from a peer that has not joined, or a finished stroke sent as a draft, is ignored.
func (r *Room) Relay(peer Peer, stroke StrokePacket) {
	if !stroke.IsDraft() {
		return
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	author, ok := r.members[peer.ID()]
	if !ok {
		return
	}
	payload := stroke.Relay(author.playerID)
	// SendFast never waits: a full fast lane drops the draft, which is allowed.
	for id, m := range r.members {
		if id != peer.ID() {
			_ = m.peer.SendFast(payload)
		}
	}
}

// sendLocked queues deliver for the member without waiting. A player whose queue is full cannot keep up,
// so the room drops it: the board never waits for one slow player.
func (r *Room) sendLocked(m *member, deliver func()) {
	if m.box.push(deliver) {
		return
	}
	r.removeLocked(m)
	go func() { _ = m.peer.Close() }()
	r.announceOnlineLocked("")
}

// removeLocked forgets the member and stops its queue.
func (r *Room) removeLocked(m *member) {
	delete(r.members, m.peer.ID())
	m.box.stop()
}

// store keeps the stroke and forgets the oldest ones until the snapshot fits again.
func (r *Room) store(stroke []byte) {
	r.strokes = append(r.strokes, stroke)
	r.stored += len(stroke) + strokeOverhead
	drop := 0
	for r.stored > r.maxBytes && drop < len(r.strokes)-1 {
		r.stored -= len(r.strokes[drop]) + strokeOverhead
		drop++
	}
	if drop > 0 {
		r.strokes = append([][]byte(nil), r.strokes[drop:]...)
	}
}

// announceOnlineLocked queues the current player count for every player except skipID.
// The count is read at each send: a player dropped meanwhile triggers a nested announce, and a later
// send must not carry an older number.
func (r *Room) announceOnlineLocked(skipID string) {
	for id, m := range r.members {
		if id == skipID {
			continue
		}
		evt := OnlineChanged{Count: len(r.members)}
		r.sendLocked(m, func() { _ = m.peer.Emit(evt) })
	}
}

// newPlayerID is the next id that no connected player uses. Zero is never an id.
func (r *Room) newPlayerID() uint16 {
	for {
		r.lastPlayer++
		if r.lastPlayer == 0 {
			continue
		}
		if !r.inUseLocked(r.lastPlayer) {
			return r.lastPlayer
		}
	}
}

func (r *Room) inUseLocked(id uint16) bool {
	for _, m := range r.members {
		if m.playerID == id {
			return true
		}
	}
	return false
}
