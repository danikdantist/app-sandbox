import {
  createTaskRunner,
  TaskRunnerDisposedError,
  type TaskRunner,
  type WorkerPort,
} from "@/lib/worker/taskRunner";
import type { SnapshotData, StagedLocalStroke } from "./board";
import DrawWorker from "./draw.worker?worker";
import {
  BoardEngine,
  type BoardCanvasContext,
  type BoardEngineRequest,
  type BoardEngineResponse,
  type CanvasLayer,
  type CommittedEntry,
  type FrameScheduler,
  type PrepareCommitInput,
  type PrepareCommitOutput,
} from "./engine";

/**
 * Port hiding where and how the shared board is rendered and how strokes are encoded.
 * Callers never touch Worker, OffscreenCanvas, or postMessage directly.
 */
export interface BoardSurface {
  /** Binds the backing board `<canvas>` element once ready, choosing OffscreenCanvas or main 2D context. */
  attachCanvas(canvas: HTMLCanvasElement, signal?: AbortSignal): Promise<void>;
  /** Replaces the committed board picture with a server snapshot. */
  applySnapshot(snapshot: SnapshotData): Promise<void>;
  /** Queues a relayed draft packet for the next animation-frame batch. */
  applyRelayedDraft(payload: Uint8Array): void;
  /** Queues a committed stroke event for the next animation-frame batch. */
  applyCommitted(playerId: number, stroke: Uint8Array): void;
  /** Stages a finished local stroke and resolves only once painted onto the backing board canvas. */
  stageLocalStroke(stroke: StagedLocalStroke): Promise<void>;
  /** Removes a local staged stroke (e.g. refused by server or reconciled with a snapshot). */
  removeLocalStroke(localId: number): void;
  /** Simplifies and packs a finished stroke into wire packets off the main thread when possible. */
  prepareCommit(input: PrepareCommitInput): Promise<PrepareCommitOutput>;
  /** Clears remote drafts and player identity after a disconnect while keeping local staged strokes. */
  disconnected(): void;
  /** Purges stale remote drafts. */
  purgeStaleDrafts(): void;
  /** Tears down the current worker or main-thread engine; safe to restart if remounted in StrictMode. */
  stop(): void;
}

export interface BoardSurfaceDeps {
  createWorker?: () => WorkerPort;
  canUseOffscreenWorker?: () => boolean;
  makeMainLayer?: (width: number, height: number) => CanvasLayer;
  scheduler?: FrameScheduler;
  bootTimeoutMs?: number;
}

function defaultCanUseOffscreenWorker(): boolean {
  return (
    typeof Worker !== "undefined" &&
    typeof OffscreenCanvas !== "undefined" &&
    typeof HTMLCanvasElement !== "undefined" &&
    typeof HTMLCanvasElement.prototype.transferControlToOffscreen === "function"
  );
}

function defaultMakeMainLayer(width: number, height: number): CanvasLayer {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("2D context unavailable on fallback canvas");
  return { source: canvas, ctx: ctx as unknown as BoardCanvasContext };
}

const defaultFrameScheduler: FrameScheduler = {
  request: (cb) =>
    typeof requestAnimationFrame === "function"
      ? requestAnimationFrame(cb)
      : (setTimeout(cb, 16) as unknown as number),
  cancel: (id) => {
    if (typeof cancelAnimationFrame === "function") cancelAnimationFrame(id);
    else clearTimeout(id);
  },
};

function collectStandaloneBuffers(chunks: readonly Uint8Array[]): Transferable[] {
  const seen = new Set<ArrayBuffer>();
  for (const chunk of chunks) {
    if (
      chunk.buffer instanceof ArrayBuffer &&
      chunk.byteOffset === 0 &&
      chunk.byteLength === chunk.buffer.byteLength
    ) {
      seen.add(chunk.buffer);
    }
  }
  return [...seen];
}

export class HybridBoardSurface implements BoardSurface {
  private runner: TaskRunner<BoardEngineRequest, BoardEngineResponse> | null = null;
  private mainEngine: BoardEngine | null = null;
  private attachedCanvas: HTMLCanvasElement | null = null;

  private pendingRelayed: Uint8Array[] = [];
  private pendingCommitted: CommittedEntry[] = [];
  private pendingRemoveLocal: number[] = [];
  private batchHandle: number | null = null;

  private readonly scheduler: FrameScheduler;
  private readonly canUseWorker: () => boolean;
  private readonly createWorker: () => WorkerPort;
  private readonly makeMainLayer: (width: number, height: number) => CanvasLayer;
  private readonly bootTimeoutMs?: number;

  constructor(deps: BoardSurfaceDeps = {}) {
    this.scheduler = deps.scheduler ?? defaultFrameScheduler;
    this.canUseWorker = deps.canUseOffscreenWorker ?? defaultCanUseOffscreenWorker;
    this.createWorker = deps.createWorker ?? (() => new DrawWorker());
    this.makeMainLayer = deps.makeMainLayer ?? defaultMakeMainLayer;
    this.bootTimeoutMs = deps.bootTimeoutMs;
  }

