import { create, createRegistry } from "@bufbuild/protobuf";
import {
  CommandChannel,
  CommandRejectedError,
  FastAuthError,
  RejectedEvtSchema,
  type FallbackReason,
  type FastTransport,
} from "@dim/fast";
import {
  CommitStrokeCmdSchema,
  JoinCmdSchema,
  OnlineEvtSchema,
  SnapshotEvtSchema,
  StrokeCommittedEvtSchema,
} from "@/gen/sandbox/draw/v1/draw_pb";
import type { SnapshotData } from "./board";
import type { PacketLimits } from "./recorder";
import { packStroke, type StrokePacket } from "./strokeCodec";

const registry = createRegistry(
  JoinCmdSchema,
  CommitStrokeCmdSchema,
  SnapshotEvtSchema,
  StrokeCommittedEvtSchema,
  OnlineEvtSchema,
  RejectedEvtSchema,
);

export type SessionStatus =
  | { phase: "idle" }
  | { phase: "connecting"; attempt: number }
  | { phase: "ready"; protocol: "webtransport" | "websocket"; elapsedMs: number; fallbackReason?: FallbackReason }
  | { phase: "waiting"; attempt: number; retryInMs: number; reason: string }
  | { phase: "failed"; message: string };

export interface SessionCounters {
  fastSent: number;
  fastReceived: number;
  commandsSent: number;
  eventsReceived: number;
}

/** Board sink port fed by DrawSession; implemented by both HybridBoardSurface and BoardModel. */
export interface SessionBoardSink {
  applySnapshot(snapshot: SnapshotData): void | Promise<void>;
  applyCommitted(playerId: number, raw: Uint8Array): void;
  applyRelayedDraft(payload: Uint8Array): void;
  applyOnline?(count: number): void;
  disconnected(): void;
  discardOwnDraft?(strokeId: number): void;
}

export interface SessionDeps {
  /** Opens an authenticated transport. `simulateBlock` sends WebTransport to a black hole to test the fallback. */
  connect: (simulateBlock: boolean) => Promise<FastTransport>;
  board: SessionBoardSink;
  onStatus: (status: SessionStatus) => void;
  /**
   * Calls the listener with the credentials of every renewed access token. Returns the function that stops the
   * calls. The session hands them to its live connection, which would otherwise end when its token expires.
   */
  onCredentialsRenewed: (listener: (credentials: Uint8Array) => void) => () => void;
}

const RETRY_FIRST_MS = 1000;
const RETRY_MAX_MS = 10_000;

/**
 * One player's connection to the shared board: connect, join, relay drafts, commit strokes, reconnect.
 * The page talks to the session in drawing terms and never sees the transport or the envelopes.
 */
export class DrawSession {
  private transport: FastTransport | null = null;
  private channel: CommandChannel | null = null;
  private joined = false;
  private onlineCount = 0;
  private lastSnapshotApplied: Promise<void> | null = null;
  private generation = 0;
  private failures = 0; // failed attempts in a row
  private running = false;
  private blocked = false;
  private retryTimer: ReturnType<typeof setTimeout> | null = null;
  private stopRenewals: (() => void) | null = null;
  private renewalCount = 0;
  private latestCredentials: Uint8Array | null = null;
  private readonly counts: SessionCounters = { fastSent: 0, fastReceived: 0, commandsSent: 0, eventsReceived: 0 };
  private readonly latencyListeners = new Set<() => void>();
  private readonly onlineListeners = new Set<() => void>();
  private readonly joinedListeners = new Set<(strokes: readonly Uint8Array[]) => void>();

  constructor(private readonly deps: SessionDeps) {}

  get counters(): SessionCounters {
    return { ...this.counts };
  }

  /** Number of players currently on the board; notified only when the count itself changes. */
  get online(): number {
    return this.onlineCount;
  }

  watchOnline(listener: () => void): () => void {
    this.onlineListeners.add(listener);
    return () => this.onlineListeners.delete(listener);
  }

  /** True once a live transport has joined the board and applied its initial snapshot. */
  isReady(): boolean {
    return this.channel !== null && this.joined;
  }

