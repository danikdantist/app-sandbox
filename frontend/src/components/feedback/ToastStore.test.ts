import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ToastStore } from "./ToastStore";

describe("ToastStore", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("shows toasts in order and tells its subscribers", () => {
    const store = new ToastStore();
    const listener = vi.fn();
    store.subscribe(listener);
    store.show("one");
    store.show("two");
    expect(store.snapshot().map((item) => item.text)).toEqual(["one", "two"]);
    expect(listener).toHaveBeenCalledTimes(2);
  });

  it("removes a toast after its lifetime", () => {
    const store = new ToastStore(1000);
    store.show("gone soon");
    vi.advanceTimersByTime(999);
    expect(store.snapshot()).toHaveLength(1);
    vi.advanceTimersByTime(1);
    expect(store.snapshot()).toHaveLength(0);
  });

  it("dismisses one toast and keeps the others; the snapshot changes only when something changed", () => {
    const store = new ToastStore();
    store.show("a");
    store.show("b");
    const [first] = store.snapshot();
    store.dismiss(first.id);
    expect(store.snapshot().map((item) => item.text)).toEqual(["b"]);

    const before = store.snapshot();
    store.dismiss(first.id);
    expect(store.snapshot()).toBe(before);
  });
});
