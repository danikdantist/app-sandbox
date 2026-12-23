import { simplifyPath } from "./simplifyPath";
import {
  maxPointsFor,
  normalizePoints,
  splitPoints,
  type Point,
  type Rgb,
  type StrokePacket,
} from "./strokeCodec";

/** Room for the Envelope and the CommitStrokeCmd around a stroke inside one reliable message. */
export const COMMIT_ENVELOPE_RESERVE = 256;

/** Fallback protocol limits used while a session is still connecting, matching @dim/fast defaults. */
export const DEFAULT_PACKET_LIMITS: PacketLimits = {
  maxFast: 1024,
  maxInboundReliable: 64 * 1024,
};

export interface Brush {
  size: number;
  color: Rgb;
  eraser: boolean;
}

export interface PacketLimits {
  /** Largest fast payload (a draft packet). */
  maxFast: number;
  /** Largest reliable message from this client (a commit command). */
  maxInboundReliable: number;
}

/** Stroke ids and packet sequence numbers of this player. Both are u16 and wrap. */
export class PacketCounter {
  private strokeId = 0;
  private seq = 0;

  get currentSeq(): number {
    return this.seq;
  }

  nextStrokeId(): number {
    this.strokeId = (this.strokeId + 1) & 0xffff;
    return this.strokeId;
  }

  nextSeq(): number {
    this.seq = (this.seq + 1) & 0xffff;
    return this.seq;
  }
}

export interface FinishedStroke {
  /** The last draft packets: whatever was not sent yet, ending with the "end" packet. */
  drafts: StrokePacket[];
  /** The stroke to save: simplified, and cut into several packets only if it is too big for one command. */
  commit: StrokePacket[];
}

/**
 * Turns the points of one pointer stroke into packets. It does not know about timers or the network:
 * the caller asks for a batch every few milliseconds and sends what it gets.
 */
export class StrokeRecorder {
  private readonly all: Point[] = [];
  private sentUpTo = 0; // index of the last point already sent in a draft packet
  private readonly strokeId: number;

  constructor(
    private readonly brush: Brush,
    private readonly counter: PacketCounter,
    private limits: PacketLimits,
    private readonly epsilon = 2,
  ) {
    this.strokeId = counter.nextStrokeId();
  }

  get id(): number {
    return this.strokeId;
  }

  get strokeBrush(): Brush {
    return this.brush;
  }

  /** Normalized points collected so far for this stroke. */
  get points(): readonly Point[] {
    return this.all;
  }

  /** Updates the fast-lane packet limit when a connection becomes ready mid-stroke. */
  useLimits(limits: PacketLimits): void {
    this.limits = limits;
  }

  /** Begins the stroke at a point and returns the "start" packet. */
  start(point: Point): StrokePacket {
    this.all.push(...normalizePoints([point]));
    this.sentUpTo = 0;
    return this.packet("start", [this.all[0]]);
  }

  /** Adds points. A jump is split into steps and coordinates are clamped, so the points always fit the format. */
  add(points: readonly Point[]): void {
    if (this.all.length === 0 || points.length === 0) return;
    const last = this.all[this.all.length - 1];
    this.all.push(...normalizePoints([last, ...points]).slice(1));
  }

  get hasPending(): boolean {
    return this.all.length - 1 > this.sentUpTo;
  }

  /** "move" packets for the points added since the last batch. Each starts at the last point already sent. */
  takeBatch(): StrokePacket[] {
    if (!this.hasPending) return [];
    return this.draftPackets("move");
  }

  /** Produces only the final draft packets ending with "end", leaving commit simplification to BoardEngine. */
  finishDrafts(): StrokePacket[] {
    return this.draftPackets("end");
  }

  /** Ends the stroke: the remaining drafts and the packets to commit. */
  finish(): FinishedStroke {
    const drafts = this.finishDrafts();
    const simplified = normalizePoints(simplifyPath(this.all, this.epsilon));
    const reliableBudget = this.limits.maxInboundReliable - COMMIT_ENVELOPE_RESERVE;
    const pieces = splitPoints(simplified, Math.max(2, maxPointsFor(reliableBudget)));
    const commit = pieces.map((points) => this.packet("full", points));
    return { drafts, commit };
  }

  /** Packets for the points after sentUpTo. The last packet gets `finalStatus`, the others are "move". */
  private draftPackets(finalStatus: "move" | "end"): StrokePacket[] {
    const from = this.sentUpTo;
    const pending = this.all.slice(from);
    this.sentUpTo = this.all.length - 1;
    // splitPoints keeps one point of overlap between pieces, and the first piece starts at the last point sent.
    const pieces = splitPoints(pending, Math.max(2, maxPointsFor(this.limits.maxFast)));
    return pieces.map((points, i) => this.packet(i === pieces.length - 1 ? finalStatus : "move", points));
  }

  private packet(status: StrokePacket["status"], points: Point[]): StrokePacket {
    return {
      status,
      eraser: this.brush.eraser,
      strokeId: this.strokeId,
      seq: this.counter.nextSeq(),
      size: this.brush.size,
      color: this.brush.color,
      points,
    };
  }
}
