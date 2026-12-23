import {
  classifyFastCommandError,
  CommandOutbox,
  type CommandOutcome,
  type OutboxItem,
  type OutboxLink,
} from "@dim/fast";
import type { PrepareCommitInput, PrepareCommitOutput } from "./engine";
import type { Brush, PacketLimits } from "./recorder";
import type { Point } from "./strokeCodec";

export type StrokeOutcome =
  | { kind: "committed" }
  /** The server refused the stroke. `reason` is for the player. */
  | { kind: "rejected"; reason: string }
  /** No answer came (or the queue evicted/cleared an unconfirmed stroke). The stroke may still appear later. */
  | { kind: "unconfirmed" };

const REJECTION_TEXT: Record<string, string> = {
  stroke_too_large: "На доске не осталось места для такого штриха.",
  invalid_stroke: "Сервер не принял штрих.",
  not_joined: "Нет места за доской: переподключитесь.",
};

export function describeRejection(code: string, message: string): string {
  return REJECTION_TEXT[code] ?? (message || "Сервер отказал в штрихе.");
}

export interface CommitTransportPort {
  isReady(): boolean;
  packetLimits(): PacketLimits | null;
  commitRaw(packets: readonly Uint8Array[]): Promise<void>;
}

export interface CommitSurfacePort {
  prepareCommit(input: PrepareCommitInput): Promise<PrepareCommitOutput>;
  removeLocalStroke(localId: number): void;
}

export interface QueuedStrokeSubmission {
  localId: number;
  strokeId: number;
  startSeq: number;
  points: Point[];
  brush: Brush;
  /** Resolves once the stroke is staged on the backing board surface. */
  staged: Promise<void>;
}

function bytesEqual(a: Uint8Array, b: Uint8Array): boolean {
  if (a.byteLength !== b.byteLength) return false;
  for (let i = 0; i < a.byteLength; i++) {
    if (a[i] !== b[i]) return false;
  }
  return true;
}

function snapshotContainsAll(snapshotStrokes: readonly Uint8Array[], packets: readonly Uint8Array[]): boolean {
  if (packets.length === 0) return false;
  return packets.every((pkt) => {
    for (let i = snapshotStrokes.length - 1; i >= 0; i--) {
      if (bytesEqual(snapshotStrokes[i], pkt)) return true;
    }
    return false;
  });
}

function toStrokeOutcome(outcome: CommandOutcome): StrokeOutcome {
  if (outcome.kind === "rejected") {
    return { kind: "rejected", reason: describeRejection(outcome.code, outcome.message) };
  }
  return outcome;
}

/**
 * Domain command representing one finished stroke awaiting commit.
 * Hides stroke encoding, snapshot byte matching, and local board cleanup behind `OutboxItem`.
 */
class StrokeOutboxItem implements OutboxItem<readonly Uint8Array[], readonly Uint8Array[], PacketLimits> {
  private prepFailed = false;

  constructor(
    private readonly submission: QueuedStrokeSubmission,
    private readonly surface: CommitSurfacePort,
  ) {}

  readyToSend(): Promise<void> {
    return this.submission.staged;
  }

  async prepare(limits: PacketLimits): Promise<readonly Uint8Array[]> {
    try {
      const prepared = await this.surface.prepareCommit({
        localId: this.submission.localId,
        strokeId: this.submission.strokeId,
        startSeq: this.submission.startSeq,
        points: this.submission.points,
        brush: this.submission.brush,
        limits,
      });
      this.prepFailed = false;
      return prepared.packets;
    } catch (error) {
      this.prepFailed = true;
      throw error;
    }
  }

  needsReprepare(previous: PacketLimits, next: PacketLimits): boolean {
    return previous.maxInboundReliable !== next.maxInboundReliable;
  }

  isReflectedInSnapshot(snapshotStrokes: readonly Uint8Array[], packets: readonly Uint8Array[]): boolean {
    return snapshotContainsAll(snapshotStrokes, packets);
  }

  onSettled(resolution: CommandOutcome | { readonly kind: "evicted" }): void {
    // Keep staged only on a wire timeout (`unconfirmed` after prepare succeeded) so a late event can settle it.
    if (resolution.kind !== "unconfirmed" || this.prepFailed) {
      this.surface.removeLocalStroke(this.submission.localId);
    }
  }
}

/**
 * Draw-specific adapter binding the portable `CommandOutbox` from `@dim/fast`
 * to the shared board's stroke encoding, local staging, and player-facing rejection copy.
 */
export class OutboundStrokeQueue {
  private readonly outbox: CommandOutbox<readonly Uint8Array[], readonly Uint8Array[], PacketLimits>;

  constructor(
    transport: CommitTransportPort,
    private readonly surface: CommitSurfacePort,
    maxPending?: number,
  ) {
    const link: OutboxLink<readonly Uint8Array[], PacketLimits> = {
      readyContext: () => (transport.isReady() ? transport.packetLimits() : null),
      send: async (packets) => {
        try {
          await transport.commitRaw(packets);
          return { kind: "committed" };
        } catch (error) {
          return classifyFastCommandError(error, () => transport.isReady());
        }
      },
    };
    this.outbox = new CommandOutbox(link, { maxPending });
  }

  get size(): number {
    return this.outbox.size;
  }

  async enqueue(submission: QueuedStrokeSubmission): Promise<StrokeOutcome> {
    const outcome = await this.outbox.submit(new StrokeOutboxItem(submission, this.surface));
    return toStrokeOutcome(outcome);
  }

  reconcileAndFlush(snapshotStrokes: readonly Uint8Array[]): void {
    this.outbox.reconcile(snapshotStrokes);
  }

  reset(): void {
    this.outbox.reset();
  }
}
