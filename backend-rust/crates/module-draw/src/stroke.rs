//! Compact binary stroke packet parser and serializer (little-endian).
//!
//! Wire layout:
//! - `0`      flags    u8   bits 0..=1 status (0 start, 1 move, 2 end, 3 full), bit 2 eraser, bits 3..=7 reserved (0)
//! - `1..3`   strokeId u16  per player
//! - `3..5`   seq      u16  packet counter
//! - `5`      size     u8   brush size (1..=255)
//! - `6..9`   r, g, b  u8
//! - `9..11`  count    u16  number of points (>= 1)
//! - `11..13` startX   u16
//! - `13..15` startY   u16
//! - `15..`   (count - 1) pairs of i8 dx, dy

const STROKE_HEADER_SIZE: usize = 15;
const STATUS_FULL: u8 = 3;
const ERASER_BIT: u8 = 1 << 2;
const RESERVED_MASK: u8 = 0xf8;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum StrokeError {
    #[error("invalid stroke: {0} bytes is shorter than the header")]
    TooShort(usize),
    #[error("invalid stroke: reserved flag bits are set")]
    ReservedBits,
    #[error("invalid stroke: brush size is zero")]
    ZeroBrushSize,
    #[error("invalid stroke: no points")]
    NoPoints,
    #[error("invalid stroke: {count} points need {want} bytes, got {got}")]
    LengthMismatch {
        count: usize,
        want: usize,
        got: usize,
    },
}

/// Validated stroke packet. Only [`StrokePacket::parse`] constructs one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrokePacket {
    raw: Vec<u8>,
}

impl StrokePacket {
    pub fn parse(raw: &[u8]) -> Result<Self, StrokeError> {
        if raw.len() < STROKE_HEADER_SIZE {
            return Err(StrokeError::TooShort(raw.len()));
        }
        if raw[0] & RESERVED_MASK != 0 {
            return Err(StrokeError::ReservedBits);
        }
        if raw[5] == 0 {
            return Err(StrokeError::ZeroBrushSize);
        }
        let count = u16::from_le_bytes([raw[9], raw[10]]) as usize;
        if count == 0 {
            return Err(StrokeError::NoPoints);
        }
        let want = STROKE_HEADER_SIZE + (count - 1) * 2;
        if raw.len() != want {
            return Err(StrokeError::LengthMismatch {
                count,
                want,
                got: raw.len(),
            });
        }
        Ok(Self { raw: raw.to_vec() })
    }

    /// True when the packet is a finished stroke (`status == full`), the only kind saved on the board.
    pub fn is_final(&self) -> bool {
        (self.raw[0] & 0x03) == STATUS_FULL
    }

    /// True when the packet is a draft stroke (`start`, `move`, or `end`).
    pub fn is_draft(&self) -> bool {
        !self.is_final()
    }

    pub fn is_eraser(&self) -> bool {
        (self.raw[0] & ERASER_BIT) != 0
    }

    pub fn bytes(&self) -> &[u8] {
        &self.raw
    }

    pub fn len(&self) -> usize {
        self.raw.len()
    }

    pub fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }

    /// Builds the fast-lane relay payload: little-endian `player_id u16` followed by the stroke bytes.
    pub fn relay(&self, player_id: u16) -> Vec<u8> {
        let mut out = Vec::with_capacity(2 + self.raw.len());
        out.extend_from_slice(&player_id.to_le_bytes());
        out.extend_from_slice(&self.raw);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_stroke(status: u8, points: u16) -> Vec<u8> {
        let mut raw = vec![0u8; STROKE_HEADER_SIZE + (points as usize - 1) * 2];
        raw[0] = status;
        raw[5] = 4;
        raw[9..11].copy_from_slice(&points.to_le_bytes());
        raw
    }

    #[test]
    fn parses_valid_and_rejects_malformed() {
        let draft = StrokePacket::parse(&valid_stroke(1, 3)).unwrap();
        assert!(draft.is_draft());
        assert!(!draft.is_final());
        let relayed = draft.relay(0x0102);
        assert_eq!(&relayed[..2], &[0x02, 0x01]);
        assert_eq!(&relayed[2..], draft.bytes());

        let full = StrokePacket::parse(&valid_stroke(3, 1)).unwrap();
        assert!(full.is_final());
        assert!(!full.is_draft());

        assert!(matches!(StrokePacket::parse(&[0; 14]), Err(StrokeError::TooShort(14))));

        let mut bad_bits = valid_stroke(3, 1);
        bad_bits[0] |= 0x08;
        assert_eq!(StrokePacket::parse(&bad_bits), Err(StrokeError::ReservedBits));

        let mut zero_size = valid_stroke(3, 1);
        zero_size[5] = 0;
        assert_eq!(StrokePacket::parse(&zero_size), Err(StrokeError::ZeroBrushSize));

        let mut no_pts = valid_stroke(3, 1);
        no_pts[9..11].copy_from_slice(&0u16.to_le_bytes());
        assert_eq!(StrokePacket::parse(&no_pts), Err(StrokeError::NoPoints));

        let mut wrong_len = valid_stroke(3, 2);
        wrong_len.pop();
        assert!(matches!(
            StrokePacket::parse(&wrong_len),
            Err(StrokeError::LengthMismatch { .. })
        ));
    }
}
