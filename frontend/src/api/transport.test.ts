import { describe, expect, it } from "vitest";
import { backendBaseUrl, backendLabel } from "./backend";

describe("backend routing helpers", () => {
  it("maps go and rust backends to distinct Caddy prefixes and labels", () => {
    expect(backendBaseUrl("go")).toBe("/api/go");
    expect(backendBaseUrl("rust")).toBe("/api/rust");
    expect(backendLabel("go")).toBe("Go");
    expect(backendLabel("rust")).toBe("Rust");
  });
});
