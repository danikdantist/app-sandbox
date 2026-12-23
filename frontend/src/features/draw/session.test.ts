import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { create, createRegistry, fromBinary, toBinary, type Message } from "@bufbuild/protobuf";
import { anyPack, anyUnpack } from "@bufbuild/protobuf/wkt";
import { CommandRejectedError, FastAuthError, RejectedEvtSchema } from "@dim/fast";
import { EnvelopeSchema, PongSchema, ReauthSchema } from "@dim/fast/gen/dim/fast/v1/fast_pb";
import { FakeFastTransport } from "@dim/fast/testing";
import {
  CommitStrokeCmdSchema,
  JoinCmdSchema,
  OnlineEvtSchema,
  SnapshotEvtSchema,
  StrokeCommittedEvtSchema,
} from "@/gen/sandbox/draw/v1/draw_pb";
import { BoardModel } from "./board";
import { DrawSession, type SessionStatus } from "./session";
import { packStroke } from "./strokeCodec";
import { packet } from "./testkit";

const registry = createRegistry(
  JoinCmdSchema,
  CommitStrokeCmdSchema,
  SnapshotEvtSchema,
  StrokeCommittedEvtSchema,
  OnlineEvtSchema,
  RejectedEvtSchema,
);

function reply(transport: FakeFastTransport, inReplyTo: number, message: Message) {
  const schema = registry.getMessage(message.$typeName)!;
  transport.receiveReliable(toBinary(EnvelopeSchema, create(EnvelopeSchema, { inReplyTo, payload: anyPack(schema, message) })));
}

/** Commands the client sent so far, decoded. */
function sentCommands(transport: FakeFastTransport) {
  return transport.sentReliable.map((raw) => {
    const env = fromBinary(EnvelopeSchema, raw);
    return { requestId: env.requestId, type: env.payload!.typeUrl.split(".").pop()! };
  });
}

async function flush() {
  await vi.advanceTimersByTimeAsync(0);
}

