import { toCssColor, type Point, type Rgb } from "./strokeCodec";

/** The part of CanvasRenderingContext2D / OffscreenCanvasRenderingContext2D the renderer uses. */
export interface StrokeContext {
  save(): void;
  restore(): void;
  beginPath(): void;
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  quadraticCurveTo(cpx: number, cpy: number, x: number, y: number): void;
  arc(x: number, y: number, radius: number, startAngle: number, endAngle: number): void;
  stroke(path?: Path2D): void;
  fill(): void;
  lineWidth: number;
  lineCap: CanvasLineCap;
  lineJoin: CanvasLineJoin;
  strokeStyle: string | CanvasGradient | CanvasPattern;
  fillStyle: string | CanvasGradient | CanvasPattern;
  globalCompositeOperation: GlobalCompositeOperation;
}

export interface StrokeStyle {
  size: number;
  color: Rgb;
  eraser: boolean;
}

/** Minimal Path2D surface so tests can verify incremental path building without browser globals. */
export interface Path2DLike {
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  quadraticCurveTo(cpx: number, cpy: number, x: number, y: number): void;
}

export type Path2DFactory<P extends Path2DLike = Path2D> = (copy?: P) => P;

const defaultPath2DFactory: Path2DFactory | null =
  typeof Path2D !== "undefined" ? (copy?: Path2D) => (copy ? new Path2D(copy) : new Path2D()) : null;

/**
 * Incrementally maintains the smooth quadratic curve of a growing stroke so adding new points is O(added)
 * and painting each animation frame is O(1) via Path2D, while keeping exact curve parity with renderSmoothStroke.
 */
export class CachedStrokeGeometry<P extends Path2DLike = Path2D> {
  private spine: P | null = null;
  private complete: P | null = null;
  private spineCount = 0; // number of points already committed into `spine` (up to points.length - 1)

  constructor(private readonly makePath: Path2DFactory<P> | null = defaultPath2DFactory as Path2DFactory<P> | null) {}

  /** Updates the cached curve after `points` grew in place. */
  sync(points: readonly Point[]): P | null {
    if (!this.makePath || points.length < 2) {
      this.complete = null;
      return null;
    }

    if (!this.spine || this.spineCount === 0) {
      this.spine = this.makePath();
      this.spine.moveTo(points[0].x, points[0].y);
      this.spineCount = 1;
    }

    // Every quadratic segment up to `points.length - 2` is final once `points[i + 1]` is known.
    for (let i = this.spineCount; i < points.length - 1; i++) {
      const midX = (points[i].x + points[i + 1].x) / 2;
      const midY = (points[i].y + points[i + 1].y) / 2;
      this.spine.quadraticCurveTo(points[i].x, points[i].y, midX, midY);
    }
    if (points.length - 1 > this.spineCount) {
      this.spineCount = points.length - 1;
    }

    const head = this.makePath(this.spine);
    const last = points[points.length - 1];
    head.lineTo(last.x, last.y);
    this.complete = head;
    return head;
  }

  get path(): P | null {
    return this.complete;
  }
}

function applyStrokeStyle(ctx: StrokeContext, style: StrokeStyle, compositeOverride?: GlobalCompositeOperation): void {
  const cssColor = toCssColor(style.color);
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.lineWidth = style.size;
  ctx.strokeStyle = cssColor;
  ctx.fillStyle = cssColor;
  ctx.globalCompositeOperation = compositeOverride ?? (style.eraser ? "destination-out" : "source-over");
}

/**
 * Draws a stroke as a smooth line: quadratic curves through the midpoints between points, with the points as
 * control points. An eraser removes what is already on the canvas (destination-out) instead of painting.
 */
export function renderSmoothStroke(
  ctx: StrokeContext,
  points: readonly Point[],
  style: StrokeStyle,
  cachedPath?: Path2D | null,
): void {
  if (points.length === 0) return;
  ctx.save();
  applyStrokeStyle(ctx, style);

  if (points.length === 1) {
    ctx.beginPath();
    ctx.arc(points[0].x, points[0].y, style.size / 2, 0, Math.PI * 2);
    ctx.fill();
  } else if (cachedPath) {
    ctx.stroke(cachedPath);
  } else {
    ctx.beginPath();
    ctx.moveTo(points[0].x, points[0].y);
    for (let i = 1; i < points.length - 1; i++) {
      const midX = (points[i].x + points[i + 1].x) / 2;
      const midY = (points[i].y + points[i + 1].y) / 2;
      ctx.quadraticCurveTo(points[i].x, points[i].y, midX, midY);
    }
    const last = points[points.length - 1];
    ctx.lineTo(last.x, last.y);
    ctx.stroke();
  }
  ctx.restore();
}

/**
 * Draws a stroke preview onto a transparent overlay above a solid-background board.
 * Eraser strokes paint in the board background colour so erasing feels instant before reaching the backing bitmap.
 */
export function renderOverlayStroke(
  ctx: StrokeContext,
  points: readonly Point[],
  style: StrokeStyle,
  eraserPreviewColor: Rgb,
  cachedPath?: Path2D | null,
): void {
  const effectiveStyle: StrokeStyle = style.eraser
    ? { size: style.size, color: eraserPreviewColor, eraser: false }
    : style;
  renderSmoothStroke(ctx, points, effectiveStyle, cachedPath);
}
