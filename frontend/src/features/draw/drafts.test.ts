import { describe, expect, it } from "vitest";
import { DraftStore } from "./drafts";
import { packet } from "./testkit";

function setup() {
  let now = 0;
  const store = new DraftStore(() => now, 1000);
  return { store, advance: (ms: number) => (now += ms) };
}

describe("DraftStore", () => {
  it("builds a draft from start and move packets, joining on the repeated point", () => {
    const { store } = setup();
    store.apply(1, packet({ status: "start", seq: 1, points: [{ x: 1, y: 1 }] }));
    store.apply(1, packet({ status: "move", seq: 2, points: [{ x: 1, y: 1 }, { x: 5, y: 5 }] }));
    store.apply(1, packet({ status: "end", seq: 3, points: [{ x: 5, y: 5 }, { x: 9, y: 9 }] }));
    expect(store.list()[0].points).toEqual([{ x: 1, y: 1 }, { x: 5, y: 5 }, { x: 9, y: 9 }]);
  });

  it("drops a packet that is older than the last one applied", () => {
    const { store } = setup();
    store.apply(1, packet({ seq: 5, points: [{ x: 0, y: 0 }, { x: 4, y: 4 }] }));
    expect(store.apply(1, packet({ seq: 4, points: [{ x: 4, y: 4 }, { x: 8, y: 8 }] }))).toBe(false);
    expect(store.apply(1, packet({ seq: 5, points: [{ x: 4, y: 4 }, { x: 8, y: 8 }] }))).toBe(false);
    expect(store.list()[0].points).toHaveLength(2);
  });

  it("accepts a newer sequence number after the counter wrapped", () => {
    const { store } = setup();
    store.apply(1, packet({ seq: 65535, points: [{ x: 0, y: 0 }, { x: 1, y: 1 }] }));
    expect(store.apply(1, packet({ seq: 2, points: [{ x: 1, y: 1 }, { x: 2, y: 2 }] }))).toBe(true);
  });

  it("starts a draft from a move packet when the start was lost", () => {
    const { store } = setup();
    expect(store.apply(2, packet({ status: "move", seq: 7 }))).toBe(true);
    expect(store.size).toBe(1);
  });

  it("keeps drafts of different players apart even with the same stroke id", () => {
    const { store } = setup();
    store.apply(1, packet({ strokeId: 3 }));
    store.apply(2, packet({ strokeId: 3 }));
    expect(store.size).toBe(2);
  });

  it("does not bring a committed stroke back from a late draft packet", () => {
    const { store } = setup();
    store.apply(1, packet({ seq: 1 }));
    expect(store.forget(1, 1)).toBe(true);
    expect(store.size).toBe(0);
    expect(store.apply(1, packet({ seq: 2 }))).toBe(false);
    expect(store.size).toBe(0);
  });

  it("lets a discarded stroke be drawn again", () => {
    const { store } = setup();
    store.apply(1, packet({ seq: 1 }));
    store.discard(1, 1);
    expect(store.apply(1, packet({ status: "start", seq: 1 }))).toBe(true);
  });

  it("ignores a full packet: it is not a draft", () => {
    const { store } = setup();
    expect(store.apply(1, packet({ status: "full" }))).toBe(false);
  });

  it("purges drafts nobody updated within the time to live", () => {
    const { store, advance } = setup();
    store.apply(1, packet({ strokeId: 1 }));
    advance(800);
    store.apply(2, packet({ strokeId: 1 }));
    advance(400);
    expect(store.purgeStale()).toBe(1);
    expect(store.list().map((d) => d.playerId)).toEqual([2]);
  });

  it("keeps only the most recent committed ids per player", () => {
    const { store } = setup();
    for (let i = 0; i < 300; i++) store.forget(1, i);
    expect(store.apply(1, packet({ strokeId: 0 }))).toBe(true); // forgotten long ago for player 1
    expect(store.apply(1, packet({ strokeId: 299 }))).toBe(false);
  });

  it("isolates tombstones per player so 100 active players do not evict player 1's committed stroke", () => {
    const { store } = setup();
    store.forget(1, 42);
    for (let player = 2; player <= 120; player++) {
      for (let stroke = 1; stroke <= 10; stroke++) {
        store.forget(player, stroke);
      }
    }
    expect(store.apply(1, packet({ strokeId: 42, seq: 9 }))).toBe(false);
  });
});