  /** Subscribes to every completed board join, receiving the snapshot's raw strokes for commit reconciliation. */
  onJoined(listener: (strokes: readonly Uint8Array[]) => void): () => void {
    this.joinedListeners.add(listener);
    return () => this.joinedListeners.delete(listener);
  }

  /** The ping of the live connection in milliseconds, kept fresh by the fast library. Null while unknown. */
  get latencyMs(): number | null {
    return this.channel?.latencyMs ?? null;
  }

  /**
   * Calls the listener when `latencyMs` changes, including when a connection comes or goes (the channel is new
   * after every reconnect). Returns the function that stops the calls.
   */
  watchLatency(listener: () => void): () => void {
    this.latencyListeners.add(listener);
    return () => this.latencyListeners.delete(listener);
  }

  /** Limits the packets of this connection must fit. Null while not connected. */
  packetLimits(): PacketLimits | null {
    const limits = this.channel && this.transport?.limits;
    return limits ? { maxFast: limits.maxFast, maxInboundReliable: limits.maxInboundReliable } : null;
  }

  start(): void {
    if (this.running) return;
    this.running = true;
    this.failures = 0;
    this.stopRenewals = this.deps.onCredentialsRenewed((credentials) => this.renewCredentials(credentials));
    void this.run();
  }

  stop(): void {
    this.running = false;
    this.stopRenewals?.();
    this.stopRenewals = null;
    this.drop();
    this.deps.onStatus({ phase: "idle" });
  }

  /** Reconnects with or without a simulated WebTransport block, to watch the fallback happen. */
  setWebTransportBlocked(blocked: boolean): void {
    if (this.blocked === blocked) return;
    this.blocked = blocked;
    if (!this.running) return;
    this.drop();
    this.failures = 0;
    void this.run();
  }

  /** A draft packet on the fast lane. Dropped when there is no joined connection. */
  sendDraft(packet: StrokePacket): void {
    if (!this.channel || !this.joined) return;
    this.channel.sendFast(packStroke(packet));
    this.counts.fastSent++;
  }

  /** Sends pre-packed full stroke packets on the reliable command channel. */
  async commitRaw(packets: readonly Uint8Array[]): Promise<void> {
    const channel = this.channel;
    if (!channel || !this.joined) throw new Error("not connected");
    await Promise.all(
      packets.map((stroke) => {
        this.counts.commandsSent++;
        return channel.request(create(CommitStrokeCmdSchema, { stroke }), StrokeCommittedEvtSchema);
      }),
    );
  }

  /**
   * Saves a finished stroke. Resolves when the server announced it. Rejects with CommandRejectedError when the
   * server refused it (the draft is removed), or with another error when no answer came (the draft stays: the
   * stroke may still be committed, and the late event will replace it).
   */
  async commit(strokeId: number, packets: readonly StrokePacket[]): Promise<void> {
    if (!this.channel) throw new Error("not connected");
    try {
      await this.commitRaw(packets.map((packet) => packStroke(packet)));
    } catch (error) {
      if (error instanceof CommandRejectedError) this.deps.board.discardOwnDraft?.(strokeId);
      throw error;
    }
  }

  /** Hands renewed credentials to the live connection. A connection that is still opening gets them on attach. */
  private renewCredentials(credentials: Uint8Array): void {
    this.renewalCount++;
    this.latestCredentials = credentials;
    this.reauthenticate(credentials);
  }

  private reauthenticate(credentials: Uint8Array): void {
    this.channel?.reauthenticate(credentials).catch(() => {
      // The connection is going away: the reconnect reads the fresh token itself.
    });
  }

