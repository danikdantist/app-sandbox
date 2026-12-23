import { FastConnector } from "@dim/fast";
import { endpointsFromConnect } from "@dim/fast/connect";
import type { Transport } from "@connectrpc/connect";
import type { OidcTokenSource } from "@/realtime/oidc";

const textEncoder = new TextEncoder();

/**
 * How the draw page opens its fast transport: endpoints from the Connect API, the access token of the signed-in
 * user as credentials (read again on every attempt, so a reconnect uses a fresh one). A renewed token is offered
 * to the live connection through `onCredentialsRenewed`, so it outlives the token it opened with.
 */
export function drawConnector(api: Transport, tokens: Pick<OidcTokenSource, "current" | "onRenewed">) {
  const connector = new FastConnector();
  const endpoints = endpointsFromConnect(api);
  return {
    connect: (simulateWebTransportBlock: boolean) =>
      connector.connect({
        endpoints,
        credentials: async () => {
          const token = await tokens.current();
          if (!token) throw new Error("not signed in");
          return textEncoder.encode(token);
        },
        simulateWebTransportBlock,
      }),
    /** Calls the listener with the credentials of every renewed token. Returns the function that stops the calls. */
    onCredentialsRenewed: (listener: (credentials: Uint8Array) => void) =>
      tokens.onRenewed((token) => listener(textEncoder.encode(token))),
    /** The next connect tries WebTransport again even if it failed a moment ago. */
    forgetWebTransportFailure: () => connector.forgetWebTransportFailure(),
  };
}
