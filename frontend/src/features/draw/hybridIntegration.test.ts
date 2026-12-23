import { describe, expect, it, vi } from "vitest";
import { create, createRegistry, fromBinary, toBinary, type Message } from "@bufbuild/protobuf";
import { anyPack } from "@bufbuild/protobuf/wkt";
import { RejectedEvtSchema } from "@dim/fast";
import { EnvelopeSchema } from "@dim/fast/gen/dim/fast/v1/fast_pb";
import { FakeFastTransport } from "@dim/fast/testing";
import {
  CommitStrokeCmdSchema,
  JoinCmdSchema,
  OnlineEvtSchema,
  SnapshotEvtSchema,
  StrokeCommittedEvtSchema,
} from "@/gen/sandbox/draw/v1/draw_pb";
import { exposeTaskHandler, type DedicatedWorkerScope, type WorkerPort } from "@/lib/worker/taskRunner";
import { HybridBoardSurface } from "./boardSurface";
import { DrawingController } from "./controller";
import {
  BoardEngine,
  type BoardCanvasContext,
  type BoardEngineRequest,
  type BoardEngineResponse,
  type CanvasLayer,
  type FrameScheduler,
} from "./engine";
import { DrawSession, type SessionStatus } from "./session";
import { unpackStroke } from "./strokeCodec";
import { WetInkLayer } from "./wetInk";

const registry = createRegistry(
  JoinCmdSchema,
  CommitStrokeCmdSchema,
  SnapshotEvtSchema,
  StrokeCommittedEvtSchema,
  OnlineEvtSchema,
  RejectedEvtSchema,
);

const brush = { size: 8, color: { r: 29, g: 78, b: 216 }, eraser: false };

function reply(transport: FakeFastTransport, inReplyTo: number, message: Message) {
  const schema = registry.getMessage(message.$typeName)!;
  transport.receiveReliable(
    toBinary(EnvelopeSchema, create(EnvelopeSchema, { inReplyTo, payload: anyPack(schema, message) })),
  );
}

function sentCommands(transport: FakeFastTransport) {
  return transport.sentReliable.map((raw) => {
    const env = fromBinary(EnvelopeSchema, raw);
    const unpacked = env.payload!;
    return { requestId: env.requestId, type: unpacked.typeUrl.split(".").pop()!, raw };
  });
}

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

const microtaskScheduler: FrameScheduler = {
  request(cb) {
    queueMicrotask(cb);
    return 1;
  },
  cancel() {},
};

function makeInMemoryDrawWorker(): WorkerPort {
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

  const makeLayer = (): CanvasLayer => ({ source: {} as CanvasImageSource, ctx: makeStubContext() });
  const engine = new BoardEngine(makeLayer, microtaskScheduler, () => 0);
  exposeTaskHandler<BoardEngineRequest, BoardEngineResponse>(engine, { scope });
  return port;
}

async function settleMicrotasks() {
  for (let i = 0; i < 6; i++) {
    await new Promise((r) => setTimeout(r, 0));
  }
}

