import { describe, expect, it, vi } from "vitest";
import { CommandRejectedError, CommandTimeoutError } from "@dim/fast";
import { DrawingController, type ControllerBoardPort, type StrokeLink } from "./controller";
import { encodeCommitPackets } from "./engine";
import { unpackStroke, type StrokePacket } from "./strokeCodec";
import type { WetInkPort } from "./wetInk";

const brush = { size: 5, color: { r: 0, g: 0, b: 0 }, eraser: false };

function setup(over: Partial<StrokeLink> = {}, initialReady = true) {
  let ready = initialReady;
  const joinedListeners = new Set<(strokes: readonly Uint8Array[]) => void>();
  const sentDrafts: StrokePacket[] = [];
  const committedBatches: Uint8Array[][] = [];
  const stagedIds: number[] = [];
  const removedIds: number[] = [];
  const handoffOrder: string[] = [];

  const link: StrokeLink = {
    isReady: () => ready,
    packetLimits: () => (ready ? { maxFast: 1024, maxInboundReliable: 65536 } : null),
    sendDraft: (p) => sentDrafts.push(p),
    commitRaw: async (packets) => {
      committedBatches.push([...packets]);
    },
    onJoined: (cb) => {
      joinedListeners.add(cb);
      return () => joinedListeners.delete(cb);
    },
    ...over,
  };

  const surface: ControllerBoardPort = {
    stageLocalStroke: async (s) => {
      stagedIds.push(s.localId);
      handoffOrder.push(`staged:${s.localId}`);
    },
    removeLocalStroke: (id) => removedIds.push(id),
    prepareCommit: async (input) => encodeCommitPackets(input),
  };

  const ink: WetInkPort = {
    beginStroke: vi.fn(),
    extendStroke: vi.fn(),
    holdForHandoff: (id) => handoffOrder.push(`hold:${id}`),
    releaseHandoff: (id) => handoffOrder.push(`release:${id}`),
    clearActive: vi.fn(),
  };

  return {
    pen: new DrawingController(link, surface, ink),
    sentDrafts,
    committedBatches,
    stagedIds,
    removedIds,
    handoffOrder,
    ink,
    setReady: (next: boolean, snapshotStrokes: Uint8Array[] = []) => {
      ready = next;
      if (next) {
        for (const cb of [...joinedListeners]) cb(snapshotStrokes);
      }
    },
  };
}

