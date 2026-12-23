import { Link } from "react-router-dom";
import { useAuth } from "@/auth/AuthProvider";
import { Button, buttonVariants } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

// The only public page for now: a welcome and a sign-in button, nothing else.
export function WelcomePage() {
  const { user, signIn } = useAuth();

  return (
    <Card className="w-full max-w-sm">
      <CardHeader className="items-center text-center">
        <CardTitle className="text-xl">Добро пожаловать</CardTitle>
        <CardDescription>Песочница платформы Dim. Вход идёт через общий SSO.</CardDescription>
      </CardHeader>
      <CardContent className="flex justify-center">
        {user === undefined && <p className="text-sm text-muted-foreground">Проверяем вход…</p>}
        {user === null && <Button onClick={() => void signIn("/go", { confirm: true })}>Войти</Button>}
        {user && (
          <Link to="/go" className={buttonVariants()}>
            Продолжить
          </Link>
        )}
      </CardContent>
    </Card>
  );
}
