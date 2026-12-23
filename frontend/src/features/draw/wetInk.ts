import { BOARD_HEIGHT, BOARD_WIDTH } from "./constants";
import type { BoardCanvasContext, FrameScheduler } from "./engine";
import type { Brush } from "./recorder";
import { CachedStrokeGeometry, renderOverlayStroke } from "./renderStroke";
import type { Point, Rgb } from "./strokeCodec";

/** Matches the `bg-white` backing canvas so eraser strokes preview cleanly on the transparent top layer. */
const BOARD_BACKGROUND_COLOR: Rgb = { r: 255, g: 255, b: 255 };

export interface WetInkPort {
  beginStroke(point: Point, brush: Brush): void;
  extendStroke(points: readonly Point[]): void;
  holdForHandoff(localId: number): void;
  releaseHandoff(localId: number): void;
  clearActive(): void;
}

interface InkEntry {
  points: Point[];
  brush: Brush;
  geometry: CachedStrokeGeometry;
}

const defaultScheduler: FrameScheduler = {
  request: (cb) => requestAnimationFrame(cb),
  cancel: (id) => cancelAnimationFrame(id),
};

/**
 * Main-thread overlay renderer for the player's own live pen stroke and strokes awaiting handoff
 * to the shared board layer. Keeps input-to-photon latency minimal regardless of worker/network load.
 */
export class WetInkLayer implements WetInkPort {
  private ctx: BoardCanvasContext | null = null;
  private active: InkEntry | null = null;
  private readonly handingOff = new Map<number, InkEntry>();
  private dirty = false;
  private frameHandle: number | null = null;

  constructor(private readonly scheduler: FrameScheduler = defaultScheduler) {}

  attach(ctx: BoardCanvasContext | null): void {
    this.ctx = ctx;
    if (!ctx && this.frameHandle !== null) {
      this.scheduler.cancel(this.frameHandle);
      this.frameHandle = null;
    }
    if (ctx) {
      this.dirty = true;
      this.paintNow();
    }
  }

  beginStroke(point: Point, brush: Brush): void {
    const points = [{ x: point.x, y: point.y }];
    const geometry = new CachedStrokeGeometry();
    geometry.sync(points);
    this.active = { points, brush, geometry };
    this.markDirty();
  }

  extendStroke(points: readonly Point[]): void {
    if (!this.active || points.length === 0) return;
    this.active.points.push(...points);
    this.active.geometry.sync(this.active.points);
    this.markDirty();
  }

  holdForHandoff(localId: number): void {
    if (!this.active) return;
    this.handingOff.set(localId, this.active);
    this.active = null;
    // Visual output is unchanged while holding; no repaint required until release or a new stroke starts.
  }

  releaseHandoff(localId: number): void {
    if (this.handingOff.delete(localId)) {
      this.markDirty();
    }
  }

  clearActive(): void {
    if (!this.active && this.handingOff.size === 0) return;
    this.active = null;
    this.handingOff.clear();
    this.markDirty();
  }

  paintNow(): void {
    if (!this.ctx || !this.dirty) return;
    this.dirty = false;
    this.ctx.clearRect(0, 0, BOARD_WIDTH, BOARD_HEIGHT);
    for (const entry of this.handingOff.values()) {
      renderOverlayStroke(this.ctx, entry.points, entry.brush, BOARD_BACKGROUND_COLOR, entry.geometry.path);
    }
    if (this.active) {
      renderOverlayStroke(
        this.ctx,
        this.active.points,
        this.active.brush,
        BOARD_BACKGROUND_COLOR,
        this.active.geometry.path,
      );
    }
  }

  dispose(): void {
    this.attach(null);
    this.active = null;
    this.handingOff.clear();
  }

  private markDirty(): void {
    this.dirty = true;
    if (!this.ctx || this.frameHandle !== null) return;
    this.frameHandle = this.scheduler.request(() => {
      this.frameHandle = null;
      this.paintNow();
    });
  }
}
