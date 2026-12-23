import { describe, expect, it } from "vitest";
import { PacketCounter, StrokeRecorder } from "./recorder";
import { isNewerSeq, packStroke, unpackStroke } from "./strokeCodec";

const limits = { maxFast: 1024, maxInboundReliable: 65536 };
const brush = { size: 9, color: { r: 1, g: 2, b: 3 }, eraser: false };

const line = (n: number, y = 0) => Array.from({ length: n }, (_, i) => ({ x: 100 + i * 3, y: 100 + y }));

describe("StrokeRecorder", () => {
  it("starts with one point and sends the rest in batches that continue the line", () => {
    const r = new StrokeRecorder(brush, new PacketCounter(), limits);
    const start = r.start({ x: 100, y: 100 });
    expect(start.status).toBe("start");
    r.add([{ x: 103, y: 100 }, { x: 106, y: 100 }]);
    const [move] = r.takeBatch();
    expect(move.status).toBe("move");
    expect(move.points[0]).toEqual({ x: 100, y: 100 });
    expect(move.points.at(-1)).toEqual({ x: 106, y: 100 });
    expect(r.takeBatch()).toEqual([]);
    r.add([{ x: 109, y: 100 }]);
    expect(r.takeBatch()[0].points[0]).toEqual({ x: 106, y: 100 });
  });

  it("numbers every packet with a growing sequence and keeps one stroke id", () => {
    const r = new StrokeRecorder(brush, new PacketCounter(), limits);
    const packets = [r.start({ x: 0, y: 0 })];
    r.add([{ x: 5, y: 5 }]);
    packets.push(...r.takeBatch());
    r.add([{ x: 9, y: 9 }]);
    const done = r.finish();
    packets.push(...done.drafts, ...done.commit);
    expect(new Set(packets.map((p) => p.strokeId)).size).toBe(1);
    for (let i = 1; i < packets.length; i++) expect(isNewerSeq(packets[i].seq, packets[i - 1].seq)).toBe(true);
  });

  it("gives every stroke its own id", () => {
    const counter = new PacketCounter();
    const a = new StrokeRecorder(brush, counter, limits);
    const b = new StrokeRecorder(brush, counter, limits);
    expect(a.id).not.toBe(b.id);
  });

  it("ends with an end packet even when nothing is pending", () => {
    const r = new StrokeRecorder(brush, new PacketCounter(), limits);
    r.start({ x: 5, y: 5 });
    const { drafts } = r.finish();
    expect(drafts).toHaveLength(1);
    expect(drafts[0].status).toBe("end");
    expect(drafts[0].points).toEqual([{ x: 5, y: 5 }]);
  });

  it("keeps every draft packet inside the fast limit and the overall line unbroken", () => {
    const small = { maxFast: 64, maxInboundReliable: 65536 };
    const r = new StrokeRecorder(brush, new PacketCounter(), small);
    r.start({ x: 100, y: 100 });
    r.add(line(200).slice(1));
    const { drafts } = r.finish();
    expect(drafts.length).toBeGreaterThan(1);
    for (const p of drafts) expect(packStroke(p).length).toBeLessThanOrEqual(64);
    for (let i = 1; i < drafts.length; i++) {
      expect(drafts[i].points[0]).toEqual(drafts[i - 1].points.at(-1));
    }
    expect(drafts.at(-1)?.status).toBe("end");
    expect(drafts.slice(0, -1).every((p) => p.status === "move")).toBe(true);
  });

  it("splits a jump into steps the format can carry", () => {
    const r = new StrokeRecorder(brush, new PacketCounter(), limits);
    r.start({ x: 0, y: 0 });
    r.add([{ x: 1000, y: 0 }]);
    const { drafts } = r.finish();
    for (const p of drafts) expect(() => unpackStroke(packStroke(p))).not.toThrow();
  });

  it("commits a simplified stroke: a straight line shrinks to its two ends", () => {
    const r = new StrokeRecorder(brush, new PacketCounter(), limits);
    r.start({ x: 100, y: 100 });
    r.add(line(100).slice(1));
    const { commit } = r.finish();
    expect(commit).toHaveLength(1);
    expect(commit[0].status).toBe("full");
    expect(commit[0].points.length).toBeLessThan(10);
    expect(commit[0].points[0]).toEqual({ x: 100, y: 100 });
    expect(commit[0].points.at(-1)).toEqual({ x: 100 + 99 * 3, y: 100 });
  });

  it("cuts a commit into pieces that fit the reliable limit and continue each other", () => {
    const tight = { maxFast: 1024, maxInboundReliable: 256 + 15 + 2 * 20 };
    const r = new StrokeRecorder(brush, new PacketCounter(), tight);
    r.start({ x: 1000, y: 1000 });
    // A zigzag that simplification keeps.
    r.add(Array.from({ length: 200 }, (_, i) => ({ x: 1000 + (i + 1) * 10, y: 1000 + (i % 2 === 0 ? 40 : 0) })));
    const { commit } = r.finish();
    expect(commit.length).toBeGreaterThan(1);
    for (const p of commit) expect(packStroke(p).length).toBeLessThanOrEqual(15 + 2 * 20);
    for (let i = 1; i < commit.length; i++) expect(commit[i].points[0]).toEqual(commit[i - 1].points.at(-1));
  });

  it("carries the brush into every packet", () => {
    const r = new StrokeRecorder({ size: 40, color: { r: 9, g: 8, b: 7 }, eraser: true }, new PacketCounter(), limits);
    const p = r.start({ x: 1, y: 1 });
    expect(p).toMatchObject({ size: 40, eraser: true, color: { r: 9, g: 8, b: 7 } });
  });

  it("wraps the u16 counters", () => {
    const counter = new PacketCounter();
    let last = 0;
    for (let i = 0; i < 65536; i++) last = counter.nextSeq();
    expect(last).toBe(0);
    expect(counter.nextSeq()).toBe(1);
  });
});