  async attachCanvas(canvas: HTMLCanvasElement, signal?: AbortSignal): Promise<void> {
    if (signal?.aborted || this.attachedCanvas === canvas) return;
    const runner = this.ensureRunner();
    let inWorker: boolean;
    try {
      inWorker = await runner.runsInWorker();
    } catch (error) {
      if (error instanceof TaskRunnerDisposedError || signal?.aborted) return;
      throw error;
    }
    if (signal?.aborted || this.runner !== runner || this.attachedCanvas === canvas) return;

    this.attachedCanvas = canvas;
    if (inWorker) {
      const offscreen = canvas.transferControlToOffscreen();
      try {
        await runner.run({ type: "attachOffscreen", canvas: offscreen }, [offscreen]);
      } catch (error) {
        if (error instanceof TaskRunnerDisposedError || signal?.aborted) return;
        throw error;
      }
    } else {
      const ctx = canvas.getContext("2d");
      if (!ctx) throw new Error("2D context unavailable on board canvas");
      this.mainEngine?.attachDisplay(ctx as unknown as BoardCanvasContext);
    }
    this.notePaintPlace(inWorker);
  }

  async applySnapshot(snapshot: SnapshotData): Promise<void> {
    // Discard queued pre-snapshot network packets: the snapshot supersedes them.
    this.pendingRelayed = [];
    this.pendingCommitted = [];
    const runner = this.ensureRunner();
    await runner.run({
      type: "applySnapshot",
      playerId: snapshot.playerId,
      online: snapshot.online,
      strokes: snapshot.strokes,
    });
  }

  applyRelayedDraft(payload: Uint8Array): void {
    this.pendingRelayed.push(payload);
    this.scheduleBatchFlush();
  }

  applyCommitted(playerId: number, stroke: Uint8Array): void {
    this.pendingCommitted.push({ playerId, stroke });
    this.scheduleBatchFlush();
  }

  async stageLocalStroke(stroke: StagedLocalStroke): Promise<void> {
    this.flushBatchNow();
    await this.ensureRunner().run({ type: "stageLocalStroke", stroke });
  }

  removeLocalStroke(localId: number): void {
    this.pendingRemoveLocal.push(localId);
    this.scheduleBatchFlush();
  }

  async prepareCommit(input: PrepareCommitInput): Promise<PrepareCommitOutput> {
    const res = await this.ensureRunner().run({ type: "prepareCommit", input });
    if (res.type !== "preparedCommit") {
      throw new Error("Unexpected response for prepareCommit");
    }
    return { packets: res.packets, nextSeq: res.nextSeq };
  }

  disconnected(): void {
    this.pendingRelayed = [];
    this.pendingCommitted = [];
    this.flushBatchNow();
    void this.ensureRunner().run({ type: "disconnected" }).catch(() => {});
  }

  purgeStaleDrafts(): void {
    void this.ensureRunner().run({ type: "purgeStaleDrafts" }).catch(() => {});
  }

  /** Flushes any queued network packets immediately (used by tests and before staging local strokes). */
  flushBatchNow(): void {
    if (this.batchHandle !== null) {
      this.scheduler.cancel(this.batchHandle);
      this.batchHandle = null;
    }
    if (
      this.pendingRelayed.length === 0 &&
      this.pendingCommitted.length === 0 &&
      this.pendingRemoveLocal.length === 0
    ) {
      return;
    }

    const relayedDrafts = this.pendingRelayed;
    const committed = this.pendingCommitted;
    const removeLocalIds = this.pendingRemoveLocal;
    this.pendingRelayed = [];
    this.pendingCommitted = [];
    this.pendingRemoveLocal = [];

    const transfers = collectStandaloneBuffers(relayedDrafts);
    void this.ensureRunner()
      .run({ type: "ingestBatch", batch: { relayedDrafts, committed, removeLocalIds } }, transfers)
      .catch(() => {});
  }

  stop(): void {
    if (this.batchHandle !== null) {
      this.scheduler.cancel(this.batchHandle);
      this.batchHandle = null;
    }
    this.pendingRelayed = [];
    this.pendingCommitted = [];
    this.pendingRemoveLocal = [];
    this.attachedCanvas = null;
    this.mainEngine = null;
    const runner = this.runner;
    this.runner = null;
    runner?.dispose();
  }

  /** Dev server only: one line naming where the shared board paints, after the canvas is bound. */
  private notePaintPlace(inWorker: boolean): void {
    if (import.meta.env.DEV && import.meta.env.MODE !== "test") {
      console.info(
        inWorker
          ? "[draw] worker is on; the shared board paints in the worker"
          : "[draw] the shared board paints on the main thread",
      );
    }
  }

  private scheduleBatchFlush(): void {
    if (this.batchHandle !== null) return;
    this.batchHandle = this.scheduler.request(() => {
      this.batchHandle = null;
      this.flushBatchNow();
    });
  }

  private ensureRunner(): TaskRunner<BoardEngineRequest, BoardEngineResponse> {
    if (this.runner) return this.runner;
    this.runner = createTaskRunner<BoardEngineRequest, BoardEngineResponse>({
      canUseWorker: this.canUseWorker,
      createWorker: this.createWorker,
      bootTimeoutMs: this.bootTimeoutMs,
      createMainEndpoint: () => {
        const engine = new BoardEngine(this.makeMainLayer, this.scheduler);
        this.mainEngine = engine;
        return engine;
      },
    });
    return this.runner;
  }
}
