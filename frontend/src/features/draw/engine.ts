import { BoardModel, type StagedLocalStroke } from "./board";
import { BOARD_HEIGHT, BOARD_WIDTH } from "./constants";
import { COMMIT_ENVELOPE_RESERVE, type Brush, type PacketLimits } from "./recorder";
import { renderSmoothStroke, type StrokeContext } from "./renderStroke";
import { simplifyPath } from "./simplifyPath";
import {
  maxPointsFor,
  normalizePoints,
  packStroke,
  splitPoints,
  type Point,
} from "./strokeCodec";

/** Common 2D context operations supported by both HTMLCanvasElement and OffscreenCanvas. */
export interface BoardCanvasContext extends StrokeContext {
  clearRect(x: number, y: number, w: number, h: number): void;
  drawImage(image: CanvasImageSource, dx: number, dy: number): void;
}

/** Backing bitmap layer used for `committed` and `scratch` buffers. */
export interface CanvasLayer {
  readonly source: CanvasImageSource;
  readonly ctx: BoardCanvasContext;
}

export type CanvasLayerFactory = (width: number, height: number) => CanvasLayer;

export interface FrameScheduler {
  request(callback: () => void): number;
  cancel(handle: number): void;
}

export interface CommittedEntry {
  playerId: number;
  stroke: Uint8Array;
}

export interface IngestBatchInput {
  relayedDrafts: Uint8Array[];
  committed: CommittedEntry[];
  removeLocalIds: number[];
}

export interface PrepareCommitInput {
  localId: number;
  strokeId: number;
  startSeq: number;
  points: Point[];
  brush: Brush;
  limits: PacketLimits;
  epsilon?: number;
}

export interface PrepareCommitOutput {
  packets: Uint8Array[];
  nextSeq: number;
}

/** Requests handled by BoardEngine, identical whether invoked inside draw.worker.ts or on main. */
export type BoardEngineRequest =
  | { type: "attachOffscreen"; canvas: OffscreenCanvas }
  | { type: "applySnapshot"; playerId: number; online: number; strokes: Uint8Array[] }
  | { type: "ingestBatch"; batch: IngestBatchInput }
  | { type: "stageLocalStroke"; stroke: StagedLocalStroke }
  | { type: "removeLocalStroke"; localId: number }
  | { type: "prepareCommit"; input: PrepareCommitInput }
  | { type: "purgeStaleDrafts" }
  | { type: "disconnected" };

export type BoardEngineResponse =
  | { type: "ack" }
  | { type: "preparedCommit"; packets: Uint8Array[]; nextSeq: number };

const defaultScheduler: FrameScheduler = {
  request: (cb) => requestAnimationFrame(cb),
  cancel: (id) => cancelAnimationFrame(id),
};

/** Encodes a finished stroke into one or more full packets (Douglas-Peucker simplification + reliable splitting). */
export function encodeCommitPackets(input: PrepareCommitInput): PrepareCommitOutput {
  const simplified = normalizePoints(simplifyPath(input.points, input.epsilon ?? 2));
  const reliableBudget = input.limits.maxInboundReliable - COMMIT_ENVELOPE_RESERVE;
  const pieces = splitPoints(simplified, Math.max(2, maxPointsFor(reliableBudget)));
  let seq = input.startSeq;
  const packets = pieces.map((points) => {
    seq = (seq + 1) & 0xffff;
    return packStroke({
      status: "full",
      eraser: input.brush.eraser,
      strokeId: input.strokeId,
      seq,
      size: input.brush.size,
      color: input.brush.color,
      points,
    });
  });
  return { packets, nextSeq: seq };
}

/**
 * DOM-independent shared board renderer and stroke encoder.
 * Runs inside draw.worker.ts with OffscreenCanvas or on the main thread when workers are unavailable.
 */
export class BoardEngine {
  private readonly model: BoardModel;
  private readonly committed: CanvasLayer;
  private readonly scratch: CanvasLayer;
  private display: BoardCanvasContext | null = null;
  private dirty = true;
  private frameHandle: number | null = null;
  private readonly afterPaintWaiters: Array<() => void> = [];
  private readonly unsubscribe: () => void;
  private disposed = false;

