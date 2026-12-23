import { useEffect, type ReactNode } from "react";
import { useLocation } from "react-router-dom";
import { useAuth } from "./AuthProvider";
import { Loading } from "@/components/Loading";

// Guards a page that needs a signed-in user. Tokens live only in memory, so a reload (F5) finds no user.
// The page then goes to the SSO without a prompt: when the SSO session is alive, the SSO returns a new
// code at once and the user sees a short redirect, not a form. Without a session the SSO shows its login.
export function RequireAuth({ children }: { children: ReactNode }) {
  const { user, signIn, signingOut } = useAuth();
  const location = useLocation();
  const returnTo = location.pathname + location.search;

  useEffect(() => {
    // Not while signing out: the user is removed first, and the way out must not start a new sign-in.
    if (user === null && !signingOut) {
      void signIn(returnTo);
    }
  }, [user, signingOut, signIn, returnTo]);

  if (signingOut) {
    return <Loading label="Выходим…" deferred />;
  }
  if (user === undefined) {
    return <Loading label="Проверяем вход…" deferred />;
  }
  if (user === null) {
    return <Loading label="Переходим к входу…" deferred />;
  }
  return children;
}
