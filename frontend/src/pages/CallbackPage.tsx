import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import type { User } from "oidc-client-ts";
import { userManager } from "@/auth/oidc";

// StrictMode runs effects twice; the authorization code may be exchanged only once, so the promise is shared.
let exchange: Promise<User> | undefined;

// Returns from the SSO with ?code=...: exchanges it for tokens and goes back to the page the user asked for.
export function CallbackPage() {
  const navigate = useNavigate();
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    exchange ??= userManager.signinRedirectCallback();
    exchange
      .then((user) => {
        const returnTo = typeof user.state === "object" && user.state && "returnTo" in user.state ? String(user.state.returnTo) : "/go";
        // Only in-app paths: the value comes back through the URL.
        navigate(returnTo.startsWith("/") && !returnTo.startsWith("//") ? returnTo : "/go", { replace: true });
      })
      .catch(() => setError("Не удалось завершить вход. Попробуйте ещё раз."));
  }, [navigate]);

  if (error) {
    return <p className="text-sm text-destructive">{error}</p>;
  }
  return <p className="text-sm text-muted-foreground">Завершаем вход…</p>;
}
