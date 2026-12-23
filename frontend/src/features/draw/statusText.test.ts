import { describe, expect, it } from "vitest";
import { describeStatus, fallbackText } from "./statusText";

describe("statusText", () => {
  it("has a sentence for every fallback reason", () => {
    for (const reason of ["timeout", "error", "unsupported", "blocked-for-test", "server-disabled"] as const) {
      expect(fallbackText(reason).length).toBeGreaterThan(5);
    }
  });

  it("tells the pause before the next try", () => {
    expect(describeStatus({ phase: "waiting", attempt: 2, retryInMs: 2000, reason: "down" })).toContain("2 с");
  });

  it("counts attempts only after the first", () => {
    expect(describeStatus({ phase: "connecting", attempt: 1 })).not.toContain("попытка");
    expect(describeStatus({ phase: "connecting", attempt: 3 })).toContain("попытка 3");
  });
});
