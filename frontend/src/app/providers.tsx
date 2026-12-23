import type { Transport } from "@connectrpc/connect";
import { TransportProvider } from "@connectrpc/connect-query";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createContext, useContext, useMemo, type ReactNode } from "react";
import { createBackendTransport, type BackendKind } from "@/api/transport";
import { useAuth } from "@/auth/AuthProvider";

interface BackendRegistry {
  transports: Record<BackendKind, Transport>;
  queryClients: Record<BackendKind, QueryClient>;
}

function makeQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: {
        retry: false,
        refetchOnWindowFocus: false,
      },
    },
  });
}

const queryClients: Record<BackendKind, QueryClient> = {
  go: makeQueryClient(),
  rust: makeQueryClient(),
};

const BackendRegistryContext = createContext<BackendRegistry | null>(null);

/** Returns the stable Connect transport targeting either the Go or Rust backend. */
export function useBackendTransport(kind: BackendKind): Transport {
  const registry = useContext(BackendRegistryContext);
  if (!registry) {
    throw new Error("useBackendTransport must be used inside AppProviders");
  }
  return registry.transports[kind];
}

/**
 * Switches the active Connect transport and React Query cache for a subtree.
 * Isolating query caches per backend guarantees `/go` and `/rust` (or Go/Rust on `/chat`) never mix cached answers.
 */
export function BackendTransportScope({ backend, children }: { backend: BackendKind; children: ReactNode }) {
  const registry = useContext(BackendRegistryContext);
  if (!registry) {
    throw new Error("BackendTransportScope must be used inside AppProviders");
  }
  return (
    <QueryClientProvider client={registry.queryClients[backend]}>
      <TransportProvider transport={registry.transports[backend]}>{children}</TransportProvider>
    </QueryClientProvider>
  );
}

// Query + Connect transports for every page that talks to the sandbox APIs (defaults to Go).
export function AppProviders({ children }: { children: ReactNode }) {
  const { renewAccessToken } = useAuth();
  const registry = useMemo<BackendRegistry>(
    () => ({
      transports: {
        go: createBackendTransport("go", () => renewAccessToken()),
        rust: createBackendTransport("rust", () => renewAccessToken()),
      },
      queryClients,
    }),
    [renewAccessToken],
  );

  return (
    <BackendRegistryContext.Provider value={registry}>
      <QueryClientProvider client={registry.queryClients.go}>
        <TransportProvider transport={registry.transports.go}>{children}</TransportProvider>
      </QueryClientProvider>
    </BackendRegistryContext.Provider>
  );
}
