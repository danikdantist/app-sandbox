package draw

import (
	"encoding/binary"
	"errors"
	"fmt"
)

// Stroke wire format (little endian):
//
//	0      flags    u8   bits 0-1 status (0 start, 1 move, 2 end, 3 full), bit 2 eraser, bits 3-7 reserved (0)
//	1      strokeId u16  per player
//	3      seq      u16  packet counter of the player
//	5      size     u8   brush size, 1..255
//	6      r, g, b  u8
//	9      count    u16  number of points, at least 1
//	11     startX   u16
//	13     startY   u16
//	15     (count-1) pairs of int8 dx, dy
const strokeHeaderSize = 15

// ErrInvalidStroke means the bytes are not a well-formed stroke packet.
var ErrInvalidStroke = errors.New("invalid stroke")

type strokeStatus uint8

const (
	statusStart strokeStatus = 0
	statusMove  strokeStatus = 1
	statusEnd   strokeStatus = 2
	statusFull  strokeStatus = 3
)

const (
	eraserBit    = 1 << 2
	reservedMask = 0xf8
)

// StrokePacket is a validated stroke packet. Callers cannot build an invalid one.
type StrokePacket struct {
	raw []byte
}

// ParseStroke validates raw and keeps a copy.
func ParseStroke(raw []byte) (StrokePacket, error) {
	if len(raw) < strokeHeaderSize {
		return StrokePacket{}, fmt.Errorf("%w: %d bytes is shorter than the header", ErrInvalidStroke, len(raw))
	}
	if raw[0]&reservedMask != 0 {
		return StrokePacket{}, fmt.Errorf("%w: reserved flag bits are set", ErrInvalidStroke)
	}
	if raw[5] == 0 {
		return StrokePacket{}, fmt.Errorf("%w: brush size is zero", ErrInvalidStroke)
	}
	count := int(binary.LittleEndian.Uint16(raw[9:11]))
	if count == 0 {
		return StrokePacket{}, fmt.Errorf("%w: no points", ErrInvalidStroke)
	}
	if want := strokeHeaderSize + (count-1)*2; len(raw) != want {
		return StrokePacket{}, fmt.Errorf("%w: %d points need %d bytes, got %d", ErrInvalidStroke, count, want, len(raw))
	}
	return StrokePacket{raw: append([]byte(nil), raw...)}, nil
}

func (p StrokePacket) status() strokeStatus { return strokeStatus(p.raw[0] & 0x03) }

// IsFinal reports whether the packet is a finished stroke ("full"), the only kind that is saved.
func (p StrokePacket) IsFinal() bool { return p.status() == statusFull }

// IsDraft reports whether the packet is a part of a stroke in progress (start, move or end).
func (p StrokePacket) IsDraft() bool { return !p.IsFinal() }

// IsEraser reports whether the stroke erases instead of painting.
func (p StrokePacket) IsEraser() bool { return p.raw[0]&eraserBit != 0 }

// Bytes is the packet as it came.
func (p StrokePacket) Bytes() []byte { return p.raw }

// Len is the size of the packet in bytes.
func (p StrokePacket) Len() int { return len(p.raw) }

// Relay is the packet as other players receive a draft: the author's player id in front.
func (p StrokePacket) Relay(playerID uint16) []byte {
	out := make([]byte, 2+len(p.raw))
	binary.LittleEndian.PutUint16(out, playerID)
	copy(out[2:], p.raw)
	return out
}
