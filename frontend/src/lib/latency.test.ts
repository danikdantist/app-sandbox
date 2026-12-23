import { describe, expect, it } from "vitest";
import { formatLatency } from "./latency";

describe("formatLatency", () => {
  it("writes milliseconds", () => {
    expect(formatLatency(23)).toBe("23 мс");
    expect(formatLatency(0)).toBe("0 мс");
  });

  it("rounds", () => {
    expect(formatLatency(23.6)).toBe("24 мс");
  });

  it("has no text for an unknown value", () => {
    expect(formatLatency(null)).toBeNull();
  });
});
