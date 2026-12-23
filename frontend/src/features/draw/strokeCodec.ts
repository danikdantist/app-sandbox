// Binary format of one stroke packet, little endian. The Go side (modules/draw/stroke.go) reads the same bytes.
//
//   0   flags    u8   bits 0-1 status (0 start, 1 move, 2 end, 3 full), bit 2 eraser, bits 3-7 reserved (0)
//   1   strokeId u16  per player
//   3   seq      u16  packet counter of the player
//   5   size     u8   brush size, 1..255
//   6   r g b    u8
//   9   count    u16  number of points, at least 1
//   11  startX   u16
//   13  startY   u16
//   15  (count-1) pairs of int8 dx, dy

export const HEADER_SIZE = 15;
export const MAX_COORDINATE = 65535;
export const MAX_POINT_COUNT = 65535;
/** Largest step between two points that one int8 pair can carry. */
const MAX_STEP = 127;

export type StrokeStatus = "start" | "move" | "end" | "full";

export interface Point {
  x: number;
  y: number;
}

export interface Rgb {
  r: number;
  g: number;
  b: number;
}

export interface StrokePacket {
  status: StrokeStatus;
  eraser: boolean;
  strokeId: number;
  seq: number;
  size: number;
  color: Rgb;
  points: Point[];
}

export class StrokeFormatError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "StrokeFormatError";
  }
}

const STATUS_CODES: StrokeStatus[] = ["start", "move", "end", "full"];
const ERASER_BIT = 1 << 2;
const RESERVED_MASK = 0xf8;

function clampCoordinate(v: number): number {
  return Math.min(MAX_COORDINATE, Math.max(0, Math.round(v)));
}

/**
 * Brings points into what the format can carry: integer coordinates inside 0..65535, and no step above 127 in
 * either axis (a longer jump becomes several shorter steps on the same line).
 */
export function normalizePoints(points: readonly Point[]): Point[] {
  const out: Point[] = [];
  for (const p of points) {
    const next = { x: clampCoordinate(p.x), y: clampCoordinate(p.y) };
    const prev = out[out.length - 1];
    if (!prev) {
      out.push(next);
      continue;
    }
    const dx = next.x - prev.x;
    const dy = next.y - prev.y;
    const steps = Math.ceil(Math.max(Math.abs(dx), Math.abs(dy)) / MAX_STEP);
    for (let k = 1; k < steps; k++) {
      out.push({ x: prev.x + Math.round((dx * k) / steps), y: prev.y + Math.round((dy * k) / steps) });
    }
    out.push(next);
  }
  return out;
}

/** The most points that fit a packet of at most limitBytes. */
export function maxPointsFor(limitBytes: number): number {
  return Math.max(1, Math.min(MAX_POINT_COUNT, Math.floor((limitBytes - HEADER_SIZE) / 2) + 1));
}

/**
 * Cuts a normalized point list into pieces of at most maxPoints. Each piece starts at the last point of the
 * previous one, so drawing the pieces one after another leaves no gap.
 */
export function splitPoints(points: readonly Point[], maxPoints: number): Point[][] {
  if (maxPoints < 2) throw new RangeError("a piece needs at least two points to continue the line");
  if (points.length <= maxPoints) return [points.slice()];
  const pieces: Point[][] = [];
  for (let start = 0; start < points.length - 1; start += maxPoints - 1) {
    pieces.push(points.slice(start, start + maxPoints));
  }
  return pieces;
}

/** Packs a stroke packet. Coordinates are clamped and long jumps are split, see normalizePoints. */
export function packStroke(packet: StrokePacket): Uint8Array {
  const points = normalizePoints(packet.points);
  if (points.length === 0) throw new StrokeFormatError("a stroke needs at least one point");
  if (points.length > MAX_POINT_COUNT) throw new StrokeFormatError(`${points.length} points do not fit one packet`);
  if (packet.size < 1 || packet.size > 255 || !Number.isInteger(packet.size)) {
    throw new StrokeFormatError("brush size must be an integer 1..255");
  }

  const out = new Uint8Array(HEADER_SIZE + (points.length - 1) * 2);
  const view = new DataView(out.buffer);
  out[0] = STATUS_CODES.indexOf(packet.status) | (packet.eraser ? ERASER_BIT : 0);
  view.setUint16(1, packet.strokeId & 0xffff, true);
  view.setUint16(3, packet.seq & 0xffff, true);
  out[5] = packet.size;
  out[6] = packet.color.r;
  out[7] = packet.color.g;
  out[8] = packet.color.b;
  view.setUint16(9, points.length, true);
  view.setUint16(11, points[0].x, true);
  view.setUint16(13, points[0].y, true);
  for (let i = 1; i < points.length; i++) {
    view.setInt8(HEADER_SIZE + (i - 1) * 2, points[i].x - points[i - 1].x);
    view.setInt8(HEADER_SIZE + (i - 1) * 2 + 1, points[i].y - points[i - 1].y);
  }
  return out;
}

/**
 * Reads a stroke packet. The view honours byteOffset and byteLength: a datagram is often a window into a larger
 * buffer, and a DataView over the whole buffer would read the wrong bytes.
 */
export function unpackStroke(bytes: Uint8Array): StrokePacket {
  if (bytes.length < HEADER_SIZE) throw new StrokeFormatError(`${bytes.length} bytes is shorter than the header`);
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const flags = bytes[0];
  if ((flags & RESERVED_MASK) !== 0) throw new StrokeFormatError("reserved flag bits are set");
  const size = bytes[5];
  if (size === 0) throw new StrokeFormatError("brush size is zero");
  const count = view.getUint16(9, true);
  if (count === 0) throw new StrokeFormatError("a stroke has no points");
  if (bytes.length !== HEADER_SIZE + (count - 1) * 2) {
    throw new StrokeFormatError(`${count} points need ${HEADER_SIZE + (count - 1) * 2} bytes, got ${bytes.length}`);
  }

  const points: Point[] = [{ x: view.getUint16(11, true), y: view.getUint16(13, true) }];
  for (let i = 1; i < count; i++) {
    const prev = points[i - 1];
    points.push({
      x: clampCoordinate(prev.x + view.getInt8(HEADER_SIZE + (i - 1) * 2)),
      y: clampCoordinate(prev.y + view.getInt8(HEADER_SIZE + (i - 1) * 2 + 1)),
    });
  }
  return {
    status: STATUS_CODES[flags & 0x03],
    eraser: (flags & ERASER_BIT) !== 0,
    strokeId: view.getUint16(1, true),
    seq: view.getUint16(3, true),
    size,
    color: { r: bytes[6], g: bytes[7], b: bytes[8] },
    points,
  };
}

/** True when sequence number a is newer than b, with u16 wrap-around (serial number arithmetic). */
export function isNewerSeq(a: number, b: number): boolean {
  const diff = (a - b) & 0xffff;
  return diff !== 0 && diff < 0x8000;
}

export function parseHexColor(hex: string): Rgb {
  const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex.trim());
  if (!m) throw new StrokeFormatError(`not a colour: ${hex}`);
  return { r: parseInt(m[1], 16), g: parseInt(m[2], 16), b: parseInt(m[3], 16) };
}

export function toCssColor(c: Rgb): string {
  return `rgb(${c.r} ${c.g} ${c.b})`;
}
