import { User, type UserManager } from "oidc-client-ts";

/** The part of BroadcastChannel that the coordinator uses. Tests pass a mock. */
export interface BroadcastChannelLike {
  postMessage(data: unknown): void;
  close(): void;
  onmessage: ((event: MessageEvent) => void) | null;
}

type WireMessage =
  | { type: "request"; tabId: string }
  | { type: "offer"; tabId: string; user: string }
  | { type: "renewed"; tabId: string; user: string }
  | { type: "cleared"; tabId: string }
  | { type: "bye"; tabId: string };

export type TabTokenCoordinatorOptions = {
  channelName: string;
  lockName: string;
  users: UserManager;
  /** How long to wait for another tab to offer a user after request. */
  handoffMs?: number;
  /** Refresh starts this many ms before expires_at, plus a random jitter. */
  leadMs?: number;
  jitterMs?: number;
  random?: () => number;
  now?: () => number;
  createChannel?: (name: string) => BroadcastChannelLike;
  /** Runs the critical section under a named lock. Defaults to navigator.locks when present. */
  requestLock?: (name: string, run: () => Promise<void>) => Promise<void>;
};

/**
 * Keeps one access/refresh pair across the tabs of this origin: a new tab asks for the current user
 * over BroadcastChannel, and only one tab at a time renews it under navigator.locks.
 * Tokens stay in the process memory of each tab; nothing is written to disk.
 */
export class TabTokenCoordinator {
  private readonly channelName: string;
  private readonly lockName: string;
  private readonly users: UserManager;
  private readonly handoffMs: number;
  private readonly leadMs: number;
  private readonly jitterMs: number;
  private readonly random: () => number;
  private readonly now: () => number;
  private readonly createChannel: (name: string) => BroadcastChannelLike;
  private readonly requestLock: (name: string, run: () => Promise<void>) => Promise<void>;

  private readonly tabId = crypto.randomUUID();
  private readonly peers = new Set<string>();
  private channel: BroadcastChannelLike | null = null;
  private refreshTimer: ReturnType<typeof setTimeout> | undefined;
  private running = false;
  private alone = true;

  constructor(options: TabTokenCoordinatorOptions) {
    this.channelName = options.channelName;
    this.lockName = options.lockName;
    this.users = options.users;
    this.handoffMs = options.handoffMs ?? 80;
    this.leadMs = options.leadMs ?? 30_000;
    this.jitterMs = options.jitterMs ?? 20_000;
    this.random = options.random ?? Math.random;
    this.now = options.now ?? Date.now;
    this.createChannel = options.createChannel ?? defaultChannel;
    this.requestLock = options.requestLock ?? defaultLock;
  }

  /** True when no other tab answered the handoff request. */
  isAlone(): boolean {
    return this.alone;
  }

  /** Opens the channel, asks neighbours for a user, and schedules refresh. */
  async start(): Promise<void> {
    if (this.running) {
      return;
    }
    this.running = true;
    try {
      this.channel = this.createChannel(this.channelName);
    } catch {
      this.channel = null;
    }
    if (this.channel) {
      this.channel.onmessage = (event) => void this.onMessage(event.data);
      this.post({ type: "request", tabId: this.tabId });
      await sleep(this.handoffMs);
    }
    const local = await this.users.getUser();
    this.alone = this.peers.size === 0;
    if (local) {
      this.scheduleRefresh(local);
    }
    this.users.events.addUserLoaded(this.onUserLoaded);
    this.users.events.addUserUnloaded(this.onUserUnloaded);
    if (typeof window !== "undefined") {
      window.addEventListener("pagehide", this.onPageHide);
    }
  }

  stop(): void {
    if (!this.running) {
      return;
    }
    this.running = false;
    clearTimeout(this.refreshTimer);
    this.users.events.removeUserLoaded(this.onUserLoaded);
    this.users.events.removeUserUnloaded(this.onUserUnloaded);
    if (typeof window !== "undefined") {
      window.removeEventListener("pagehide", this.onPageHide);
    }
    this.post({ type: "bye", tabId: this.tabId });
    this.channel?.close();
    this.channel = null;
    this.peers.clear();
  }

  /** Tells the other tabs to drop their user. Call before removeUser on sign-out. */
  announceCleared(): void {
    this.post({ type: "cleared", tabId: this.tabId });
  }

