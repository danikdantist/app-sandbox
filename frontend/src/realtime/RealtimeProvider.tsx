import { createContext, useContext, useEffect, useMemo, useSyncExternalStore, type ReactNode } from "react";
import { runtimeConfig } from "@/auth/config";
import { useAuth } from "@/auth/AuthProvider";
import { userManager } from "@/auth/oidc";
import { RealtimeClient, type ConnectionState } from "@dim/rt";
import { OidcTokenSource } from "./oidc";

const RealtimeContext = createContext<RealtimeClient | null>(null);

/** Keeps one socket open while somebody is signed in and closes it on sign-out. */
export function RealtimeProvider({ children }: { children: ReactNode }) {
  const { user, renewAccessToken } = useAuth();
  const signedIn = Boolean(user);
  const client = useMemo(
    () =>
      new RealtimeClient({
        url: runtimeConfig.wsUrl,
        tokens: new OidcTokenSource(userManager, () => renewAccessToken()),
        clientVersion: "app-sandbox",
      }),
    [renewAccessToken],
  );

  useEffect(() => {
    if (!signedIn) {
      return;
    }
    client.start();
    return () => client.stop();
  }, [client, signedIn]);

  return <RealtimeContext.Provider value={client}>{children}</RealtimeContext.Provider>;
}

export function useRealtime(): RealtimeClient {
  const client = useContext(RealtimeContext);
  if (!client) {
    throw new Error("useRealtime must be used inside RealtimeProvider");
  }
  return client;
}

/** The state of the socket; the component renders again when it changes. */
export function useConnectionState(): ConnectionState {
  const client = useRealtime();
  return useSyncExternalStore(
    (listener) => client.onStateChange(listener),
    () => client.state,
  );
}

/** The round-trip time of the socket in milliseconds, or null while unknown; renders again when it changes. */
export function useConnectionLatency(): number | null {
  const client = useRealtime();
  return useSyncExternalStore(
    (listener) => client.onLatencyChange(listener),
    () => client.latencyMs,
  );
}
