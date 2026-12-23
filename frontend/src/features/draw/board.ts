import { DraftStore, type Draft } from "./drafts";
import { CachedStrokeGeometry } from "./renderStroke";
import { unpackStroke, type Point, type Rgb, type StrokePacket } from "./strokeCodec";

export interface OverlayStroke {
  points: readonly Point[];
  size: number;
  color: Rgb;
  eraser: boolean;
  readonly cachedPath: Path2D | null;
}

export interface StagedLocalStroke {
  localId: number;
  strokeId: number;
  points: Point[];
  size: number;
  color: Rgb;
  eraser: boolean;
  expectedPieces?: number;
}

interface InternalLocalStroke {
  localId: number;
  strokeId: number;
  points: Point[];
  size: number;
  color: Rgb;
  eraser: boolean;
  expectedPieces: number;
  committedPieces: number;
  geometry: CachedStrokeGeometry;
}

/** What a view or engine needs to keep a picture of the board. */
export interface BoardListener {
  /** The board was replaced (a snapshot): redraw everything from these strokes. */
  onReset(strokes: StrokePacket[]): void;
  /** A finished stroke was added to the board. */
  onCommitted(stroke: StrokePacket): void;
  /** Drafts, local staged strokes, the online count or the player id changed. */
  onChange(): void;
}

export interface SnapshotData {
  playerId: number;
  online: number;
  strokes: Uint8Array[];
}

/**
 * The state of the shared board as one player sees it:
 *  - finished strokes go to the listeners as they come;
 *  - remote drafts arrive on the fast lane and live in DraftStore until committed or stale;
 *  - own staged strokes survive disconnects and snapshots until committed or explicitly discarded.
 */
export class BoardModel {
  private readonly listeners = new Set<BoardListener>();
  private readonly remoteStore: DraftStore;
  private readonly localStaged = new Map<number, InternalLocalStroke>();
  private player: number | null = null;
  private count = 0;

  constructor(now: () => number = () => performance.now()) {
    this.remoteStore = new DraftStore(now);
  }

  /** This player's id on the board. Null until the server answered the join. */
  get playerId(): number | null {
    return this.player;
  }

  get online(): number {
    return this.count;
  }

  subscribe(listener: BoardListener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  /** Calls `listener` whenever anything on the board changes. */
  watch(listener: () => void): () => void {
    return this.subscribe({ onReset: listener, onCommitted: listener, onChange: listener });
  }

  /** Network drafts of other players currently in progress. */
  drafts(): Draft[] {
    return this.remoteStore.list();
  }

  /** All strokes that must be composited above the committed bitmap (remote drafts + own staged strokes). */
  overlayStrokes(): OverlayStroke[] {
    const out: OverlayStroke[] = this.remoteStore.list();
    for (const local of this.localStaged.values()) {
      out.push({
        points: local.points,
        size: local.size,
        color: local.color,
        eraser: local.eraser,
        cachedPath: local.geometry.path,
      });
    }
    return out;
  }

  purgeStaleDrafts(): void {
    if (this.remoteStore.purgeStale() > 0) this.changed();
  }

  applySnapshot(snapshot: SnapshotData): void {
    this.player = snapshot.playerId;
    this.count = snapshot.online;
    this.remoteStore.clear();
    const strokes = snapshot.strokes.flatMap((raw) => this.decode(raw));
    for (const l of [...this.listeners]) l.onReset(strokes);
    this.changed();
  }

  applyCommitted(playerId: number, raw: Uint8Array): void {
    const stroke = this.decode(raw)[0];
    if (!stroke) return;
    this.remoteStore.forget(playerId, stroke.strokeId);
    if (this.player !== null && playerId === this.player) {
      this.settleOwnCommittedPiece(stroke.strokeId);
    }
    for (const l of [...this.listeners]) l.onCommitted(stroke);
    this.changed();
  }

  /** A draft packet of another player from the fast lane: `playerId u16 | stroke`. */
  applyRelayedDraft(payload: Uint8Array): void {
    if (payload.length < 2) return;
    const view = new DataView(payload.buffer, payload.byteOffset, payload.byteLength);
    const packet = this.decode(payload.subarray(2))[0];
    if (packet && this.remoteStore.apply(view.getUint16(0, true), packet)) this.changed();
  }

  /** Stages a finished local stroke handed off from the wet-ink canvas until the server commits or rejects it. */
  stageLocalStroke(stroke: StagedLocalStroke): void {
    const points = stroke.points.slice();
    const geometry = new CachedStrokeGeometry();
    geometry.sync(points);
    this.localStaged.set(stroke.localId, {
      localId: stroke.localId,
      strokeId: stroke.strokeId,
      points,
      size: stroke.size,
      color: stroke.color,
      eraser: stroke.eraser,
      expectedPieces: Math.max(1, stroke.expectedPieces ?? 1),
      committedPieces: 0,
      geometry,
    });
    this.changed();
  }

  /** Updates how many commit packets a staged local stroke was split into so all pieces settle together. */
  setLocalStrokePieces(localId: number, expectedPieces: number): void {
    const entry = this.localStaged.get(localId);
    if (!entry) return;
    entry.expectedPieces = Math.max(1, expectedPieces);
    if (entry.committedPieces >= entry.expectedPieces) {
      this.localStaged.delete(localId);
      this.changed();
    }
  }

  /** Removes a local staged stroke once settled (committed via snapshot reconciliation or rejected by server). */
  removeLocalStroke(localId: number): void {
    if (this.localStaged.delete(localId)) this.changed();
  }

  /** A draft packet of this player (kept for direct model tests). */
  applyOwnDraft(packet: StrokePacket): void {
    if (this.player === null) return;
    if (this.remoteStore.apply(this.player, packet)) this.changed();
  }

  /** Removes an own draft from DraftStore (kept for direct model tests) and any matching local staged stroke. */
  discardOwnDraft(strokeId: number): void {
    let changed = false;
    if (this.player !== null && this.remoteStore.discard(this.player, strokeId)) changed = true;
    for (const [localId, entry] of this.localStaged) {
      if (entry.strokeId === strokeId) {
        this.localStaged.delete(localId);
        changed = true;
      }
    }
    if (changed) this.changed();
  }

  applyOnline(count: number): void {
    if (this.count === count) return;
    this.count = count;
    this.changed();
  }

  /** The connection is gone: committed bitmap and own staged strokes stay, remote drafts and player id are cleared. */
  disconnected(): void {
    this.player = null;
    this.remoteStore.clear();
    this.changed();
  }

  private settleOwnCommittedPiece(strokeId: number): void {
    for (const [localId, entry] of this.localStaged) {
      if (entry.strokeId !== strokeId) continue;
      entry.committedPieces++;
      if (entry.committedPieces >= entry.expectedPieces) {
        this.localStaged.delete(localId);
      }
      break;
    }
  }

  private decode(raw: Uint8Array): StrokePacket[] {
    try {
      return [unpackStroke(raw)];
    } catch {
      return []; // a stroke that does not parse is skipped, the rest of the board still shows
    }
  }

  private changed(): void {
    for (const l of [...this.listeners]) l.onChange();
  }
}