function setup() {
  const board = new BoardModel(() => 0);
  const statuses: SessionStatus[] = [];
  const transports: FakeFastTransport[] = [];
  const blockFlags: boolean[] = [];
  let nextConnect: () => Promise<FakeFastTransport> = async () => new FakeFastTransport();
  const renewalListeners = new Set<(credentials: Uint8Array) => void>();
  const session = new DrawSession({
    board,
    onStatus: (s) => statuses.push(s),
    onCredentialsRenewed: (listener) => {
      renewalListeners.add(listener);
      return () => renewalListeners.delete(listener);
    },
    connect: async (blocked) => {
      blockFlags.push(blocked);
      const t = await nextConnect();
      transports.push(t);
      return t;
    },
  });
  const last = () => statuses[statuses.length - 1];
  /** Answers the join of the newest transport. */
  const join = async (playerId = 7) => {
    await flush();
    const t = transports[transports.length - 1];
    const id = sentCommands(t).find((c) => c.type === "JoinCmd")!.requestId;
    reply(t, id, create(SnapshotEvtSchema, { playerId, online: 2, strokes: [packStroke(packet({ status: "full" }))] }));
    await flush();
    return t;
  };
  const renew = (token: string) => renewalListeners.forEach((l) => l(new TextEncoder().encode(token)));
  return { board, session, statuses, transports, renew, renewalListeners, blockFlags, last, join, failNext: (e: Error) => (nextConnect = async () => { throw e; }), okNext: () => (nextConnect = async () => new FakeFastTransport()) };
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe("DrawSession", () => {
  it("connects, joins and reports the protocol once the snapshot is in", async () => {
    const { session, board, last, join } = setup();
    session.start();
    await join();
    expect(last()).toMatchObject({ phase: "ready", protocol: "websocket" });
    expect(board.playerId).toBe(7);
    expect(board.online).toBe(2);
  });

  it("shows a draft relayed on the fast lane and counts it", async () => {
    const { session, board, join } = setup();
    session.start();
    const t = await join();
    const body = packStroke(packet({ strokeId: 3 }));
    const relayed = new Uint8Array([9, 0, ...body]);
    t.receiveFast(relayed);
    expect(board.drafts().map((d) => d.playerId)).toEqual([9]);
    expect(session.counters.fastReceived).toBe(1);
  });

  it("sends drafts on the fast lane and counts them", async () => {
    const { session, join } = setup();
    session.start();
    const t = await join();
    session.sendDraft(packet());
    expect(t.sentFast).toHaveLength(1);
    expect(session.counters.fastSent).toBe(1);
  });

  it("does nothing with a draft before it is connected", () => {
    const { session } = setup();
    session.sendDraft(packet());
    expect(session.counters.fastSent).toBe(0);
  });

  it("exposes the packet limits of the live connection only", async () => {
    const { session, join } = setup();
    expect(session.packetLimits()).toBeNull();
    session.start();
    await join();
    expect(session.packetLimits()).toEqual({ maxFast: 1024, maxInboundReliable: 65536 });
  });

  it("commits a stroke and resolves when the server announces it", async () => {
    const { session, board, join } = setup();
    session.start();
    const t = await join();
    board.applyOwnDraft(packet({ strokeId: 5 }));
    const done = session.commit(5, [packet({ status: "full", strokeId: 5 })]);
    await flush();
    const cmd = sentCommands(t).find((c) => c.type === "CommitStrokeCmd")!;
    reply(t, cmd.requestId, create(StrokeCommittedEvtSchema, { playerId: 7, stroke: packStroke(packet({ status: "full", strokeId: 5 })) }));
    await done;
    expect(board.drafts()).toHaveLength(0);
  });

  it("drops the own draft when the server refuses the stroke", async () => {
    const { session, board, join } = setup();
    session.start();
    const t = await join();
    board.applyOwnDraft(packet({ strokeId: 5 }));
    const done = session.commit(5, [packet({ status: "full", strokeId: 5 })]);
    const failed = expect(done).rejects.toBeInstanceOf(CommandRejectedError);
    await flush();
    const cmd = sentCommands(t).find((c) => c.type === "CommitStrokeCmd")!;
    reply(t, cmd.requestId, create(RejectedEvtSchema, { code: "stroke_too_large", message: "no room" }));
    await failed;
    expect(board.drafts()).toHaveLength(0);
  });

  it("keeps the own draft when no answer comes, and a late event still settles it", async () => {
    const { session, board, join } = setup();
    session.start();
    const t = await join();
    board.applyOwnDraft(packet({ strokeId: 5 }));
    const done = session.commit(5, [packet({ status: "full", strokeId: 5 })]);
    const failed = expect(done).rejects.toThrow();
    await vi.advanceTimersByTimeAsync(5001);
    await failed;
    expect(board.drafts()).toHaveLength(1);
    t.receiveReliable(
      toBinary(
        EnvelopeSchema,
        create(EnvelopeSchema, {
          payload: anyPack(StrokeCommittedEvtSchema, create(StrokeCommittedEvtSchema, { playerId: 7, stroke: packStroke(packet({ status: "full", strokeId: 5 })) })),
        }),
      ),
    );
    expect(board.drafts()).toHaveLength(0);
  });

  it("refuses to commit without a connection", async () => {
    const { session } = setup();
    await expect(session.commit(1, [packet()])).rejects.toThrow(/not connected/);
  });

  it("reconnects after the connection drops, with a growing pause, and joins again", async () => {
    const { session, board, transports, statuses, join, failNext, okNext } = setup();
    session.start();
    const first = await join();
    first.close();
    expect(board.playerId).toBeNull();
    expect(statuses.at(-1)).toMatchObject({ phase: "waiting", retryInMs: 1000 });

    failNext(new Error("down"));
    await vi.advanceTimersByTimeAsync(1000);
    expect(statuses.at(-1)).toMatchObject({ phase: "waiting", retryInMs: 2000 });

    okNext();
    await vi.advanceTimersByTimeAsync(2000);
    await join(8);
    expect(transports).toHaveLength(2);
    expect(board.playerId).toBe(8);
    expect(statuses.at(-1)).toMatchObject({ phase: "ready" });
  });

  it("starts the pause over after a successful connection", async () => {
    const { session, statuses, join, failNext } = setup();
    session.start();
    const t = await join();
    failNext(new Error("down"));
    t.close();
    await vi.advanceTimersByTimeAsync(1000);
    expect(statuses.at(-1)).toMatchObject({ phase: "waiting", retryInMs: 2000 });
  });

  it("gives up for good when the server refuses the token", async () => {
    const { session, statuses, failNext, transports } = setup();
    failNext(new FastAuthError(2, "token expired"));
    session.start();
    await flush();
    expect(statuses.at(-1)).toMatchObject({ phase: "failed" });
    await vi.advanceTimersByTimeAsync(60_000);
    expect(transports).toHaveLength(0);
    expect(statuses.filter((s) => s.phase === "connecting")).toHaveLength(1);
  });

  it("retries when the join gets no answer", async () => {
    const { session, statuses, transports } = setup();
    session.start();
    await flush();
    await vi.advanceTimersByTimeAsync(5001);
    expect(statuses.at(-1)).toMatchObject({ phase: "waiting" });
    await vi.advanceTimersByTimeAsync(1000);
    expect(transports).toHaveLength(2);
  });

  it("reconnects with the simulated block when asked, and closes the old connection", async () => {
    const { session, blockFlags, transports, join } = setup();
    session.start();
    const first = await join();
    const closed = vi.fn();
    first.onClose(closed);
    session.setWebTransportBlocked(true);
    await flush();
    expect(closed).toHaveBeenCalled();
    expect(blockFlags).toEqual([false, true]);
    await join();
    expect(transports).toHaveLength(2);
  });

  it("does not reconnect when the block flag stays the same", async () => {
    const { session, blockFlags, join } = setup();
    session.start();
    await join();
    session.setWebTransportBlocked(false);
    await flush();
    expect(blockFlags).toEqual([false]);
  });

  it("stops: closes the connection and never comes back", async () => {
    const { session, transports, statuses, join } = setup();
    session.start();
    const t = await join();
    const closed = vi.fn();
    t.onClose(closed);
    session.stop();
    expect(closed).toHaveBeenCalled();
    expect(statuses.at(-1)).toEqual({ phase: "idle" });
    await vi.advanceTimersByTimeAsync(60_000);
    expect(transports).toHaveLength(1);
  });

  it("hands a renewed token to the live connection", async () => {
    const { session, join, renew } = setup();
    session.start();
    const t = await join();
    renew("fresh-token");
    await flush();
    const env = fromBinary(EnvelopeSchema, t.sentReliable.at(-1)!);
    expect(env.requestId).toBe(0);
    expect(env.payload!.typeUrl).toContain("Reauth");
    expect(new TextDecoder().decode(anyUnpack(env.payload!, ReauthSchema)!.credentials)).toBe("fresh-token");
  });

  it("hands over a token that was renewed while the connection was opening", async () => {
    const { session, transports, renew } = setup();
    session.start();
    renew("fresh-token"); // lands before the connection is attached
    await flush();
    const types = sentCommands(transports[0]).map((c) => c.type);
    expect(types).toContain("Reauth");
  });

  it("stops listening for renewals when stopped", async () => {
    const { session, renewalListeners } = setup();
    session.start();
    expect(renewalListeners.size).toBe(1);
    session.stop();
    expect(renewalListeners.size).toBe(0);
  });

  it("ignores a connection that arrives after stop", async () => {
    const statuses: SessionStatus[] = [];
    let release!: (t: FakeFastTransport) => void;
    const slow = new Promise<FakeFastTransport>((r) => (release = r));
    const board = new BoardModel(() => 0);
    const late = new DrawSession({
      board,
      onStatus: (s) => statuses.push(s),
      onCredentialsRenewed: () => () => {},
      connect: () => slow,
    });
    late.start();
    late.stop();
    const t = new FakeFastTransport();
    const closed = vi.fn();
    t.onClose(closed);
    release(t);
    await flush();
    expect(closed).toHaveBeenCalled();
    expect(statuses.at(-1)).toEqual({ phase: "idle" });
  });

  it("follows the online count without firing watchOnline on relayed draft packets", async () => {
    const { session, board, join } = setup();
    const onlineWatcher = vi.fn();
    session.watchOnline(onlineWatcher);
    session.start();
    const t = await join();
    expect(session.online).toBe(2);
    expect(onlineWatcher).toHaveBeenCalledTimes(1);

    // Relayed drafts must never wake up online watchers.
    t.receiveFast(new Uint8Array([9, 0, ...packStroke(packet({ strokeId: 3 }))]));
    expect(onlineWatcher).toHaveBeenCalledTimes(1);

    t.receiveReliable(
      toBinary(EnvelopeSchema, create(EnvelopeSchema, { payload: anyPack(OnlineEvtSchema, create(OnlineEvtSchema, { count: 5 })) })),
    );
    expect(board.online).toBe(5);
    expect(session.online).toBe(5);
    expect(onlineWatcher).toHaveBeenCalledTimes(2);
  });

  describe("latency", () => {
    /** The server answers the last Ping the library sent. */
    function answerPing(transport: FakeFastTransport) {
      const id = sentCommands(transport).filter((c) => c.type === "Ping").at(-1)!.requestId;
      transport.receiveReliable(
        toBinary(EnvelopeSchema, create(EnvelopeSchema, { inReplyTo: id, payload: anyPack(PongSchema, create(PongSchema)) })),
      );
    }

    it("has no ping before a connection exists", () => {
      const { session } = setup();
      expect(session.latencyMs).toBeNull();
    });

    it("follows the ping of the live connection and tells the watchers", async () => {
      const { session, join } = setup();
      const watcher = vi.fn();
      session.watchLatency(watcher);
      session.start();
      const t = await join();
      expect(session.latencyMs).toBeNull();

      await vi.advanceTimersByTimeAsync(25);
      answerPing(t);
      await flush();
      expect(session.latencyMs).not.toBeNull();
      expect(watcher).toHaveBeenCalled();
    });

    it("forgets the ping when the connection drops and measures the new one after a reconnect", async () => {
      const { session, transports, join } = setup();
      session.start();
      const first = await join();
      answerPing(first);
      await flush();
      expect(session.latencyMs).not.toBeNull();

      const watcher = vi.fn();
      session.watchLatency(watcher);
      first.close();
      expect(session.latencyMs).toBeNull();
      expect(watcher).toHaveBeenCalled();

      await vi.advanceTimersByTimeAsync(1000);
      const second = await join(8);
      expect(transports).toHaveLength(2);
      expect(session.latencyMs).toBeNull();
      answerPing(second);
      await flush();
      expect(session.latencyMs).not.toBeNull();
    });

    it("ignores the ping of a connection that is gone", async () => {
      const { session, join } = setup();
      session.start();
      const first = await join();
      first.close();
      const watcher = vi.fn();
      session.watchLatency(watcher);
      await vi.advanceTimersByTimeAsync(10_000);
      expect(watcher).not.toHaveBeenCalled();
      expect(session.latencyMs).toBeNull();
    });

    it("stops telling the watcher once it unsubscribed", async () => {
      const { session, join } = setup();
      const watcher = vi.fn();
      const off = session.watchLatency(watcher);
      off();
      session.start();
      const t = await join();
      answerPing(t);
      await flush();
      expect(watcher).not.toHaveBeenCalled();
    });
  });
});
