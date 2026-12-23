package draw

// Module is the drawing board as the transport sees it: four things a connected client does. It takes raw stroke
// bytes and answers with domain events; how they travel is the adapter's concern.
type Module struct {
	room *Room
}

// New makes a module around one shared room.
func New(room *Room) *Module { return &Module{room: room} }

// Join puts the peer on the board. The answer is a Snapshot.
func (m *Module) Join(peer Peer, reply Replier) {
	m.room.Join(peer, reply)
}

// Commit saves a finished stroke the client sent as raw bytes. A packet that is not a well-formed stroke is
// refused with RejectInvalidStroke.
func (m *Module) Commit(peer Peer, raw []byte, reply Replier) {
	stroke, err := ParseStroke(raw)
	if err != nil {
		_ = reply.Reject(RejectInvalidStroke, err.Error())
		return
	}
	_ = m.room.Commit(peer, stroke, reply)
}

// Draft relays a raw draft packet from the fast lane to the other players. A packet that does not parse is
// dropped: the fast lane is best effort.
func (m *Module) Draft(peer Peer, raw []byte) {
	if stroke, err := ParseStroke(raw); err == nil {
		m.room.Relay(peer, stroke)
	}
}

// Leave removes the peer from the board when its connection ends.
func (m *Module) Leave(peer Peer) {
	m.room.Leave(peer)
}
