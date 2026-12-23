import { InMemoryWebStorage, UserManager, WebStorageStateStore } from "oidc-client-ts";
import { runtimeConfig } from "./config";

// The SSO issuer comes from /config.json at start (see RuntimeConfig).
export const SSO_ISSUER = runtimeConfig.ssoIssuer;
// The audiences one access token is asked for, separated by a space: the sandbox API checks the first,
// ws-common checks the second.
export const API_AUDIENCE = "api://app-sandbox api://ws";

// The SSO pages the sandbox links to.
export const SSO_ACCOUNT_URL = `${SSO_ISSUER}/account`;

// A sign-in request with this parameter makes the SSO show the list of accounts instead of
// "continue as the signed-in user". Hydra keeps unknown parameters in the request URL, where the SSO reads it.
export const ACCOUNT_CHOICE_PARAM = { dim_account: "choose" } as const;

// Tokens live only in memory: a reload gets a new token from the SSO session, without a password.
// The state and the PKCE verifier must survive the redirect to the SSO, so they go to sessionStorage.
export const userManager = new UserManager({
  authority: SSO_ISSUER,
  client_id: "app-sandbox",
  redirect_uri: `${window.location.origin}/callback`,
  post_logout_redirect_uri: `${window.location.origin}/`,
  response_type: "code",
  scope: "openid profile email offline_access",
  extraQueryParams: { audience: API_AUDIENCE },
  extraTokenParams: { audience: API_AUDIENCE },
  userStore: new WebStorageStateStore({ store: new InMemoryWebStorage() }),
  stateStore: new WebStorageStateStore({ store: window.sessionStorage }),
  automaticSilentRenew: false,
  loadUserInfo: false,
});
