import type { StagedLocalStroke } from "./board";
import type { PrepareCommitInput, PrepareCommitOutput } from "./engine";
import {
  DEFAULT_PACKET_LIMITS,
  PacketCounter,
  StrokeRecorder,
  type Brush,
  type PacketLimits,
} from "./recorder";
import type { Point, StrokePacket } from "./strokeCodec";
import { OutboundStrokeQueue, type CommitTransportPort, type StrokeOutcome } from "./strokeQueue";
import type { WetInkPort } from "./wetInk";

export type { StrokeOutcome } from "./strokeQueue";

/** Network role required by DrawingController. DrawSession satisfies it directly. */
export interface StrokeLink extends CommitTransportPort {
  sendDraft(packet: StrokePacket): void;
  onJoined(listener: (strokes: readonly Uint8Array[]) => void): () => void;
}

/** Backing board surface role required by DrawingController. HybridBoardSurface satisfies it directly. */
export interface ControllerBoardPort {
  stageLocalStroke(stroke: StagedLocalStroke): Promise<void>;
  removeLocalStroke(localId: number): void;
  prepareCommit(input: PrepareCommitInput): Promise<PrepareCommitOutput>;
}

const noopInk: WetInkPort = {
  beginStroke: () => {},
  extendStroke: () => {},
  holdForHandoff: () => {},
  releaseHandoff: () => {},
  clearActive: () => {},
};

/**
 * One player's pen.
 *
 * Drawing never blocks on network connectivity: strokes render immediately on the main-thread wet-ink overlay,
 * stream best-effort drafts whenever the session is ready, hand off seamlessly to the backing board on pen lift,
 * and queue in OutboundStrokeQueue until committed or reconciled on reconnect.
 */
export class DrawingController {
  private recorder: StrokeRecorder | null = null;
  private nextLocalId = 1;
  private readonly counter = new PacketCounter();
  private readonly queue: OutboundStrokeQueue;
  private readonly unsubscribeJoined: () => void;

  constructor(
    private readonly link: StrokeLink,
    private readonly surface: ControllerBoardPort,
    private readonly ink: WetInkPort = noopInk,
    maxPendingStrokes?: number,
  ) {
    this.queue = new OutboundStrokeQueue(link, surface, maxPendingStrokes);
    this.unsubscribeJoined = link.onJoined((strokes) => this.queue.reconcileAndFlush(strokes));
  }

  get isDrawing(): boolean {
    return this.recorder !== null;
  }

  get pendingCommitCount(): number {
    return this.queue.size;
  }

  /** Puts the pen down. Always succeeds unless a stroke is already in progress. */
  begin(point: Point, brush: Brush): boolean {
    if (this.recorder) return false;
    const limits: PacketLimits = this.link.packetLimits() ?? DEFAULT_PACKET_LIMITS;
    this.recorder = new StrokeRecorder(brush, this.counter, limits);
    const startPacket = this.recorder.start(point);
    this.ink.beginStroke(this.recorder.points[0], brush);
    if (this.link.isReady()) {
      this.link.sendDraft(startPacket);
    }
    return true;
  }

  extend(points: readonly Point[]): void {
    if (!this.recorder || points.length === 0) return;
    const prevLength = this.recorder.points.length;
    this.recorder.add(points);
    const added = this.recorder.points.slice(prevLength);
    if (added.length > 0) {
      this.ink.extendStroke(added);
    }
  }

  /** Sends the points collected since the last call when connected. Called on a timer while drawing. */
  flush(): void {
    if (!this.recorder || !this.link.isReady()) return;
    const liveLimits = this.link.packetLimits();
    if (liveLimits) this.recorder.useLimits(liveLimits);
    for (const packet of this.recorder.takeBatch()) {
      this.link.sendDraft(packet);
    }
  }

  /** Lifts the pen: hands the stroke off to the backing board without flicker and queues it for commit. */
  async end(): Promise<StrokeOutcome> {
    const recorder = this.recorder;
    if (!recorder) return { kind: "committed" };
    this.recorder = null;

    if (this.link.isReady()) {
      const liveLimits = this.link.packetLimits();
      if (liveLimits) recorder.useLimits(liveLimits);
      for (const packet of recorder.finishDrafts()) {
        this.link.sendDraft(packet);
      }
    }

    const localId = this.nextLocalId++;
    const points = recorder.points.slice();
    const brush = recorder.strokeBrush;
    const strokeId = recorder.id;
    const startSeq = this.counter.currentSeq;

    this.ink.holdForHandoff(localId);
    const staged = this.surface
      .stageLocalStroke({
        localId,
        strokeId,
        points,
        size: brush.size,
        color: brush.color,
        eraser: brush.eraser,
      })
      .finally(() => {
        this.ink.releaseHandoff(localId);
      });

    return this.queue.enqueue({
      localId,
      strokeId,
      startSeq,
      points,
      brush,
      staged,
    });
  }

  /** Cancels only the stroke currently under the pen without saving it. */
  abandon(): void {
    if (!this.recorder) return;
    this.recorder = null;
    this.ink.clearActive();
  }

  /** Clears in-progress and queued strokes on unmount while staying reusable across StrictMode remounts. */
  reset(): void {
    this.abandon();
    this.queue.reset();
  }

  /** Permanently releases session subscriptions. */
  dispose(): void {
    this.reset();
    this.unsubscribeJoined();
  }
}
