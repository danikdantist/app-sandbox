/** A round-trip time for the screen: "23 мс". Unknown (null) has no text, so the caller shows nothing. */
export function formatLatency(latencyMs: number | null): string | null {
  return latencyMs === null ? null : `${Math.round(latencyMs)} мс`;
}
