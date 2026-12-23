import { describe, expect, it, vi } from "vitest";
import {
  MAX_PROFILES_PER_CALL,
  createProfileBatcher,
  nicknameLabel,
  type ProfileSource,
} from "./profileBatch";

/** A fake GetProfiles that knows the nicknames in `known` and records every call. */
function fakeSource(known: Record<string, string> = {}) {
  const calls: string[][] = [];
  const source: ProfileSource = {
    getProfiles: vi.fn(async ({ userIds }: { userIds: string[] }) => {
      calls.push([...userIds]);
      return { profiles: userIds.map((userId) => ({ userId, nickname: known[userId] ?? "" })) };
    }),
  };
  return { source, calls };
}

describe("createProfileBatcher", () => {
  it("joins the loads of one tick into one call", async () => {
    const { source, calls } = fakeSource({ alice: "Alice", bob: "Bobby", carol: "Carol" });
    const batcher = createProfileBatcher(source);

    const names = await Promise.all([batcher.load("alice"), batcher.load("bob"), batcher.load("carol")]);

    expect(names).toEqual(["Alice", "Bobby", "Carol"]);
    expect(calls).toEqual([["alice", "bob", "carol"]]);
  });

  it("asks for a repeated id once and resolves every caller", async () => {
    const { source, calls } = fakeSource({ alice: "Alice" });
    const batcher = createProfileBatcher(source);

    const names = await Promise.all([batcher.load("alice"), batcher.load("alice")]);

    expect(names).toEqual(["Alice", "Alice"]);
    expect(calls).toEqual([["alice"]]);
  });

  it("sends separate calls for loads in different ticks", async () => {
    const { source, calls } = fakeSource({ alice: "Alice", bob: "Bobby" });
    const batcher = createProfileBatcher(source);

    await batcher.load("alice");
    await batcher.load("bob");

    expect(calls).toEqual([["alice"], ["bob"]]);
  });

  it("splits a large tick into calls of at most the server limit", async () => {
    const { source, calls } = fakeSource();
    const batcher = createProfileBatcher(source);
    const ids = Array.from({ length: MAX_PROFILES_PER_CALL * 2 + 50 }, (_, i) => `user-${i}`);

    await Promise.all(ids.map((id) => batcher.load(id)));

    expect(calls.map((c) => c.length)).toEqual([MAX_PROFILES_PER_CALL, MAX_PROFILES_PER_CALL, 50]);
    expect(calls.flat()).toEqual(ids);
  });

  it("resolves an id missing from the answer with an empty nickname", async () => {
    const { source } = fakeSource({});
    const batcher = createProfileBatcher(source);

    await expect(batcher.load("ghost")).resolves.toBe("");
  });

  it("rejects every caller of a failed call, so TanStack Query can retry them", async () => {
    const failing: ProfileSource = {
      getProfiles: vi.fn(async () => {
        throw new Error("network down");
      }),
    };
    const batcher = createProfileBatcher(failing);

    const results = await Promise.allSettled([batcher.load("alice"), batcher.load("bob")]);

    expect(results.map((r) => r.status)).toEqual(["rejected", "rejected"]);
  });
});

describe("nicknameLabel", () => {
  it("shows the nickname when there is one", () => {
    expect(nicknameLabel("3f2a9c1e-0000", "Alice")).toBe("Alice");
  });

  it("falls back to the first eight characters of the id", () => {
    expect(nicknameLabel("3f2a9c1e-0000-4444", "")).toBe("3f2a9c1e");
  });
});
