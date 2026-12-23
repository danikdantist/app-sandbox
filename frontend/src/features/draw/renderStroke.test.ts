import { describe, expect, it } from "vitest";
import {
  CachedStrokeGeometry,
  renderOverlayStroke,
  renderSmoothStroke,
  type Path2DLike,
  type StrokeContext,
} from "./renderStroke";

function recorder() {
  const calls: string[] = [];
  const ctx = {
    lineWidth: 0,
    lineCap: "butt",
    lineJoin: "miter",
    strokeStyle: "",
    fillStyle: "",
    globalCompositeOperation: "source-over",
    save: () => calls.push("save"),
    restore: () => calls.push("restore"),
    beginPath: () => calls.push("beginPath"),
    moveTo: (x: number, y: number) => calls.push(`moveTo ${x},${y}`),
    lineTo: (x: number, y: number) => calls.push(`lineTo ${x},${y}`),
    quadraticCurveTo: (cx: number, cy: number, x: number, y: number) => calls.push(`curve ${cx},${cy} ${x},${y}`),
    arc: (x: number, y: number, r: number) => calls.push(`arc ${x},${y} r${r}`),
    stroke: (path?: unknown) => calls.push(path ? `strokePath ${ctx.globalCompositeOperation}` : `stroke ${ctx.globalCompositeOperation}`),
    fill: () => calls.push(`fill ${ctx.globalCompositeOperation}`),
  };
  return { ctx: ctx as unknown as StrokeContext & typeof ctx, calls };
}

class FakePath2D implements Path2DLike {
  readonly ops: string[];

  constructor(copy?: FakePath2D) {
    this.ops = copy ? [...copy.ops] : [];
  }

  moveTo(x: number, y: number): void {
    this.ops.push(`moveTo ${x},${y}`);
  }

  lineTo(x: number, y: number): void {
    this.ops.push(`lineTo ${x},${y}`);
  }

  quadraticCurveTo(cx: number, cy: number, x: number, y: number): void {
    this.ops.push(`curve ${cx},${cy} ${x},${y}`);
  }
}

const style = { size: 10, color: { r: 1, g: 2, b: 3 }, eraser: false };

describe("renderSmoothStroke", () => {
  it("draws curves through the midpoints with the points as control points", () => {
    const { ctx, calls } = recorder();
    renderSmoothStroke(ctx, [{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 10, y: 10 }, { x: 20, y: 10 }], style);
    expect(calls).toEqual([
      "save",
      "beginPath",
      "moveTo 0,0",
      "curve 10,0 10,5",
      "curve 10,10 15,10",
      "lineTo 20,10",
      "stroke source-over",
      "restore",
    ]);
    expect(ctx.lineWidth).toBe(10);
    expect(ctx.lineCap).toBe("round");
    expect(ctx.strokeStyle).toBe("rgb(1 2 3)");
  });

  it("draws a single point as a dot of the brush size", () => {
    const { ctx, calls } = recorder();
    renderSmoothStroke(ctx, [{ x: 4, y: 5 }], style);
    expect(calls).toContain("arc 4,5 r5");
    expect(calls).toContain("fill source-over");
  });

  it("draws two points as a line", () => {
    const { ctx, calls } = recorder();
    renderSmoothStroke(ctx, [{ x: 0, y: 0 }, { x: 5, y: 5 }], style);
    expect(calls).toEqual(["save", "beginPath", "moveTo 0,0", "lineTo 5,5", "stroke source-over", "restore"]);
  });

  it("erases with destination-out and does nothing for no points", () => {
    const eraser = recorder();
    renderSmoothStroke(eraser.ctx, [{ x: 0, y: 0 }, { x: 5, y: 5 }], { ...style, eraser: true });
    expect(eraser.calls).toContain("stroke destination-out");

    const none = recorder();
    renderSmoothStroke(none.ctx, [], style);
    expect(none.calls).toEqual([]);
  });

  it("paints an eraser preview on a transparent overlay using the board background colour", () => {
    const { ctx, calls } = recorder();
    renderOverlayStroke(ctx, [{ x: 0, y: 0 }, { x: 8, y: 8 }], { ...style, eraser: true }, { r: 255, g: 255, b: 255 });
    expect(calls).toContain("stroke source-over");
    expect(ctx.strokeStyle).toBe("rgb(255 255 255)");
  });
});

describe("CachedStrokeGeometry", () => {
  it("builds identical midpoint curves incrementally as points arrive", () => {
    const geo = new CachedStrokeGeometry<FakePath2D>((copy) => new FakePath2D(copy));
    const points = [{ x: 0, y: 0 }, { x: 10, y: 0 }];
    expect(geo.sync(points)?.ops).toEqual(["moveTo 0,0", "lineTo 10,0"]);

    points.push({ x: 10, y: 10 }, { x: 20, y: 10 });
    expect(geo.sync(points)?.ops).toEqual([
      "moveTo 0,0",
      "curve 10,0 10,5",
      "curve 10,10 15,10",
      "lineTo 20,10",
    ]);
  });
});