  constructor(
    makeLayer: CanvasLayerFactory,
    private readonly scheduler: FrameScheduler = defaultScheduler,
    now: () => number = () => performance.now(),
  ) {
    this.model = new BoardModel(now);
    this.committed = makeLayer(BOARD_WIDTH, BOARD_HEIGHT);
    this.scratch = makeLayer(BOARD_WIDTH, BOARD_HEIGHT);

    this.unsubscribe = this.model.subscribe({
      onReset: (strokes) => {
        this.committed.ctx.clearRect(0, 0, BOARD_WIDTH, BOARD_HEIGHT);
        for (const s of strokes) renderSmoothStroke(this.committed.ctx, s.points, s);
        this.markDirty();
      },
      onCommitted: (stroke) => {
        renderSmoothStroke(this.committed.ctx, stroke.points, stroke);
        this.markDirty();
      },
      onChange: () => {
        this.markDirty();
      },
    });
  }

  /** Connects the visible 2D context (either from OffscreenCanvas in worker or HTMLCanvasElement on main). */
  attachDisplay(ctx: BoardCanvasContext): void {
    this.display = ctx;
    this.dirty = true;
    this.paintNow();
  }

  async handle(request: BoardEngineRequest): Promise<BoardEngineResponse> {
    switch (request.type) {
      case "attachOffscreen": {
        const ctx = request.canvas.getContext("2d");
        if (!ctx) throw new Error("2D context unavailable on OffscreenCanvas");
        this.attachDisplay(ctx as unknown as BoardCanvasContext);
        return { type: "ack" };
      }
      case "applySnapshot": {
        this.model.applySnapshot({
          playerId: request.playerId,
          online: request.online,
          strokes: request.strokes,
        });
        this.paintNow();
        return { type: "ack" };
      }
      case "ingestBatch": {
        const { relayedDrafts, committed, removeLocalIds } = request.batch;
        for (const payload of relayedDrafts) this.model.applyRelayedDraft(payload);
        for (const entry of committed) this.model.applyCommitted(entry.playerId, entry.stroke);
        for (const localId of removeLocalIds) this.model.removeLocalStroke(localId);
        return { type: "ack" };
      }
      case "stageLocalStroke": {
        this.model.stageLocalStroke(request.stroke);
        // Resolve only once the staged stroke is actually painted on the backing board canvas,
        // so the main-thread wet-ink overlay can clear its copy with zero single-frame flicker.
        await this.waitForNextPaint();
        return { type: "ack" };
      }
      case "removeLocalStroke": {
        this.model.removeLocalStroke(request.localId);
        return { type: "ack" };
      }
      case "prepareCommit": {
        const { packets, nextSeq } = encodeCommitPackets(request.input);
        this.model.setLocalStrokePieces(request.input.localId, packets.length);
        return { type: "preparedCommit", packets, nextSeq };
      }
      case "purgeStaleDrafts": {
        this.model.purgeStaleDrafts();
        return { type: "ack" };
      }
      case "disconnected": {
        this.model.disconnected();
        return { type: "ack" };
      }
    }
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    if (this.frameHandle !== null) {
      this.scheduler.cancel(this.frameHandle);
      this.frameHandle = null;
    }
    this.unsubscribe();
    this.flushWaiters();
  }

  private markDirty(): void {
    this.dirty = true;
    this.scheduleFrame();
  }

  private scheduleFrame(): void {
    if (this.disposed || !this.display || this.frameHandle !== null) return;
    this.frameHandle = this.scheduler.request(() => {
      this.frameHandle = null;
      this.paintNow();
    });
  }

  private waitForNextPaint(): Promise<void> {
    if (this.disposed || !this.display) return Promise.resolve();
    this.scheduleFrame();
    return new Promise<void>((resolve) => {
      this.afterPaintWaiters.push(resolve);
    });
  }

  paintNow(): void {
    if (this.disposed || !this.display) {
      this.flushWaiters();
      return;
    }
    if (!this.dirty) {
      this.flushWaiters();
      return;
    }
    this.dirty = false;

    this.display.clearRect(0, 0, BOARD_WIDTH, BOARD_HEIGHT);
    const overlays = this.model.overlayStrokes();
    if (overlays.length === 0) {
      this.display.drawImage(this.committed.source, 0, 0);
      this.flushWaiters();
      return;
    }

    this.scratch.ctx.clearRect(0, 0, BOARD_WIDTH, BOARD_HEIGHT);
    this.scratch.ctx.drawImage(this.committed.source, 0, 0);
    for (const s of overlays) {
      renderSmoothStroke(this.scratch.ctx, s.points, s, s.cachedPath);
    }
    this.display.drawImage(this.scratch.source, 0, 0);
    this.flushWaiters();
  }

  private flushWaiters(): void {
    if (this.afterPaintWaiters.length === 0) return;
    const waiters = this.afterPaintWaiters.splice(0, this.afterPaintWaiters.length);
    for (const resolve of waiters) resolve();
  }
}
