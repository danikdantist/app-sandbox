import { describe, expect, it } from "vitest";
import { RuntimeConfig } from "./runtimeConfig";

const valid = { ssoIssuer: "https://auth.localhost/", wsUrl: "wss://ws.localhost/ws" };

describe("RuntimeConfig.parse", () => {
  it("keeps the origin of the issuer and the full socket address", () => {
    const config = RuntimeConfig.parse(valid);
    expect(config.ssoIssuer).toBe("https://auth.localhost");
    expect(config.wsUrl).toBe("wss://ws.localhost/ws");
  });

  it("refuses a document without the socket address", () => {
    expect(() => RuntimeConfig.parse({ ssoIssuer: valid.ssoIssuer })).toThrow("wsUrl is missing");
  });

  it("refuses a plain ws address and a plain http issuer", () => {
    expect(() => RuntimeConfig.parse({ ...valid, wsUrl: "ws://ws.localhost/ws" })).toThrow("wsUrl must be a wss address");
    expect(() => RuntimeConfig.parse({ ...valid, ssoIssuer: "http://auth.localhost" })).toThrow("ssoIssuer must be a https address");
  });

  it("refuses something that is not an object", () => {
    expect(() => RuntimeConfig.parse(null)).toThrow("ssoIssuer is missing");
  });
});
