import { describe, expect, it } from "vitest";
import type { BoardCanvasContext, FrameScheduler } from "./engine";
import { WetInkLayer } from "./wetInk";

function setup() {
  const ops: string[] = [];
  const ctx: BoardCanvasContext = {
    lineWidth: 0,
    lineCap: "butt",
    lineJoin: "miter",
    strokeStyle: "",
    fillStyle: "",
    globalCompositeOperation: "source-over",
    clearRect: () => ops.push("clear"),
    drawImage: () => {},
    save: () => {},
    restore: () => {},
    beginPath: () => {},
    moveTo: () => {},
    lineTo: () => {},
    quadraticCurveTo: () => {},
    arc: () => {},
    stroke: () => ops.push(`stroke:${ctx.strokeStyle}:${ctx.globalCompositeOperation}`),
    fill: () => ops.push(`fill:${ctx.fillStyle}:${ctx.globalCompositeOperation}`),
  };

  let nextId = 1;
  const frames = new Map<number, () => void>();
  const scheduler: FrameScheduler = {
    request(cb) {
      const id = nextId++;
      frames.set(id, cb);
      return id;
    },
    cancel(id) {
      frames.delete(id);
    },
  };
  const stepFrame = () => {
    const fns = [...frames.values()];
    frames.clear();
    for (const fn of fns) fn();
  };

  const ink = new WetInkLayer(scheduler);
  ink.attach(ctx);
  ops.length = 0;
  return { ink, ops, stepFrame };
}

describe("WetInkLayer", () => {
  it("renders the active stroke on main and keeps it visible during handoff until released", () => {
    const { ink, ops, stepFrame } = setup();
    ink.beginStroke({ x: 5, y: 5 }, { size: 8, color: { r: 10, g: 20, b: 30 }, eraser: false });
    ink.extendStroke([{ x: 25, y: 25 }]);
    stepFrame();
    expect(ops).toEqual(["clear", "stroke:rgb(10 20 30):source-over"]);

    ops.length = 0;
    ink.holdForHandoff(1);
    // While holding for handoff, starting a second stroke paints BOTH the held stroke and the new active stroke!
    ink.beginStroke({ x: 50, y: 50 }, { size: 4, color: { r: 0, g: 0, b: 0 }, eraser: true });
    ink.extendStroke([{ x: 60, y: 60 }]);
    stepFrame();
    expect(ops).toEqual([
      "clear",
      "stroke:rgb(10 20 30):source-over",
      "stroke:rgb(255 255 255):source-over",
    ]);

    ops.length = 0;
    ink.releaseHandoff(1);
    stepFrame();
    // Only the active eraser preview remains on the overlay.
    expect(ops).toEqual(["clear", "stroke:rgb(255 255 255):source-over"]);
  });
});
