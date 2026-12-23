import { User } from "oidc-client-ts";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { TabTokenCoordinator, type BroadcastChannelLike } from "./TabTokenCoordinator";

type Listener = (event: MessageEvent) => void;

/** In-memory BroadcastChannel shared by all constructors with the same name. */
class Hub {
  private readonly rooms = new Map<string, Set<FakeChannel>>();

  open(name: string): FakeChannel {
    const channel = new FakeChannel(name, this);
    const room = this.rooms.get(name) ?? new Set();
    room.add(channel);
    this.rooms.set(name, room);
    return channel;
  }

  publish(from: FakeChannel, data: unknown): void {
    for (const peer of this.rooms.get(from.name) ?? []) {
      if (peer !== from) {
        peer.deliver(data);
      }
    }
  }

  close(channel: FakeChannel): void {
    this.rooms.get(channel.name)?.delete(channel);
  }
}

class FakeChannel implements BroadcastChannelLike {
  onmessage: Listener | null = null;

  constructor(
    readonly name: string,
    private readonly hub: Hub,
  ) {}

  postMessage(data: unknown): void {
    this.hub.publish(this, data);
  }

  close(): void {
    this.hub.close(this);
  }

  deliver(data: unknown): void {
    this.onmessage?.(new MessageEvent("message", { data }));
  }
}

function makeUser(expiresInSeconds: number, access = "access-a"): User {
  return new User({
    access_token: access,
    token_type: "Bearer",
    profile: { sub: "user-1" } as User["profile"],
    expires_at: Math.floor(Date.now() / 1000) + expiresInSeconds,
    session_state: null,
  });
}

type FakeUsers = {
  getUser: ReturnType<typeof vi.fn>;
  storeUser: ReturnType<typeof vi.fn>;
  removeUser: ReturnType<typeof vi.fn>;
  signinSilent: ReturnType<typeof vi.fn>;
  revokeTokens: ReturnType<typeof vi.fn>;
  events: {
    addUserLoaded: (cb: (user: User) => void) => void;
    removeUserLoaded: (cb: (user: User) => void) => void;
    addUserUnloaded: (cb: () => void) => void;
    removeUserUnloaded: (cb: () => void) => void;
  };
  _loaded: Set<(user: User) => void>;
  _raiseLoaded: (user: User) => void;
};

function fakeUserManager(initial: User | null = null): FakeUsers {
  let stored = initial;
  const loaded = new Set<(user: User) => void>();
  const unloaded = new Set<() => void>();
  return {
    _loaded: loaded,
    _raiseLoaded: (user) => {
      for (const cb of loaded) cb(user);
    },
    getUser: vi.fn(async (raiseEvent?: boolean) => {
      if (stored && raiseEvent) {
        for (const cb of loaded) cb(stored);
      }
      return stored;
    }),
    storeUser: vi.fn(async (user: User | null) => {
      stored = user;
    }),
    removeUser: vi.fn(async () => {
      stored = null;
      for (const cb of unloaded) cb();
    }),
    signinSilent: vi.fn(async () => {
      const next = makeUser(900, `access-${signinSilentCalls++}`);
      stored = next;
      for (const cb of loaded) cb(next);
      return next;
    }),
    revokeTokens: vi.fn(async () => undefined),
    events: {
      addUserLoaded: (cb) => loaded.add(cb),
      removeUserLoaded: (cb) => loaded.delete(cb),
      addUserUnloaded: (cb) => unloaded.add(cb),
      removeUserUnloaded: (cb) => unloaded.delete(cb),
    },
  };
}

let signinSilentCalls = 0;

describe("TabTokenCoordinator", () => {
  let hub: Hub;
  let now: number;

  beforeEach(() => {
    vi.useFakeTimers();
    hub = new Hub();
    now = 1_000_000_000_000;
    signinSilentCalls = 0;
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  function start(users: FakeUsers, extras: Partial<ConstructorParameters<typeof TabTokenCoordinator>[0]> = {}) {
    const coordinator = new TabTokenCoordinator({
      channelName: "dim:auth:test",
      lockName: "lock",
      users: users as never,
      handoffMs: 50,
      leadMs: 30_000,
      jitterMs: 0,
      random: () => 0,
      now: () => now,
      createChannel: (name) => hub.open(name),
      requestLock: async (_name, run) => run(),
      ...extras,
    });
    return coordinator;
  }

  async function boot(coordinator: TabTokenCoordinator): Promise<void> {
    const started = coordinator.start();
    await vi.advanceTimersByTimeAsync(50);
    await started;
  }

  it("gives a second tab the user without calling signinSilent", async () => {
    const firstUsers = fakeUserManager(makeUser(600, "shared"));
    const secondUsers = fakeUserManager(null);

    const first = start(firstUsers);
    await boot(first);

    const second = start(secondUsers);
    await boot(second);

    expect(secondUsers.signinSilent).not.toHaveBeenCalled();
    expect(secondUsers.storeUser).toHaveBeenCalled();
    const stored = secondUsers.storeUser.mock.calls[0][0] as User;
    expect(stored.access_token).toBe("shared");
    first.stop();
    second.stop();
  });

  it("runs only one silent renew under the lock when two tabs race", async () => {
    let lockDepth = 0;
    let maxDepth = 0;
    let chain: Promise<void> = Promise.resolve();
    const requestLock = (name: string, run: () => Promise<void>) => {
      void name;
      const next = chain.then(async () => {
        lockDepth += 1;
        maxDepth = Math.max(maxDepth, lockDepth);
        try {
          await run();
        } finally {
          lockDepth -= 1;
        }
      });
      chain = next.catch(() => undefined);
      return next;
    };

    // Short lived: both tabs decide a renew is due; after the first wins, the second sees a fresh token.
    const shared = makeUser(10, "soon");
    const usersA = fakeUserManager(shared);
    const usersB = fakeUserManager(User.fromStorageString(shared.toStorageString()));

    const a = start(usersA, { requestLock, leadMs: 60_000, jitterMs: 0 });
    const b = start(usersB, { requestLock, leadMs: 60_000, jitterMs: 0 });
    await boot(a);
    await boot(b);

    const renewA = a.renewAccessToken();
    const renewB = b.renewAccessToken();
    await Promise.all([renewA, renewB]);

    expect(usersA.signinSilent.mock.calls.length + usersB.signinSilent.mock.calls.length).toBe(1);
    expect(maxDepth).toBe(1);
    a.stop();
    b.stop();
  });

  it("clears every tab when one announces cleared", async () => {
    const firstUsers = fakeUserManager(makeUser(600));
    const secondUsers = fakeUserManager(null);
    const first = start(firstUsers);
    await boot(first);
    const second = start(secondUsers);
    await boot(second);

    first.announceCleared();
    // Delivery is sync in the hub.
    expect(secondUsers.removeUser).toHaveBeenCalled();
    first.stop();
    second.stop();
  });

  it("falls back to a solo tab when BroadcastChannel is missing", async () => {
    const users = fakeUserManager(makeUser(600));
    const coordinator = start(users, {
      createChannel: () => {
        throw new Error("no channel");
      },
    });
    await boot(coordinator);
    expect(coordinator.isAlone()).toBe(true);
    expect(users.signinSilent).not.toHaveBeenCalled();
    coordinator.stop();
  });
});