describe("DrawingController", () => {
  it("allows drawing while disconnected and auto-commits once the session joins", async () => {
    const { pen, sentDrafts, committedBatches, stagedIds, setReady } = setup({}, false);

    expect(pen.begin({ x: 10, y: 10 }, brush)).toBe(true);
    expect(pen.isDrawing).toBe(true);
    pen.extend([{ x: 30, y: 10 }]);
    pen.flush();
    expect(sentDrafts).toHaveLength(0);

    const outcomePromise = pen.end();
    expect(pen.isDrawing).toBe(false);
    await new Promise((r) => setTimeout(r, 0));
    expect(stagedIds).toEqual([1]);
    expect(committedBatches).toHaveLength(0);

    setReady(true);
    await expect(outcomePromise).resolves.toEqual({ kind: "committed" });
    expect(committedBatches).toHaveLength(1);
    expect(unpackStroke(committedBatches[0][0]).status).toBe("full");
  });

  it("streams collected points as move drafts when connection becomes ready mid-stroke", () => {
    const { pen, sentDrafts, setReady } = setup({}, false);

    pen.begin({ x: 10, y: 10 }, brush);
    pen.extend([{ x: 20, y: 10 }, { x: 30, y: 10 }]);
    pen.flush();
    expect(sentDrafts).toHaveLength(0);

    setReady(true);
    pen.flush();
    expect(sentDrafts).toHaveLength(1);
    expect(sentDrafts[0].status).toBe("move");
    expect(sentDrafts[0].points[0]).toEqual({ x: 10, y: 10 });
    expect(sentDrafts[0].points.at(-1)).toEqual({ x: 30, y: 10 });
  });

  it("holds wet-ink stroke until backing board staging finishes, preventing single-frame flicker", async () => {
    const { pen, handoffOrder } = setup();
    pen.begin({ x: 10, y: 10 }, brush);
    pen.extend([{ x: 40, y: 10 }]);
    await pen.end();
    expect(handoffOrder).toEqual(["hold:1", "staged:1", "release:1"]);
  });

  it("sends the start at once when connected and holds points until flush", () => {
    const { pen, sentDrafts } = setup();
    expect(pen.begin({ x: 10, y: 10 }, brush)).toBe(true);
    expect(sentDrafts.map((p) => p.status)).toEqual(["start"]);

    pen.extend([{ x: 12, y: 10 }, { x: 14, y: 10 }]);
    pen.extend([{ x: 16, y: 10 }]);
    expect(sentDrafts).toHaveLength(1);
    pen.flush();
    expect(sentDrafts.map((p) => p.status)).toEqual(["start", "move"]);
    pen.flush();
    expect(sentDrafts).toHaveLength(2);
  });

  it("sends the end packet and commits when the pen is lifted", async () => {
    const { pen, sentDrafts, committedBatches } = setup();
    pen.begin({ x: 10, y: 10 }, brush);
    pen.extend([{ x: 60, y: 10 }]);
    await expect(pen.end()).resolves.toEqual({ kind: "committed" });
    expect(sentDrafts.at(-1)?.status).toBe("end");
    expect(committedBatches).toHaveLength(1);
    const committed = unpackStroke(committedBatches[0][0]);
    expect(committed.status).toBe("full");
    expect(committed.strokeId).toBe(sentDrafts[0].strokeId);
    expect(pen.isDrawing).toBe(false);
  });

  it("does not start a second stroke while one is in progress", () => {
    const { pen } = setup();
    pen.begin({ x: 1, y: 1 }, brush);
    expect(pen.begin({ x: 2, y: 2 }, brush)).toBe(false);
  });

  it("numbers consecutive strokes differently", async () => {
    const { pen, sentDrafts } = setup();
    pen.begin({ x: 1, y: 1 }, brush);
    await pen.end();
    pen.begin({ x: 1, y: 1 }, brush);
    const starts = sentDrafts.filter((p) => p.status === "start");
    expect(starts[0].strokeId).not.toBe(starts[1].strokeId);
  });

  it("explains a refusal in words for the player", async () => {
    const { pen, removedIds } = setup({
      commitRaw: async () => {
        throw new CommandRejectedError("stroke_too_large", "no room");
      },
    });
    pen.begin({ x: 1, y: 1 }, brush);
    const outcome = await pen.end();
    expect(outcome).toMatchObject({ kind: "rejected" });
    expect(outcome.kind === "rejected" && outcome.reason).toMatch(/места/);
    expect(removedIds).toEqual([1]);
  });

  it("falls back to the server message for an unknown refusal code", async () => {
    const { pen } = setup({
      commitRaw: async () => {
        throw new CommandRejectedError("weird", "custom text");
      },
    });
    pen.begin({ x: 1, y: 1 }, brush);
    await expect(pen.end()).resolves.toEqual({ kind: "rejected", reason: "custom text" });
  });

  it("reports an unconfirmed stroke when no answer comes", async () => {
    const { pen } = setup({
      commitRaw: async () => {
        throw new CommandTimeoutError(5000);
      },
    });
    pen.begin({ x: 1, y: 1 }, brush);
    await expect(pen.end()).resolves.toEqual({ kind: "unconfirmed" });
  });

  it("can abandon a stroke without saving it", async () => {
    const commitRaw = vi.fn(async () => {});
    const { pen, ink } = setup({ commitRaw });
    pen.begin({ x: 1, y: 1 }, brush);
    pen.abandon();
    await pen.end();
    expect(commitRaw).not.toHaveBeenCalled();
    expect(ink.clearActive).toHaveBeenCalledOnce();
  });
});
