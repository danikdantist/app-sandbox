export type BackendKind = "go" | "rust";

/** Base path proxied by Caddy (`handle_path /api/go/*` and `/api/rust/*`). */
export function backendBaseUrl(kind: BackendKind): string {
  return kind === "rust" ? "/api/rust" : "/api/go";
}

/** Human-readable backend label shown in UI controls and cards. */
export function backendLabel(kind: BackendKind): "Go" | "Rust" {
  return kind === "rust" ? "Rust" : "Go";
}
