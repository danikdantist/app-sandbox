import { useQuery } from "@connectrpc/connect-query";
import { backendLabel, type BackendKind } from "@/api/transport";
import { BackendTransportScope } from "@/app/providers";
import { useAuth } from "@/auth/AuthProvider";
import { Loading } from "@/components/Loading";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { SendToastCard } from "@/features/notify";
import { RelayCard } from "@/features/relay";
import { RoomCard } from "@/features/room";
import { Hello } from "@/gen/sandbox/hello/v1/hello_pb";

/** Shared lab page used by both `/go` and `/rust`. */
export function BackendLabPage({ backend }: { backend: BackendKind }) {
  return (
    <BackendTransportScope backend={backend}>
      <BackendLabContent key={backend} backend={backend} />
    </BackendTransportScope>
  );
}

function BackendLabContent({ backend }: { backend: BackendKind }) {
  const { signIn } = useAuth();
  const label = backendLabel(backend);
  const peerLabel = backend === "go" ? "Rust" : "Go";
  const path = backend === "go" ? "/go" : "/rust";
  const greet = useQuery(Hello.method.greet, {}, { enabled: false });

  const errorMessage = greet.error ? greet.error.message || "Песочница ответила ошибкой." : null;

  return (
    <div className="flex flex-col gap-6">
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-3">
            Проверка {label}
            {greet.isSuccess && <Badge variant="success">ответ получен</Badge>}
          </CardTitle>
          <CardDescription>
            Кнопка вызывает Connect <code className="text-xs">Hello.Greet</code> на {label}-бэкенде.
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col items-start gap-4">
          <Button onClick={() => void greet.refetch()} disabled={greet.isFetching}>
            Привет
          </Button>
          {greet.isFetching && <Loading label={`Спрашиваем ${label}…`} deferred />}
          {greet.isSuccess && <p className="text-sm font-medium">{greet.data.message}</p>}
          {errorMessage && (
            <Alert variant="destructive" className="w-full">
              <AlertTitle>Не удалось поздороваться</AlertTitle>
              <AlertDescription className="flex flex-col items-start gap-3">
                <span>{errorMessage}</span>
                <Button variant="outline" size="sm" onClick={() => void signIn(path)}>
                  Войти заново
                </Button>
              </AlertDescription>
            </Alert>
          )}
        </CardContent>
      </Card>
      <RelayCard selfLabel={label} peerLabel={peerLabel} />
      <SendToastCard backendLabel={label} />
      <RoomCard backendLabel={label} />
    </div>
  );
}
