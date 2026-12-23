import type { TokenSource } from "@dim/rt";
import type { UserManager } from "oidc-client-ts";

export type TokenRenewal = () => Promise<{ access_token: string } | null>;

/** Reads the access token of the signed-in user from oidc-client-ts and forwards its silent renewals. */
export class OidcTokenSource implements TokenSource {
  constructor(
    private readonly users: UserManager,
    /** When set, expired tokens are renewed under the shared tab lock instead of a bare signinSilent. */
    private readonly renew: TokenRenewal = () => this.users.signinSilent(),
  ) {}

  async current(): Promise<string | null> {
    const user = await this.users.getUser();
    if (!user) {
      return null;
    }
    if (!user.expired) {
      return user.access_token;
    }
    try {
      return (await this.renew())?.access_token ?? null;
    } catch {
      return null;
    }
  }

  onRenewed(listener: (token: string) => void): () => void {
    const handler = (user: { access_token: string }) => listener(user.access_token);
    this.users.events.addUserLoaded(handler);
    return () => this.users.events.removeUserLoaded(handler);
  }
}
