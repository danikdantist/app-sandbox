package draw

// Event is something the room tells a player. The transport adapter turns it into its wire message; the room
// knows nothing about that format.
type Event interface {
	isEvent()
}

// Snapshot is everything a new player needs to see the board as the others see it.
type Snapshot struct {
	// PlayerID is the id of the player the snapshot answers to.
	PlayerID uint16
	// Online is the number of players on the board, the new one included.
	Online int
	// Strokes are the saved strokes in the order the room accepted them.
	Strokes [][]byte
}

// StrokeCommitted announces a finished stroke to every player, its author included.
type StrokeCommitted struct {
	PlayerID uint16
	Stroke   []byte
}

// OnlineChanged announces how many players are on the board.
type OnlineChanged struct {
	Count int
}

func (Snapshot) isEvent()        {}
func (StrokeCommitted) isEvent() {}
func (OnlineChanged) isEvent()   {}

// Refusal codes the room gives to a command it cannot accept. They are part of the contract with the client.
const (
	RejectInvalidStroke  = "invalid_stroke"
	RejectStrokeTooLarge = "stroke_too_large"
	RejectNotJoined      = "not_joined"
)
