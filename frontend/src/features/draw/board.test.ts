import { describe, expect, it, vi } from "vitest";
import { BoardModel, type BoardListener } from "./board";
import { packStroke } from "./strokeCodec";
import { packet } from "./testkit";

function setup() {
  const board = new BoardModel(() => 0);
  const listener: BoardListener = { onReset: vi.fn(), onCommitted: vi.fn(), onChange: vi.fn() };
  board.subscribe(listener);
  return { board, listener };
}

const full = (strokeId: number) => packStroke(packet({ status: "full", strokeId }));
const relayed = (playerId: number, p = packet()) => {
  const body = packStroke(p);
  const out = new Uint8Array(body.length + 2);
  out[0] = playerId & 0xff;
  out[1] = playerId >> 8;
  out.set(body, 2);
  return out;
};

describe("BoardModel", () => {
  it("takes the snapshot as the whole picture and learns the own player id", () => {
    const { board, listener } = setup();
    board.applySnapshot({ playerId: 7, online: 3, strokes: [full(1), full(2)] });
    expect(board.playerId).toBe(7);
    expect(board.online).toBe(3);
    const strokes = vi.mocked(listener.onReset).mock.calls[0][0];
    expect(strokes.map((s) => s.strokeId)).toEqual([1, 2]);
  });

  it("skips a stroke that does not parse and keeps the rest", () => {
    const { board, listener } = setup();
    board.applySnapshot({ playerId: 1, online: 1, strokes: [new Uint8Array([1, 2]), full(5)] });
    expect(vi.mocked(listener.onReset).mock.calls[0][0].map((s) => s.strokeId)).toEqual([5]);
  });

  it("shows a relayed draft of another player", () => {
    const { board } = setup();
    board.applySnapshot({ playerId: 1, online: 2, strokes: [] });
    board.applyRelayedDraft(relayed(9));
    expect(board.drafts().map((d) => d.playerId)).toEqual([9]);
  });

  it("replaces a draft with the committed stroke", () => {
    const { board, listener } = setup();
    board.applySnapshot({ playerId: 1, online: 2, strokes: [] });
    board.applyRelayedDraft(relayed(9, packet({ strokeId: 4, seq: 1 })));
    board.applyCommitted(9, full(4));
    expect(board.drafts()).toHaveLength(0);
    expect(listener.onCommitted).toHaveBeenCalledOnce();
    board.applyRelayedDraft(relayed(9, packet({ strokeId: 4, seq: 2 })));
    expect(board.drafts()).toHaveLength(0);
  });

  it("keeps own staged strokes across disconnects and snapshots until committed", () => {
    const { board } = setup();
    board.stageLocalStroke({
      localId: 11,
      strokeId: 11,
      points: [{ x: 1, y: 1 }, { x: 9, y: 9 }],
      size: 6,
      color: { r: 1, g: 2, b: 3 },
      eraser: false,
    });
    expect(board.overlayStrokes()).toHaveLength(1);

    board.disconnected();
    expect(board.overlayStrokes()).toHaveLength(1);

    board.applySnapshot({ playerId: 4, online: 1, strokes: [full(1)] });
    expect(board.overlayStrokes()).toHaveLength(1);

    // Once our own committed stroke arrives, the staged copy is automatically settled.
    board.applyCommitted(4, full(11));
    expect(board.overlayStrokes()).toHaveLength(0);
  });

  it("waits for all pieces of a split local stroke before settling the staged copy", () => {
    const { board } = setup();
    board.applySnapshot({ playerId: 2, online: 1, strokes: [] });
    board.stageLocalStroke({
      localId: 5,
      strokeId: 5,
      points: [{ x: 1, y: 1 }, { x: 20, y: 20 }],
      size: 4,
      color: { r: 0, g: 0, b: 0 },
      eraser: false,
    });
    board.setLocalStrokePieces(5, 2);

    board.applyCommitted(2, full(5));
    expect(board.overlayStrokes()).toHaveLength(1);
    board.applyCommitted(2, full(5));
    expect(board.overlayStrokes()).toHaveLength(0);
  });

  it("removes the own draft of a refused stroke", () => {
    const { board } = setup();
    board.applySnapshot({ playerId: 1, online: 1, strokes: [] });
    board.applyOwnDraft(packet({ strokeId: 2 }));
    board.discardOwnDraft(2);
    expect(board.drafts()).toHaveLength(0);
  });

  it("drops remote drafts and the player id when the connection is gone", () => {
    const { board } = setup();
    board.applySnapshot({ playerId: 1, online: 2, strokes: [] });
    board.applyRelayedDraft(relayed(9));
    board.disconnected();
    expect(board.playerId).toBeNull();
    expect(board.drafts()).toHaveLength(0);
  });

  it("ignores a relayed payload that is too short", () => {
    const { board, listener } = setup();
    board.applyRelayedDraft(new Uint8Array([1]));
    expect(listener.onChange).not.toHaveBeenCalled();
  });

  it("stops notifying after unsubscribe", () => {
    const board = new BoardModel(() => 0);
    const onChange = vi.fn();
    const off = board.subscribe({ onReset: vi.fn(), onCommitted: vi.fn(), onChange });
    off();
    board.applyOnline(5);
    expect(onChange).not.toHaveBeenCalled();
  });
});
