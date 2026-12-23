import { Code, ConnectError, type Interceptor, type Transport } from "@connectrpc/connect";
import { createConnectTransport } from "@connectrpc/connect-web";
import { backendBaseUrl, type BackendKind } from "./backend";
import { userManager } from "@/auth/oidc";

export { backendBaseUrl, backendLabel, type BackendKind } from "./backend";

export type AccessTokenRenewal = () => Promise<unknown>;

// Adds the current access token and retries once after a silent refresh on unauthenticated.
function authInterceptor(renew: AccessTokenRenewal): Interceptor {
  return (next) => async (req) => {
    const attach = async () => {
      const user = await userManager.getUser();
      if (user?.access_token) {
        req.header.set("Authorization", `Bearer ${user.access_token}`);
      } else {
        req.header.delete("Authorization");
      }
    };

    await attach();
    try {
      return await next(req);
    } catch (error) {
      if (ConnectError.from(error).code !== Code.Unauthenticated) {
        throw error;
      }
      try {
        await renew();
      } catch {
        throw error;
      }
      await attach();
      return await next(req);
    }
  };
}

// Connect codec is chosen at build (or Vite start) via VITE_CONNECT_BINARY.
// Both Go and Rust servers accept JSON and binary; only the browser client needs this switch.
function useBinaryConnectFormat(): boolean {
  return import.meta.env.VITE_CONNECT_BINARY === "true";
}

/** Creates a Connect transport for either the Go (`/api/go`) or Rust (`/api/rust`) sandbox backend. */
export function createBackendTransport(
  kind: BackendKind,
  renew: AccessTokenRenewal = () => userManager.signinSilent(),
): Transport {
  return createConnectTransport({
    baseUrl: backendBaseUrl(kind),
    useBinaryFormat: useBinaryConnectFormat(),
    interceptors: [authInterceptor(renew)],
  });
}

/** Default Connect transport pointing at the Go backend. */
export function createSandboxTransport(renew: AccessTokenRenewal = () => userManager.signinSilent()): Transport {
  return createBackendTransport("go", renew);
}
