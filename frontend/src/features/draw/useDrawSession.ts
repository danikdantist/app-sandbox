import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import type { BackendKind } from "@/api/transport";
import { useBackendTransport } from "@/app/providers";
import { useAuth } from "@/auth/AuthProvider";
import { userManager } from "@/auth/oidc";
import { OidcTokenSource } from "@/realtime/oidc";
import { HybridBoardSurface, type BoardSurface } from "./boardSurface";
import { drawConnector } from "./connection";
import { DrawingController } from "./controller";
import { DrawSession, type SessionCounters, type SessionStatus } from "./session";
import { WetInkLayer } from "./wetInk";

const COUNTERS_REFRESH_MS = 500;

export interface DrawSessionView {
  surface: BoardSurface;
  ink: WetInkLayer;
  pen: DrawingController;
  status: SessionStatus;
  counters: SessionCounters;
  online: number;
  /** Ping of the fast channel in milliseconds, or null while unknown. */
  latencyMs: number | null;
  webTransportBlocked: boolean;
  setWebTransportBlocked: (blocked: boolean) => void;
}

/** One connection to the shared board for as long as the page (and chosen backend) stays mounted. */
export function useDrawSession(backend: BackendKind = "go"): DrawSessionView {
  const api = useBackendTransport(backend);
  const { renewAccessToken } = useAuth();
  const [status, setStatus] = useState<SessionStatus>({ phase: "idle" });
  const [blocked, setBlocked] = useState(false);

  // Built once per page. The Connect transport and the renewal function have a stable identity.
  const [parts] = useState(() => {
    const surface = new HybridBoardSurface();
    const ink = new WetInkLayer();
    const connector = drawConnector(api, new OidcTokenSource(userManager, () => renewAccessToken()));
    const session = new DrawSession({
      board: surface,
      onStatus: setStatus,
      connect: connector.connect,
      onCredentialsRenewed: connector.onCredentialsRenewed,
    });
    const pen = new DrawingController(session, surface, ink);
    return { surface, ink, connector, session, pen };
  });
  const { surface, ink, connector, session, pen } = parts;

  useEffect(() => {
    session.start();
    return () => {
      pen.reset();
      session.stop();
      surface.stop();
    };
  }, [session, pen, surface]);

  const [counters, setCounters] = useState<SessionCounters>(() => session.counters);
  useEffect(() => {
    const timer = setInterval(() => setCounters(session.counters), COUNTERS_REFRESH_MS);
    return () => clearInterval(timer);
  }, [session]);

  const online = useSyncExternalStore(
    useCallback((listener) => session.watchOnline(listener), [session]),
    () => session.online,
  );

  const latencyMs = useSyncExternalStore(
    useCallback((listener) => session.watchLatency(listener), [session]),
    () => session.latencyMs,
  );

  const setWebTransportBlocked = useCallback(
    (next: boolean) => {
      if (!next) connector.forgetWebTransportFailure();
      setBlocked(next);
      session.setWebTransportBlocked(next);
    },
    [connector, session],
  );

  return {
    surface,
    ink,
    pen,
    status,
    counters,
    online,
    latencyMs,
    webTransportBlocked: blocked,
    setWebTransportBlocked,
  };
}
