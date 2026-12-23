import { CachedStrokeGeometry } from "./renderStroke";
import { isNewerSeq, type Point, type Rgb, type StrokePacket } from "./strokeCodec";

export interface Draft {
  playerId: number;
  strokeId: number;
  points: Point[];
  size: number;
  color: Rgb;
  eraser: boolean;
  lastSeq: number;
  updatedAt: number;
  readonly cachedPath: Path2D | null;
}

interface InternalDraft {
  playerId: number;
  strokeId: number;
  points: Point[];
  size: number;
  color: Rgb;
  eraser: boolean;
  lastSeq: number;
  updatedAt: number;
  geometry: CachedStrokeGeometry;
}

interface PlayerTombstones {
  readonly ids: Set<number>;
  updatedAt: number;
}

/** Recent committed stroke ids remembered per player so high room traffic never evicts another player's tombstones. */
const TOMBSTONES_PER_PLAYER = 64;
const MAX_TRACKED_PLAYERS = 512;

const keyOf = (playerId: number, strokeId: number) => `${playerId}:${strokeId}`;

/**
 * Strokes in progress, as drafts. A draft arrives on the fast lane, which may reorder or lose packets, so:
 *  - a packet older than the last one applied is dropped (sequence numbers, wrap-safe);
 *  - a draft can start from a move packet when the start was lost;
 *  - a stroke that was already committed is remembered per player, so a late draft packet cannot bring it back;
 *  - a draft nobody updates for a while is purged (its author may be gone).
 */
export class DraftStore {
  private readonly drafts = new Map<string, InternalDraft>();
  private readonly tombstonesByPlayer = new Map<number, PlayerTombstones>();

  constructor(
    private readonly now: () => number,
    private readonly ttlMs = 10_000,
  ) {}

  /** Applies a draft packet and reports whether it changed anything. */
  apply(playerId: number, packet: StrokePacket): boolean {
    if (packet.status === "full") return false;
    if (this.isTombstoned(playerId, packet.strokeId)) return false;

    const key = keyOf(playerId, packet.strokeId);
    const existing = this.drafts.get(key);
    if (existing && !isNewerSeq(packet.seq, existing.lastSeq)) return false;

    const updatedAt = this.now();
    if (!existing || packet.status === "start") {
      const points = packet.points.slice();
      const geometry = new CachedStrokeGeometry();
      geometry.sync(points);
      this.drafts.set(key, {
        playerId,
        strokeId: packet.strokeId,
        points,
        size: packet.size,
        color: packet.color,
        eraser: packet.eraser,
        lastSeq: packet.seq,
        updatedAt,
        geometry,
      });
      return true;
    }

    // A move packet repeats the last point of the previous one so the receiver can draw the segment between them.
    const last = existing.points[existing.points.length - 1];
    const first = packet.points[0];
    const fresh = last && first && last.x === first.x && last.y === first.y ? packet.points.slice(1) : packet.points;
    existing.points.push(...fresh);
    existing.size = packet.size;
    existing.color = packet.color;
    existing.eraser = packet.eraser;
    existing.lastSeq = packet.seq;
    existing.updatedAt = updatedAt;
    existing.geometry.sync(existing.points);
    return true;
  }

  /** The stroke is committed: its draft goes away and no late packet may recreate it. */
  forget(playerId: number, strokeId: number): boolean {
    const had = this.drafts.delete(keyOf(playerId, strokeId));
    this.rememberTombstone(playerId, strokeId);
    return had;
  }

  /** Drops a draft without remembering it, for a stroke the server refused. */
  discard(playerId: number, strokeId: number): boolean {
    return this.drafts.delete(keyOf(playerId, strokeId));
  }

  /** Removes drafts nobody updated within the time to live. Returns how many were removed. */
  purgeStale(): number {
    const now = this.now();
    const limit = now - this.ttlMs;
    let removed = 0;
    for (const [key, draft] of this.drafts) {
      if (draft.updatedAt < limit) {
        this.drafts.delete(key);
        removed++;
      }
    }
    const tombstoneExpiry = now - this.ttlMs * 6;
    for (const [playerId, bucket] of this.tombstonesByPlayer) {
      if (bucket.updatedAt < tombstoneExpiry) {
        this.tombstonesByPlayer.delete(playerId);
      }
    }
    return removed;
  }

  clear(): void {
    this.drafts.clear();
    this.tombstonesByPlayer.clear();
  }

  list(): Draft[] {
    const out: Draft[] = [];
    for (const d of this.drafts.values()) {
      out.push({
        playerId: d.playerId,
        strokeId: d.strokeId,
        points: d.points,
        size: d.size,
        color: d.color,
        eraser: d.eraser,
        lastSeq: d.lastSeq,
        updatedAt: d.updatedAt,
        cachedPath: d.geometry.path,
      });
    }
    return out;
  }

  get size(): number {
    return this.drafts.size;
  }

  private isTombstoned(playerId: number, strokeId: number): boolean {
    return this.tombstonesByPlayer.get(playerId)?.ids.has(strokeId) === true;
  }

  private rememberTombstone(playerId: number, strokeId: number): void {
    const now = this.now();
    let bucket = this.tombstonesByPlayer.get(playerId);
    if (!bucket) {
      if (this.tombstonesByPlayer.size >= MAX_TRACKED_PLAYERS) {
        const oldestPlayer = this.tombstonesByPlayer.keys().next().value;
        if (oldestPlayer !== undefined) this.tombstonesByPlayer.delete(oldestPlayer);
      }
      bucket = { ids: new Set<number>(), updatedAt: now };
    } else {
      // Refresh player LRU order.
      this.tombstonesByPlayer.delete(playerId);
      bucket.updatedAt = now;
    }
    this.tombstonesByPlayer.set(playerId, bucket);

    bucket.ids.delete(strokeId);
    bucket.ids.add(strokeId);
    if (bucket.ids.size > TOMBSTONES_PER_PLAYER) {
      const oldestStroke = bucket.ids.values().next().value;
      if (oldestStroke !== undefined) bucket.ids.delete(oldestStroke);
    }
  }
}
