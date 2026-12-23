//! Domain events emitted by the drawing board room and refusal codes.

/// Events announced by the drawing room. The transport adapter owns their wire encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrawEvent {
    Snapshot(Snapshot),
    StrokeCommitted(StrokeCommitted),
    OnlineChanged(OnlineChanged),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub player_id: u16,
    pub online: usize,
    pub strokes: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrokeCommitted {
    pub player_id: u16,
    pub stroke: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnlineChanged {
    pub count: usize,
}

/// Refusal codes returned to clients on invalid commands (part of the client contract).
pub const REJECT_INVALID_STROKE: &str = "invalid_stroke";
pub const REJECT_STROKE_TOO_LARGE: &str = "stroke_too_large";
pub const REJECT_NOT_JOINED: &str = "not_joined";
