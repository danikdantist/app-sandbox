import { useMutation } from "@connectrpc/connect-query";
import { Relay } from "@/gen/sandbox/relay/v1/relay_pb";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

/** Calls `Relay.AskPeer` on the active backend, which calls the sibling backend over internal gRPC (h2c). */
export function RelayCard({ selfLabel, peerLabel }: { selfLabel: "Go" | "Rust"; peerLabel: "Go" | "Rust" }) {
  const ask = useMutation(Relay.method.askPeer);

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-3">
          Межсервисный gRPC ({selfLabel} → {peerLabel})
          {ask.isSuccess && <Badge variant="success">ответ получен</Badge>}
        </CardTitle>
        <CardDescription>
          Кнопка вызывает Connect <code className="text-xs">Relay.AskPeer</code> на {selfLabel}-бэкенде, а тот по
          внутреннему gRPC (h2c) спрашивает <code className="text-xs">Hello.Greet</code> у {peerLabel}.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col items-start gap-4">
        <Button onClick={() => ask.mutate({})} disabled={ask.isPending}>
          Спросить {peerLabel} через {selfLabel}
        </Button>
        {ask.isSuccess && <p className="text-sm font-medium">{ask.data.message}</p>}
        {ask.isError && (
          <Alert variant="destructive" className="w-full">
            <AlertTitle>Не удалось спросить {peerLabel}</AlertTitle>
            <AlertDescription>{ask.error.message || "Соседний бэкенд не ответил."}</AlertDescription>
          </Alert>
        )}
      </CardContent>
    </Card>
  );
}
