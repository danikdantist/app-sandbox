import { describe, expect, it } from "vitest";
import {
  isNewerSeq,
  maxPointsFor,
  normalizePoints,
  packStroke,
  parseHexColor,
  splitPoints,
  StrokeFormatError,
  unpackStroke,
  type StrokePacket,
} from "./strokeCodec";

const base = (over: Partial<StrokePacket> = {}): StrokePacket => ({
  status: "move",
  eraser: false,
  strokeId: 513,
  seq: 65534,
  size: 12,
  color: { r: 1, g: 2, b: 3 },
  points: [
    { x: 100, y: 200 },
    { x: 103, y: 198 },
    { x: 110, y: 190 },
  ],
  ...over,
});

describe("strokeCodec", () => {
  it("round-trips every field, including the sequence number", () => {
    for (const status of ["start", "move", "end", "full"] as const) {
      for (const eraser of [false, true]) {
        const packet = base({ status, eraser });
        expect(unpackStroke(packStroke(packet))).toEqual(packet);
      }
    }
  });

  it("uses the layout the Go side reads", () => {
    const bytes = packStroke(base({ status: "full", eraser: true }));
    expect(bytes.length).toBe(15 + 2 * 2);
    expect(bytes[0]).toBe(3 | 4);
    expect([bytes[1], bytes[2]]).toEqual([513 & 0xff, 513 >> 8]);
    expect([bytes[3], bytes[4]]).toEqual([0xfe, 0xff]);
    expect(bytes[5]).toBe(12);
    expect([bytes[9], bytes[10]]).toEqual([3, 0]);
    expect(bytes.slice(15)).toEqual(new Uint8Array([3, 254, 7, 248]));
  });

  it("clamps coordinates into 0..65535 instead of wrapping them", () => {
    const out = unpackStroke(packStroke(base({ points: [{ x: -50, y: 70000 }, { x: 70000.4, y: -1 }] })));
    expect(out.points[0]).toEqual({ x: 0, y: 65535 });
    expect(out.points[out.points.length - 1]).toEqual({ x: 65535, y: 0 });
  });

  it("splits a jump above 127 into steps on the same line", () => {
    const points = normalizePoints([
      { x: 0, y: 0 },
      { x: 300, y: -200 },
    ].map((p) => ({ x: p.x + 1000, y: p.y + 1000 })));
    expect(points.length).toBeGreaterThan(2);
    for (let i = 1; i < points.length; i++) {
      expect(Math.abs(points[i].x - points[i - 1].x)).toBeLessThanOrEqual(127);
      expect(Math.abs(points[i].y - points[i - 1].y)).toBeLessThanOrEqual(127);
    }
    expect(points[0]).toEqual({ x: 1000, y: 1000 });
    expect(points[points.length - 1]).toEqual({ x: 1300, y: 800 });

    const decoded = unpackStroke(packStroke(base({ points: [{ x: 1000, y: 1000 }, { x: 1300, y: 800 }] })));
    expect(decoded.points).toEqual(points);
  });

  it("reads a packet that is a window into a larger buffer (byteOffset)", () => {
    const packet = base();
    const bytes = packStroke(packet);
    const big = new Uint8Array(bytes.length + 10);
    big.set(bytes, 7);
    expect(unpackStroke(big.subarray(7, 7 + bytes.length))).toEqual(packet);
  });

  it("refuses malformed packets", () => {
    const good = packStroke(base());
    expect(() => unpackStroke(good.slice(0, 10))).toThrow(StrokeFormatError);
    expect(() => unpackStroke(good.slice(0, good.length - 1))).toThrow(StrokeFormatError);
    const reserved = good.slice();
    reserved[0] |= 0x10;
    expect(() => unpackStroke(reserved)).toThrow(StrokeFormatError);
    const noSize = good.slice();
    noSize[5] = 0;
    expect(() => unpackStroke(noSize)).toThrow(StrokeFormatError);
    expect(() => packStroke(base({ points: [] }))).toThrow(StrokeFormatError);
    expect(() => packStroke(base({ size: 0 }))).toThrow(StrokeFormatError);
    expect(() => packStroke(base({ size: 256 }))).toThrow(StrokeFormatError);
  });

  it("computes how many points fit the fast limit", () => {
    expect(maxPointsFor(1024)).toBe(505);
    expect(15 + (maxPointsFor(1024) - 1) * 2).toBeLessThanOrEqual(1024);
    expect(maxPointsFor(15)).toBe(1);
  });

  it("splits points into overlapping pieces that stay within the limit", () => {
    const points = Array.from({ length: 25 }, (_, i) => ({ x: i, y: i }));
    const pieces = splitPoints(points, 10);
    expect(pieces.map((p) => p.length)).toEqual([10, 10, 7]);
    for (let i = 1; i < pieces.length; i++) {
      expect(pieces[i][0]).toEqual(pieces[i - 1][pieces[i - 1].length - 1]);
    }
    expect(splitPoints(points.slice(0, 5), 10)).toHaveLength(1);
    expect(() => splitPoints(points, 1)).toThrow(RangeError);
  });

  it("compares sequence numbers across the u16 wrap", () => {
    expect(isNewerSeq(5, 4)).toBe(true);
    expect(isNewerSeq(4, 5)).toBe(false);
    expect(isNewerSeq(5, 5)).toBe(false);
    expect(isNewerSeq(0, 65535)).toBe(true);
    expect(isNewerSeq(65535, 0)).toBe(false);
    expect(isNewerSeq(100, 40000)).toBe(true); // 100 is 25636 steps ahead of 40000 modulo 65536
  });

  it("parses hex colours", () => {
    expect(parseHexColor("#0a14ff")).toEqual({ r: 10, g: 20, b: 255 });
    expect(() => parseHexColor("red")).toThrow(StrokeFormatError);
  });
});