  private async run(): Promise<void> {
    const generation = ++this.generation;
    const renewalsBefore = this.renewalCount;
    this.deps.onStatus({ phase: "connecting", attempt: this.failures + 1 });

    let transport: FastTransport | null = null;
    try {
      transport = await this.deps.connect(this.blocked);
      if (generation !== this.generation) {
        transport.close();
        return;
      }
      this.attach(transport, generation);
      if (this.renewalCount !== renewalsBefore && this.latestCredentials) {
        // The token was renewed while this connection opened with the previous one.
        this.reauthenticate(this.latestCredentials);
      }
      const snapshot = await this.channel!.request(create(JoinCmdSchema), SnapshotEvtSchema);
      if (this.lastSnapshotApplied) {
        await this.lastSnapshotApplied;
      }
      if (generation !== this.generation) return;
      this.joined = true;
      this.failures = 0;
      const { protocol, connectInfo } = transport;
      this.deps.onStatus({
        phase: "ready",
        protocol,
        elapsedMs: connectInfo.elapsedMs,
        fallbackReason: connectInfo.fallbackReason,
      });
      for (const listener of [...this.joinedListeners]) listener(snapshot.strokes);
    } catch (error) {
      if (generation !== this.generation) return;
      this.detach();
      transport?.close();
      if (error instanceof FastAuthError) {
        this.running = false;
        this.deps.onStatus({ phase: "failed", message: error.message });
        return;
      }
      this.scheduleRetry(generation, error instanceof Error ? error.message : String(error));
    }
  }

  private attach(transport: FastTransport, generation: number): void {
    const channel = new CommandChannel(transport, registry);
    this.transport = transport;
    this.channel = channel;
    this.joined = false;
    this.lastSnapshotApplied = null;
    const { board } = this.deps;

    channel.onLatencyChange(() => this.notifyLatency(channel));

    channel.onEvent(SnapshotEvtSchema, (evt) => {
      this.counts.eventsReceived++;
      this.setOnline(evt.online);
      const applied = board.applySnapshot({ playerId: evt.playerId, online: evt.online, strokes: evt.strokes });
      this.lastSnapshotApplied = applied instanceof Promise ? applied : null;
    });
    channel.onEvent(StrokeCommittedEvtSchema, (evt) => {
      this.counts.eventsReceived++;
      board.applyCommitted(evt.playerId, evt.stroke);
    });
    channel.onEvent(OnlineEvtSchema, (evt) => {
      this.counts.eventsReceived++;
      this.setOnline(evt.count);
      board.applyOnline?.(evt.count);
    });
    channel.onFast((payload) => {
      this.counts.fastReceived++;
      board.applyRelayedDraft(payload);
    });
    transport.onClose((reason) => {
      if (this.transport !== transport) return; // closed on purpose, the connection was already dropped
      this.detach();
      board.disconnected();
      if (this.running) this.scheduleRetry(generation, reason || "connection closed");
    });
  }

  private scheduleRetry(generation: number, reason: string): void {
    if (!this.running || generation !== this.generation) return;
    this.failures++;
    const retryInMs = Math.min(RETRY_MAX_MS, RETRY_FIRST_MS * 2 ** (this.failures - 1));
    this.deps.onStatus({ phase: "waiting", attempt: this.failures, retryInMs, reason });
    this.retryTimer = setTimeout(() => {
      this.retryTimer = null;
      if (this.running && generation === this.generation) void this.run();
    }, retryInMs);
  }

  /** Forgets the current connection and any attempt in flight. */
  private drop(): void {
    this.generation++;
    if (this.retryTimer) clearTimeout(this.retryTimer);
    this.retryTimer = null;
    const transport = this.transport;
    this.detach();
    transport?.close();
    this.deps.board.disconnected();
  }

  private detach(): void {
    const hadLatency = this.latencyMs !== null;
    this.transport = null;
    this.channel = null;
    this.joined = false;
    this.lastSnapshotApplied = null;
    if (hadLatency) this.notifyLatency(null);
  }

  private setOnline(next: number): void {
    if (this.onlineCount === next) return;
    this.onlineCount = next;
    for (const listener of [...this.onlineListeners]) listener();
  }

  /** Tells the watchers, unless the news comes from a channel that is no longer the live one. */
  private notifyLatency(source: CommandChannel | null): void {
    if (source !== null && source !== this.channel) return;
    for (const listener of [...this.latencyListeners]) listener();
  }
}
