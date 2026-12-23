import { describe, expect, it } from "vitest";
import { BoardEngine, type BoardCanvasContext, type CanvasLayer, type FrameScheduler } from "./engine";
import { packStroke, unpackStroke } from "./strokeCodec";
import { packet } from "./testkit";

function makeFakeContext(label: string) {
  const ops: string[] = [];
  const ctx: BoardCanvasContext = {
    lineWidth: 0,
    lineCap: "butt",
    lineJoin: "miter",
    strokeStyle: "",
    fillStyle: "",
    globalCompositeOperation: "source-over",
    clearRect: () => ops.push(`${label}:clear`),
    drawImage: (source) => ops.push(`${label}:draw(${(source as unknown as { name: string }).name})`),
    save: () => {},
    restore: () => {},
    beginPath: () => {},
    moveTo: () => {},
    lineTo: () => {},
    quadraticCurveTo: () => {},
    arc: () => {},
    stroke: () => ops.push(`${label}:stroke(${ctx.globalCompositeOperation})`),
    fill: () => ops.push(`${label}:fill(${ctx.globalCompositeOperation})`),
  };
  return { ctx, ops, source: { name: label } as unknown as CanvasImageSource };
}

function makeManualScheduler() {
  let nextId = 1;
  const callbacks = new Map<number, () => void>();
  const scheduler: FrameScheduler = {
    request(cb) {
      const id = nextId++;
      callbacks.set(id, cb);
      return id;
    },
    cancel(id) {
      callbacks.delete(id);
    },
  };
  const stepFrame = () => {
    const entries = [...callbacks.entries()];
    callbacks.clear();
    for (const [, cb] of entries) cb();
  };
  return { scheduler, stepFrame, pendingFrames: () => callbacks.size };
}

function setup() {
  const layers: ReturnType<typeof makeFakeContext>[] = [];
  const names = ["committed", "scratch"];
  const makeLayer = (): CanvasLayer => {
    const layer = makeFakeContext(names[layers.length] ?? `layer-${layers.length}`);
    layers.push(layer);
    return { source: layer.source, ctx: layer.ctx };
  };
  const display = makeFakeContext("display");
  const { scheduler, stepFrame, pendingFrames } = makeManualScheduler();
  const engine = new BoardEngine(makeLayer, scheduler, () => 0);
  engine.attachDisplay(display.ctx);
  display.ops.length = 0; // ignore initial blank paint
  return {
    engine,
    display,
    committed: layers[0],
    scratch: layers[1],
    stepFrame,
    pendingFrames,
  };
}

describe("BoardEngine", () => {
  it("resolves stageLocalStroke only after the frame containing the stroke is painted", async () => {
    const { engine, display, scratch, stepFrame } = setup();

    let resolved = false;
    const promise = engine
      .handle({
        type: "stageLocalStroke",
        stroke: {
          localId: 1,
          strokeId: 1,
          points: [{ x: 10, y: 10 }, { x: 30, y: 30 }],
          size: 8,
          color: { r: 0, g: 0, b: 0 },
          eraser: false,
        },
      })
      .then(() => {
        resolved = true;
      });

    await Promise.resolve();
    expect(resolved).toBe(false);
    expect(display.ops).toEqual([]);

    stepFrame();
    await promise;
    expect(resolved).toBe(true);
    expect(scratch.ops).toContain("scratch:stroke(source-over)");
    expect(display.ops).toContain("display:draw(scratch)");
  });

  it("bakes snapshots and committed batches into the committed layer while preserving pending local strokes", async () => {
    const { engine, display, committed, scratch, stepFrame } = setup();

    const staged = engine.handle({
      type: "stageLocalStroke",
      stroke: {
        localId: 9,
        strokeId: 9,
        points: [{ x: 5, y: 5 }, { x: 15, y: 15 }],
        size: 6,
        color: { r: 1, g: 2, b: 3 },
        eraser: false,
      },
    });
    stepFrame();
    await staged;
    display.ops.length = 0;
    scratch.ops.length = 0;

    await engine.handle({
      type: "applySnapshot",
      playerId: 3,
      online: 2,
      strokes: [packStroke(packet({ status: "full", strokeId: 1 }))],
    });
    expect(committed.ops).toContain("committed:stroke(source-over)");
    // Staged local stroke is still composited through scratch over the new snapshot!
    expect(display.ops).toContain("display:draw(scratch)");

    display.ops.length = 0;
    await engine.handle({
      type: "ingestBatch",
      batch: {
        relayedDrafts: [],
        committed: [{ playerId: 3, stroke: packStroke(packet({ status: "full", strokeId: 9 })) }],
        removeLocalIds: [],
      },
    });
    stepFrame();
    // Once player 3's stroke 9 is committed, overlays are empty so committed is drawn directly!
    expect(display.ops).toContain("display:draw(committed)");
  });

  it("simplifies and packs commit packets inside prepareCommit", async () => {
    const { engine } = setup();
    const res = await engine.handle({
      type: "prepareCommit",
      input: {
        localId: 4,
        strokeId: 4,
        startSeq: 10,
        points: Array.from({ length: 50 }, (_, i) => ({ x: 10 + i * 2, y: 20 })),
        brush: { size: 7, color: { r: 9, g: 8, b: 7 }, eraser: false },
        limits: { maxFast: 1024, maxInboundReliable: 65536 },
      },
    });
    expect(res.type).toBe("preparedCommit");
    if (res.type === "preparedCommit") {
      expect(res.packets).toHaveLength(1);
      const unpacked = unpackStroke(res.packets[0]);
      expect(unpacked.status).toBe("full");
      expect(unpacked.points).toEqual([{ x: 10, y: 20 }, { x: 108, y: 20 }]);
    }
  });
});
