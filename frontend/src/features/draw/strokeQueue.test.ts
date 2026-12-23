import { describe, expect, it, vi } from "vitest";
import { CommandRejectedError, CommandTimeoutError, TransportClosedError } from "@dim/fast";
import { encodeCommitPackets } from "./engine";
import { OutboundStrokeQueue } from "./strokeQueue";

const brush = { size: 6, color: { r: 10, g: 20, b: 30 }, eraser: false };
const limits = { maxFast: 1024, maxInboundReliable: 65536 };

function makeSubmission(localId: number, xOffset = 0) {
  return {
    localId,
    strokeId: localId,
    startSeq: 0,
    points: [
      { x: 10 + xOffset, y: 10 },
      { x: 50 + xOffset, y: 50 },
    ],
    brush,
    staged: Promise.resolve(),
  };
}

describe("OutboundStrokeQueue", () => {
  it("buffers strokes while offline and commits them in order upon reconcileAndFlush", async () => {
    let ready = false;
    const committedStrokes: Uint8Array[][] = [];
    const removedLocalIds: number[] = [];

    const queue = new OutboundStrokeQueue(
      {
        isReady: () => ready,
        packetLimits: () => (ready ? limits : null),
        commitRaw: async (packets) => {
          committedStrokes.push([...packets]);
        },
      },
      {
        prepareCommit: async (input) => encodeCommitPackets(input),
        removeLocalStroke: (id) => removedLocalIds.push(id),
      },
    );

    const first = queue.enqueue(makeSubmission(1, 0));
    const second = queue.enqueue(makeSubmission(2, 20));
    expect(queue.size).toBe(2);
    expect(committedStrokes).toHaveLength(0);

    ready = true;
    queue.reconcileAndFlush([]);

    await expect(first).resolves.toEqual({ kind: "committed" });
    await expect(second).resolves.toEqual({ kind: "committed" });
    expect(committedStrokes).toHaveLength(2);
    expect(removedLocalIds).toEqual([1, 2]);
    expect(queue.size).toBe(0);
  });

  it("deduplicates an interrupted in-flight commit when its bytes appear in the reconnect snapshot", async () => {
    let ready = true;
    let commitAttempts = 0;
    let capturedPacket: Uint8Array | null = null;
    const removedLocalIds: number[] = [];

    const queue = new OutboundStrokeQueue(
      {
        isReady: () => ready,
        packetLimits: () => (ready ? limits : null),
        commitRaw: async (packets) => {
          commitAttempts++;
          capturedPacket = packets[0];
          ready = false;
          throw new TransportClosedError("socket lost");
        },
      },
      {
        prepareCommit: async (input) => encodeCommitPackets(input),
        removeLocalStroke: (id) => removedLocalIds.push(id),
      },
    );

    const outcomePromise = queue.enqueue(makeSubmission(7));
    await new Promise((r) => setTimeout(r, 0));
    expect(commitAttempts).toBe(1);
    expect(queue.size).toBe(1);

    // Server already persisted `capturedPacket` before disconnect and includes it in the snapshot.
    ready = true;
    queue.reconcileAndFlush([capturedPacket!]);

    await expect(outcomePromise).resolves.toEqual({ kind: "committed" });
    expect(commitAttempts).toBe(1); // Not sent a second time!
    expect(removedLocalIds).toEqual([7]);
    expect(queue.size).toBe(0);
  });

  it("re-sends an interrupted in-flight commit when its bytes are NOT in the reconnect snapshot", async () => {
    let ready = true;
    let commitAttempts = 0;

    const queue = new OutboundStrokeQueue(
      {
        isReady: () => ready,
        packetLimits: () => (ready ? limits : null),
        commitRaw: async () => {
          commitAttempts++;
          if (commitAttempts === 1) {
            ready = false;
            throw new TransportClosedError("socket lost before write");
          }
        },
      },
      {
        prepareCommit: async (input) => encodeCommitPackets(input),
        removeLocalStroke: () => {},
      },
    );

    const outcomePromise = queue.enqueue(makeSubmission(9));
    await new Promise((r) => setTimeout(r, 0));
    expect(commitAttempts).toBe(1);

    ready = true;
    queue.reconcileAndFlush([]); // Snapshot does NOT contain stroke 9.

    await expect(outcomePromise).resolves.toEqual({ kind: "committed" });
    expect(commitAttempts).toBe(2);
    expect(queue.size).toBe(0);
  });

  it("removes staged stroke on CommandRejectedError and keeps it staged on CommandTimeoutError", async () => {
    const removedLocalIds: number[] = [];
    let mode: "reject" | "timeout" = "reject";

    const queue = new OutboundStrokeQueue(
      {
        isReady: () => true,
        packetLimits: () => limits,
        commitRaw: async () => {
          if (mode === "reject") throw new CommandRejectedError("stroke_too_large", "full");
          throw new CommandTimeoutError(5000);
        },
      },
      {
        prepareCommit: async (input) => encodeCommitPackets(input),
        removeLocalStroke: (id) => removedLocalIds.push(id),
      },
    );

    const rejected = await queue.enqueue(makeSubmission(1));
    expect(rejected.kind).toBe("rejected");
    expect(removedLocalIds).toEqual([1]);

    mode = "timeout";
    const unconfirmed = await queue.enqueue(makeSubmission(2));
    expect(unconfirmed).toEqual({ kind: "unconfirmed" });
    // Stroke 2 stays staged so a late StrokeCommittedEvt can still settle it.
    expect(removedLocalIds).toEqual([1]);
  });

  it("evicts the oldest offline stroke when maxPending is exceeded", async () => {
    const removeLocalStroke = vi.fn();
    const queue = new OutboundStrokeQueue(
      {
        isReady: () => false,
        packetLimits: () => null,
        commitRaw: async () => {},
      },
      {
        prepareCommit: async (input) => encodeCommitPackets(input),
        removeLocalStroke,
      },
      2,
    );

    const s1 = queue.enqueue(makeSubmission(1));
    void queue.enqueue(makeSubmission(2));
    void queue.enqueue(makeSubmission(3));

    await expect(s1).resolves.toEqual({ kind: "unconfirmed" });
    expect(removeLocalStroke).toHaveBeenCalledWith(1);
    expect(queue.size).toBe(2);
  });
});