function setupFullStack(workerWorks: boolean) {
  const transports: FakeFastTransport[] = [];
  const statuses: SessionStatus[] = [];
  const surface = new HybridBoardSurface({
    scheduler: microtaskScheduler,
    canUseOffscreenWorker: () => true,
    createWorker: () => {
      if (!workerWorks) throw new Error("Worker unavailable in test");
      return makeInMemoryDrawWorker();
    },
    makeMainLayer: () => ({ source: {} as CanvasImageSource, ctx: makeStubContext() }),
  });
  const ink = new WetInkLayer(microtaskScheduler);
  ink.attach(makeStubContext());

  const offscreen = { getContext: () => makeStubContext() } as unknown as OffscreenCanvas;
  const transferControlToOffscreen = vi.fn(() => offscreen);
  const getContext = vi.fn(() => makeStubContext());
  const boardCanvas = { transferControlToOffscreen, getContext } as unknown as HTMLCanvasElement;

  const session = new DrawSession({
    board: surface,
    onStatus: (s) => statuses.push(s),
    onCredentialsRenewed: () => () => {},
    connect: async () => {
      const t = new FakeFastTransport();
      transports.push(t);
      return t;
    },
  });
  const pen = new DrawingController(session, surface, ink);

  const answerJoin = async (playerId = 3) => {
    await settleMicrotasks();
    const t = transports.at(-1)!;
    const joinCmd = sentCommands(t).find((c) => c.type === "JoinCmd")!;
    reply(t, joinCmd.requestId, create(SnapshotEvtSchema, { playerId, online: 2, strokes: [] }));
    await settleMicrotasks();
    return t;
  };

  const answerAllCommits = async (t: FakeFastTransport, playerId = 3) => {
    await settleMicrotasks();
    for (const cmd of sentCommands(t).filter((c) => c.type === "CommitStrokeCmd")) {
      reply(
        t,
        cmd.requestId,
        create(StrokeCommittedEvtSchema, {
          playerId,
          stroke: new Uint8Array([3, 1, 0, 1, 0, 8, 29, 78, 216, 1, 0, 10, 0, 10, 0]),
        }),
      );
    }
    await settleMicrotasks();
  };

  return {
    surface,
    ink,
    session,
    pen,
    boardCanvas,
    transferControlToOffscreen,
    getContext,
    transports,
    statuses,
    answerJoin,
    answerAllCommits,
  };
}

describe("Hybrid draw stack integration", () => {
  it("draws while connecting, auto-commits on join, and survives transport switching mid-stroke (Worker mode)", async () => {
    const {
      surface,
      session,
      pen,
      boardCanvas,
      transferControlToOffscreen,
      answerJoin,
      answerAllCommits,
    } = setupFullStack(true);

    await surface.attachCanvas(boardCanvas);
    expect(transferControlToOffscreen).toHaveBeenCalledOnce();

    session.start();

    // Draw and finish stroke #1 BEFORE SnapshotEvt has arrived!
    expect(pen.begin({ x: 10, y: 10 }, brush)).toBe(true);
    pen.extend([{ x: 40, y: 40 }]);
    const firstOutcome = pen.end();

    // Also start stroke #2 BEFORE SnapshotEvt arrives and keep the pen down!
    expect(pen.begin({ x: 100, y: 100 }, brush)).toBe(true);
    pen.extend([{ x: 120, y: 100 }]);

    // Now the server answers JoinCmd with SnapshotEvt.
    const t1 = await answerJoin(5);
    await answerAllCommits(t1, 5);
    await expect(firstOutcome).resolves.toEqual({ kind: "committed" });

    // Stroke #2 (still held down!) now streams its buffered move draft on flush().
    pen.flush();
    expect(t1.sentFast).toHaveLength(1);
    expect(unpackStroke(t1.sentFast[0]).status).toBe("move");

    // Toggle WebTransport block WHILE stroke #2 is still in progress!
    session.setWebTransportBlocked(true);
    expect(pen.isDrawing).toBe(true);
    pen.extend([{ x: 160, y: 100 }]);
    const secondOutcome = pen.end();

    // Second transport joins -> stroke #2 commits automatically on the new transport!
    const t2 = await answerJoin(6);
    await answerAllCommits(t2, 6);
    await expect(secondOutcome).resolves.toEqual({ kind: "committed" });

    session.stop();
    surface.stop();
  });

  it("executes the exact same flow on the main thread when the worker cannot start", async () => {
    const {
      surface,
      session,
      pen,
      boardCanvas,
      transferControlToOffscreen,
      getContext,
      answerJoin,
      answerAllCommits,
    } = setupFullStack(false);

    await surface.attachCanvas(boardCanvas);
    expect(transferControlToOffscreen).not.toHaveBeenCalled();
    expect(getContext).toHaveBeenCalledWith("2d");

    session.start();
    expect(pen.begin({ x: 5, y: 5 }, brush)).toBe(true);
    pen.extend([{ x: 25, y: 25 }]);
    const outcome = pen.end();

    const t = await answerJoin(2);
    await answerAllCommits(t, 2);
    await expect(outcome).resolves.toEqual({ kind: "committed" });

    session.stop();
    surface.stop();
  });
});
