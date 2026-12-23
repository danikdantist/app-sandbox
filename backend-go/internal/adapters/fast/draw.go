// Package fast adapts the fast transport (dim/fast) to the draw module: it decodes the client's commands, feeds
// them to the module, and encodes the module's events into the sandbox.draw.v1 wire messages.
package fast

import (
	"fmt"

	"google.golang.org/protobuf/proto"

	dimfast "dim/fast"

	drawv1 "dim/app-sandbox-backend/gen/sandbox/draw/v1"
	"dim/app-sandbox-backend/internal/modules/draw"
)

// ServeDraw returns the handler the fast server runs for each authenticated client of the drawing board.
func ServeDraw(board *draw.Module) func(dimfast.Endpoint) {
	return func(ep dimfast.Endpoint) { serveDraw(board, ep) }
}

func serveDraw(board *draw.Module, ep dimfast.Endpoint) {
	peer := drawPeer{ep: ep}
	defer board.Leave(peer)

	router := dimfast.NewRouter()
	dimfast.Handle(router, func(cmd dimfast.Command, _ *drawv1.JoinCmd) {
		board.Join(peer, drawReply{cmd: cmd})
	})
	dimfast.Handle(router, func(cmd dimfast.Command, msg *drawv1.CommitStrokeCmd) {
		board.Commit(peer, msg.GetStroke(), drawReply{cmd: cmd})
	})

	go relayDrafts(board, peer, ep)
	router.Serve(ep)
}

// relayDrafts forwards the raw fast lane of one client to the board.
func relayDrafts(board *draw.Module, peer draw.Peer, ep dimfast.Endpoint) {
	for raw := range ep.Fast() {
		board.Draft(peer, raw)
	}
}

// drawPeer is one connected client as the room sees it.
type drawPeer struct {
	ep dimfast.Endpoint
}

func (p drawPeer) ID() string { return p.ep.ID() }

func (p drawPeer) Emit(evt draw.Event) error {
	msg, err := encodeDrawEvent(evt)
	if err != nil {
		return err
	}
	return p.ep.Emit(msg)
}

func (p drawPeer) SendFast(payload []byte) error { return p.ep.SendFast(payload) }

func (p drawPeer) Close() error { return p.ep.Close() }

// drawReply answers one command of a client.
type drawReply struct {
	cmd dimfast.Command
}

func (r drawReply) Reply(evt draw.Event) error {
	msg, err := encodeDrawEvent(evt)
	if err != nil {
		return err
	}
	return r.cmd.Reply(msg)
}

func (r drawReply) Reject(code, message string) error { return r.cmd.Reject(code, message) }

// encodeDrawEvent is the one place that knows how a room event looks on the wire.
func encodeDrawEvent(evt draw.Event) (proto.Message, error) {
	switch e := evt.(type) {
	case draw.Snapshot:
		return &drawv1.SnapshotEvt{PlayerId: uint32(e.PlayerID), Online: uint32(e.Online), Strokes: e.Strokes}, nil
	case draw.StrokeCommitted:
		return &drawv1.StrokeCommittedEvt{PlayerId: uint32(e.PlayerID), Stroke: e.Stroke}, nil
	case draw.OnlineChanged:
		return &drawv1.OnlineEvt{Count: uint32(e.Count)}, nil
	default:
		return nil, fmt.Errorf("draw: no wire form for %T", evt)
	}
}