  /**
   * Renews the access token under the shared lock. Safe to call from several tabs at once:
   * only one talks to the SSO, the others pick up the result from memory / the channel.
   */
  async renewAccessToken(): Promise<User | null> {
    let result: User | null = null;
    await this.requestLock(this.lockName, async () => {
      const current = await this.users.getUser();
      if (current && !current.expired && (current.expires_in ?? 0) > this.leadMs / 1000 / 2) {
        result = current;
        return;
      }
      try {
        result = await this.users.signinSilent();
      } catch {
        result = null;
      }
      if (result) {
        this.post({ type: "renewed", tabId: this.tabId, user: result.toStorageString() });
      }
    });
    return result;
  }

  private onUserLoaded = (user: User): void => {
    this.scheduleRefresh(user);
    // A local sign-in or silent renew already raised the event; neighbours need the wire copy.
    this.post({ type: "renewed", tabId: this.tabId, user: user.toStorageString() });
  };

  private onUserUnloaded = (): void => {
    clearTimeout(this.refreshTimer);
  };

  private onPageHide = (): void => {
    this.post({ type: "bye", tabId: this.tabId });
    // Only the last tab revokes: otherwise a shared refresh token would kill the other tabs.
    if (this.peers.size === 0) {
      void this.users.revokeTokens(["refresh_token"]).catch(() => undefined);
    }
  };

  private async onMessage(raw: unknown): Promise<void> {
    const message = parseMessage(raw);
    if (!message || message.tabId === this.tabId) {
      return;
    }
    this.peers.add(message.tabId);
    this.alone = false;

    switch (message.type) {
      case "request": {
        const user = await this.users.getUser();
        if (user && !user.expired) {
          this.post({ type: "offer", tabId: this.tabId, user: user.toStorageString() });
        }
        break;
      }
      case "offer":
      case "renewed": {
        const mine = await this.users.getUser();
        const incoming = User.fromStorageString(message.user);
        if (!shouldTakeIncoming(mine, incoming, this.now())) {
          break;
        }
        await this.users.storeUser(incoming);
        await this.users.getUser(true);
        this.scheduleRefresh(incoming);
        break;
      }
      case "cleared": {
        clearTimeout(this.refreshTimer);
        await this.users.removeUser();
        break;
      }
      case "bye": {
        this.peers.delete(message.tabId);
        this.alone = this.peers.size === 0;
        break;
      }
    }
  }

  private scheduleRefresh(user: User): void {
    clearTimeout(this.refreshTimer);
    const expiresAtMs = (user.expires_at ?? 0) * 1000;
    if (!expiresAtMs) {
      return;
    }
    const delay = Math.max(0, expiresAtMs - this.now() - this.leadMs + this.random() * this.jitterMs);
    this.refreshTimer = setTimeout(() => {
      void this.renewAccessToken().then((renewed) => {
        if (!renewed) {
          // The refresh failed: drop the user so RequireAuth sends the tab to the SSO.
          void this.users.removeUser();
        }
      });
    }, delay);
  }

  private post(message: WireMessage): void {
    try {
      this.channel?.postMessage(message);
    } catch {
      // The channel can be closed while a timer still fires.
    }
  }
}

function shouldTakeIncoming(mine: User | null, incoming: User, nowMs: number): boolean {
  if (incoming.expired) {
    return false;
  }
  if (!mine) {
    return true;
  }
  const mineExp = (mine.expires_at ?? 0) * 1000;
  const incomingExp = (incoming.expires_at ?? 0) * 1000;
  // Prefer the token that lasts longer; ignore a stale echo of our own renew.
  return incomingExp > mineExp && incomingExp > nowMs;
}

function parseMessage(raw: unknown): WireMessage | null {
  if (typeof raw !== "object" || raw === null) {
    return null;
  }
  const value = raw as Record<string, unknown>;
  if (typeof value.tabId !== "string" || typeof value.type !== "string") {
    return null;
  }
  switch (value.type) {
    case "request":
    case "cleared":
    case "bye":
      return { type: value.type, tabId: value.tabId };
    case "offer":
    case "renewed":
      return typeof value.user === "string" ? { type: value.type, tabId: value.tabId, user: value.user } : null;
    default:
      return null;
  }
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function defaultChannel(name: string): BroadcastChannelLike {
  return new BroadcastChannel(name);
}

async function defaultLock(name: string, run: () => Promise<void>): Promise<void> {
  const locks = typeof navigator !== "undefined" ? navigator.locks : undefined;
  if (!locks?.request) {
    await run();
    return;
  }
  await locks.request(name, run);
}
