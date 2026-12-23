import { describe, expect, it, vi } from "vitest";
import { exposeTaskHandler, type DedicatedWorkerScope, type WorkerPort } from "@/lib/worker/taskRunner";
import { HybridBoardSurface } from "./boardSurface";
import {
  BoardEngine,
  type BoardCanvasContext,
  type BoardEngineRequest,
  type BoardEngineResponse,
  type CanvasLayer,
  type FrameScheduler,
} from "./engine";
import { packStroke } from "./strokeCodec";
import { packet } from "./testkit";

function makeStubContext(): BoardCanvasContext {
  return {
    lineWidth: 0,
    lineCap: "butt",
    lineJoin: "miter",
    strokeStyle: "",
    fillStyle: "",
    globalCompositeOperation: "source-over",
    clearRect: () => {},
    drawImage: () => {},
    save: () => {},
    restore: () => {},
    beginPath: () => {},
    moveTo: () => {},
    lineTo: () => {},
    quadraticCurveTo: () => {},
    arc: () => {},
    stroke: () => {},
    fill: () => {},
  };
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
    const fns = [...callbacks.values()];
    callbacks.clear();
    for (const fn of fns) fn();
  };
  return { scheduler, stepFrame };
}

function makeInMemoryWorker(onRequest?: (req: BoardEngineRequest) => void) {
  const hostListeners = new Set<(e: MessageEvent) => void>();
  const workerListeners = new Set<(e: MessageEvent) => void>();

  const port: WorkerPort = {
    postMessage(msg) {
      queueMicrotask(() => {
        for (const l of [...workerListeners]) l({ data: msg } as MessageEvent);
      });
    },
    addEventListener(type: "message" | "error" | "messageerror", listener: ((e: MessageEvent) => void) | ((e: Event) => void)) {
      if (type === "message") hostListeners.add(listener as (e: MessageEvent) => void);
    },
    removeEventListener(type: "message" | "error" | "messageerror", listener: ((e: MessageEvent) => void) | ((e: Event) => void)) {
      if (type === "message") hostListeners.delete(listener as (e: MessageEvent) => void);
    },
    terminate() {},
  };

  const scope: DedicatedWorkerScope = {
    postMessage(msg) {
      queueMicrotask(() => {
        for (const l of [...hostListeners]) l({ data: msg } as MessageEvent);
      });
    },
    addEventListener(_type, listener) {
      workerListeners.add(listener);
    },
  };

  const makeLayer = (): CanvasLayer => ({
    source: {} as CanvasImageSource,
    ctx: makeStubContext(),
  });
  const workerScheduler: FrameScheduler = {
    request: (cb) => {
      queueMicrotask(cb);
      return 1;
    },
    cancel: () => {},
  };
  const engine = new BoardEngine(makeLayer, workerScheduler, () => 0);
  exposeTaskHandler<BoardEngineRequest, BoardEngineResponse>(
    {
      handle(req) {
        onRequest?.(req);
        return engine.handle(req);
      },
    },
    { scope },
  );

  return port;
}

describe("HybridBoardSurface", () => {
  it("transfers OffscreenCanvas to the worker only after worker boot succeeds", async () => {
    const requests: BoardEngineRequest["type"][] = [];
    const { scheduler } = makeManualScheduler();
    const offscreen = { getContext: () => makeStubContext() } as unknown as OffscreenCanvas;
    const transferControlToOffscreen = vi.fn(() => offscreen);
    const getContext = vi.fn(() => makeStubContext());
    const canvas = { transferControlToOffscreen, getContext } as unknown as HTMLCanvasElement;

    const surface = new HybridBoardSurface({
      scheduler,
      canUseOffscreenWorker: () => true,
      createWorker: () => makeInMemoryWorker((req) => requests.push(req.type)),
    });

    await surface.attachCanvas(canvas);
    expect(transferControlToOffscreen).toHaveBeenCalledOnce();
    expect(getContext).not.toHaveBeenCalled();
    expect(requests).toEqual(["attachOffscreen"]);
  });

  it("never calls transferControlToOffscreen when worker startup fails and renders on main instead", async () => {
    const { scheduler } = makeManualScheduler();
    const transferControlToOffscreen = vi.fn();
    const getContext = vi.fn(() => makeStubContext());
    const canvas = { transferControlToOffscreen, getContext } as unknown as HTMLCanvasElement;

    const surface = new HybridBoardSurface({
      scheduler,
      canUseOffscreenWorker: () => true,
      createWorker: () => {
        throw new Error("Worker blocked");
      },
      makeMainLayer: () => ({ source: {} as CanvasImageSource, ctx: makeStubContext() }),
    });

    await surface.attachCanvas(canvas);
    expect(transferControlToOffscreen).not.toHaveBeenCalled();
    expect(getContext).toHaveBeenCalledWith("2d");
  });

  it("handles StrictMode abort before boot finishes so transferControlToOffscreen runs only once", async () => {
    const { scheduler } = makeManualScheduler();
    const offscreen = { getContext: () => makeStubContext() } as unknown as OffscreenCanvas;
    const transferControlToOffscreen = vi.fn(() => offscreen);
    const canvas = { transferControlToOffscreen, getContext: vi.fn() } as unknown as HTMLCanvasElement;

    const surface = new HybridBoardSurface({
      scheduler,
      canUseOffscreenWorker: () => true,
      createWorker: () => makeInMemoryWorker(),
    });

    const firstMount = new AbortController();
    const p1 = surface.attachCanvas(canvas, firstMount.signal);
    firstMount.abort();
    surface.stop();
    await p1;
    expect(transferControlToOffscreen).not.toHaveBeenCalled();

    const secondMount = new AbortController();
    await surface.attachCanvas(canvas, secondMount.signal);
    expect(transferControlToOffscreen).toHaveBeenCalledOnce();
  });

  it("coalesces bursts of relayed drafts and committed strokes into one ingestBatch per frame", async () => {
    const receivedBatches: number[] = [];
    const { scheduler, stepFrame } = makeManualScheduler();
    const surface = new HybridBoardSurface({
      scheduler,
      canUseOffscreenWorker: () => true,
      createWorker: () =>
        makeInMemoryWorker((req) => {
          if (req.type === "ingestBatch") {
            receivedBatches.push(req.batch.relayedDrafts.length + req.batch.committed.length);
          }
        }),
    });

    const rawDraft = new Uint8Array([2, 0, ...packStroke(packet())]);
    const rawCommit = packStroke(packet({ status: "full" }));
    for (let i = 0; i < 80; i++) surface.applyRelayedDraft(rawDraft);
    for (let i = 0; i < 5; i++) surface.applyCommitted(2, rawCommit);

    expect(receivedBatches).toEqual([]);
    stepFrame();
    await new Promise((r) => setTimeout(r, 0));
    expect(receivedBatches).toEqual([85]);
  });
});
