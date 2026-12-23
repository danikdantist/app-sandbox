import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { User } from "oidc-client-ts";
import { ACCOUNT_CHOICE_PARAM, API_AUDIENCE, userManager } from "./oidc";
import { TabTokenCoordinator } from "./TabTokenCoordinator";

type AuthValue = {
  // undefined while the stored session is being read, null when nobody is signed in.
  user: User | null | undefined;
  // confirm asks the SSO to show the signed-in account instead of passing through silently,
  // so the user can confirm it or pick another one.
  signIn: (returnTo: string, options?: { confirm?: boolean }) => Promise<void>;
  // Ends the SSO session as well, then returns to the sandbox start page.
  signOutEverywhere: () => Promise<void>;
  // Drops the local tokens and opens the SSO list of accounts, where another account can be chosen.
  switchUser: () => Promise<void>;
  // Drops the local tokens and returns to the sandbox start page. The SSO session stays, so
  // other applications and the next sign-in here are not affected.
  leaveApp: () => Promise<void>;
  // True from the moment sign-out or a user switch starts until the browser leaves the page.
  signingOut: boolean;
  /** Renews the access token under the shared tab lock. Used by the realtime client and Connect. */
  renewAccessToken: () => Promise<User | null>;
};

const AuthContext = createContext<AuthValue | null>(null);

const CHANNEL_NAME = "dim:auth:app-sandbox";
const LOCK_NAME = "dim:auth-refresh:app-sandbox";

export function AuthProvider({ children }: { children: ReactNode }) {
  const [user, setUser] = useState<User | null | undefined>(undefined);
  const [signingOut, setSigningOut] = useState(false);
  const coordinatorRef = useRef<TabTokenCoordinator | null>(null);

  useEffect(() => {
    let active = true;
    const coordinator = new TabTokenCoordinator({
      channelName: CHANNEL_NAME,
      lockName: LOCK_NAME,
      users: userManager,
    });
    coordinatorRef.current = coordinator;

    const onLoaded = (loaded: User) => setUser(loaded);
    const onUnloaded = () => setUser(null);

    userManager.events.addUserLoaded(onLoaded);
    userManager.events.addUserUnloaded(onUnloaded);

    void coordinator.start().then(async () => {
      if (!active) {
        return;
      }
      const stored = await userManager.getUser();
      if (active) {
        setUser(stored ?? null);
      }
    });

    return () => {
      active = false;
      coordinator.stop();
      coordinatorRef.current = null;
      userManager.events.removeUserLoaded(onLoaded);
      userManager.events.removeUserUnloaded(onUnloaded);
    };
  }, []);

  // Stable identity: RealtimeProvider and the Connect transport must not rebuild on every user change.
  const renewAccessToken = useCallback(
    () => coordinatorRef.current?.renewAccessToken() ?? userManager.signinSilent(),
    [],
  );

  const value = useMemo<AuthValue>(
    () => ({
      user,
      renewAccessToken,
      signIn: (returnTo, options) =>
        userManager.signinRedirect({ state: { returnTo }, prompt: options?.confirm ? "login" : undefined }),
      switchUser: async () => {
        // Set before the user is removed, so the guarded page does not start a silent sign-in.
        setSigningOut(true);
        try {
          coordinatorRef.current?.announceCleared();
          await userManager.removeUser();
          await userManager.signinRedirect({
            prompt: "login",
            state: { returnTo: "/go" },
            // extraQueryParams of the call replace the ones of the settings, so the audience is repeated.
            extraQueryParams: { audience: API_AUDIENCE, ...ACCOUNT_CHOICE_PARAM },
          });
        } catch {
          setSigningOut(false);
        }
      },
      leaveApp: async () => {
        setSigningOut(true);
        try {
          coordinatorRef.current?.announceCleared();
          // Best effort: the refresh token should not outlive the sign-out, but a failed call must not block it.
          await userManager.revokeTokens(["refresh_token"]).catch(() => undefined);
          await userManager.removeUser();
          // A full load of the start page resets every bit of signed-in state.
          window.location.assign("/");
        } catch {
          setSigningOut(false);
        }
      },
      signOutEverywhere: async () => {
        // Set before the user is removed, so the guarded page does not start a new sign-in on the way out.
        setSigningOut(true);
        try {
          coordinatorRef.current?.announceCleared();
          await userManager.signoutRedirect();
        } catch {
          setSigningOut(false);
        }
      },
      signingOut,
    }),
    [user, signingOut, renewAccessToken],
  );

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

export function useAuth(): AuthValue {
  const value = useContext(AuthContext);
  if (!value) {
    throw new Error("useAuth must be used inside AuthProvider");
  }
  return value;
}
