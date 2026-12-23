import { useEffect, useRef, type PointerEvent as ReactPointerEvent } from "react";
import type { BoardSurface } from "./boardSurface";
import { BOARD_HEIGHT, BOARD_WIDTH, DRAFT_BATCH_MS } from "./constants";
import type { DrawingController, StrokeOutcome } from "./controller";
import type { BoardCanvasContext } from "./engine";
import type { Brush } from "./recorder";
import type { WetInkLayer } from "./wetInk";

const STALE_DRAFT_CHECK_MS = 2000;

/**
 * Two-layer hybrid board:
 *  - the backing canvas shows committed strokes and shared drafts (rendered via OffscreenCanvas in a Worker,
 *    or on main when OffscreenCanvas/Worker cannot boot);
 *  - the transparent top canvas renders only the player's own active pen stroke on the main thread for
 *    zero-latency input, handing finished strokes off seamlessly once the backing canvas paints them.
 */
export function BoardCanvas({
  surface,
  ink,
  pen,
  brush,
  onOutcome,
}: {
  surface: BoardSurface;
  ink: WetInkLayer;
  pen: DrawingController;
  brush: Brush;
  onOutcome: (outcome: StrokeOutcome) => void;
}) {
  const boardCanvasRef = useRef<HTMLCanvasElement>(null);
  const inkCanvasRef = useRef<HTMLCanvasElement>(null);
  const brushRef = useRef(brush);
  const outcomeRef = useRef(onOutcome);

  useEffect(() => {
    brushRef.current = brush;
    outcomeRef.current = onOutcome;
  });

  useEffect(() => {
    const boardCanvas = boardCanvasRef.current;
    const inkCanvas = inkCanvasRef.current;
    const inkCtx = inkCanvas?.getContext("2d");
    if (!boardCanvas || !inkCanvas || !inkCtx) return;

    const abort = new AbortController();
    void surface.attachCanvas(boardCanvas, abort.signal);
    ink.attach(inkCtx as unknown as BoardCanvasContext);

    const purge = setInterval(() => surface.purgeStaleDrafts(), STALE_DRAFT_CHECK_MS);
    const batch = setInterval(() => pen.flush(), DRAFT_BATCH_MS);

    return () => {
      abort.abort();
      ink.attach(null);
      clearInterval(purge);
      clearInterval(batch);
    };
  }, [surface, ink, pen]);

  /** Pointer position on the screen to a point on the board. */
  const toBoard = (e: { clientX: number; clientY: number }) => {
    const rect = inkCanvasRef.current!.getBoundingClientRect();
    return {
      x: ((e.clientX - rect.left) * BOARD_WIDTH) / rect.width,
      y: ((e.clientY - rect.top) * BOARD_HEIGHT) / rect.height,
    };
  };

  const onPointerDown = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (e.button !== 0) return;
    if (pen.begin(toBoard(e), brushRef.current)) e.currentTarget.setPointerCapture(e.pointerId);
  };

  const onPointerMove = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (!pen.isDrawing) return;
    // The browser may merge several moves into one event; the coalesced ones keep the shape of a fast stroke.
    const events = e.nativeEvent.getCoalescedEvents?.() ?? [];
    pen.extend((events.length > 0 ? events : [e.nativeEvent]).map(toBoard));
  };

  const onPointerUp = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (!pen.isDrawing) return;
    pen.extend([toBoard(e)]);
    void pen.end().then((outcome) => outcomeRef.current(outcome));
  };

  return (
    <div className="relative w-full" style={{ aspectRatio: `${BOARD_WIDTH} / ${BOARD_HEIGHT}` }}>
      <canvas
        ref={boardCanvasRef}
        width={BOARD_WIDTH}
        height={BOARD_HEIGHT}
        aria-hidden="true"
        className="block h-full w-full rounded-lg border bg-white shadow-xs"
      />
      <canvas
        ref={inkCanvasRef}
        width={BOARD_WIDTH}
        height={BOARD_HEIGHT}
        aria-label="Общая доска для рисования"
        className="absolute inset-0 h-full w-full touch-none rounded-lg"
        style={{ cursor: "crosshair" }}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
      />
    </div>
  );
}
