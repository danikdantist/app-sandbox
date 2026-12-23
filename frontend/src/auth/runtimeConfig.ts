// The sandbox UI is built once and runs in every environment. The values that differ, the address of
// the SSO and the address of the WebSocket, are read at start from /config.json, which Caddy answers
// on the sandbox host.

/** The settings the page needs before it can sign anyone in. */
export class RuntimeConfig {
  private constructor(
    readonly ssoIssuer: string,
    readonly wsUrl: string,
  ) {}

  /** Validates the document once; everything after works with a valid object. */
  static parse(raw: unknown): RuntimeConfig {
    const fields = typeof raw === "object" && raw !== null ? (raw as Record<string, unknown>) : {};
    return new RuntimeConfig(
      RuntimeConfig.address(fields.ssoIssuer, "ssoIssuer", "https:").origin,
      RuntimeConfig.address(fields.wsUrl, "wsUrl", "wss:").href,
    );
  }

  /** Fetches and parses /config.json. A failure leaves a message on the page: the app cannot start without it. */
  static async load(): Promise<RuntimeConfig> {
    try {
      const response = await fetch("/config.json", { cache: "no-store" });
      if (!response.ok) {
        throw new Error(`config.json: HTTP ${response.status}`);
      }
      return RuntimeConfig.parse(await response.json());
    } catch (error) {
      const root = document.getElementById("root");
      if (root) {
        root.textContent = "Не удалось загрузить настройки приложения. Попробуйте позже.";
      }
      throw error;
    }
  }

  private static address(value: unknown, name: string, protocol: "https:" | "wss:"): URL {
    if (typeof value !== "string") {
      throw new Error(`config.json: ${name} is missing`);
    }
    const url = new URL(value);
    if (url.protocol !== protocol) {
      throw new Error(`config.json: ${name} must be a ${protocol.slice(0, -1)} address`);
    }
    return url;
  }
}
