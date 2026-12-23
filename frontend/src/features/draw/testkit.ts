// Helpers for the tests of the draw feature.
import type { StrokePacket } from "./strokeCodec";

export const packet = (over: Partial<StrokePacket> = {}): StrokePacket => ({
  status: "move",
  eraser: false,
  strokeId: 1,
  seq: 1,
  size: 8,
  color: { r: 10, g: 20, b: 30 },
  points: [
    { x: 10, y: 10 },
    { x: 20, y: 20 },
  ],
  ...over,
});
