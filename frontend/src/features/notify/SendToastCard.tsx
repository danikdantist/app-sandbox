import { useMutation } from "@connectrpc/connect-query";
import { Notify } from "@/gen/sandbox/notify/v1/notify_pb";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

/** The «Тост через WS» card: asks the active backend to push a toast, which then arrives over the socket. */
export function SendToastCard({ backendLabel = "Go" }: { backendLabel?: "Go" | "Rust" }) {
  const send = useMutation(Notify.method.sendToast);
  const noSocket = send.isSuccess && !send.data.delivered;

  return (
    <Card>
      <CardHeader>
        <CardTitle>Уведомление через WebSocket</CardTitle>
        <CardDescription>
          Кнопка вызывает Connect <code className="text-xs">Notify.SendToast</code>. {backendLabel} отправляет тост в
          ws-common, а тот доставляет его в этот сокет.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col items-start gap-4">
        <Button onClick={() => send.mutate({})} disabled={send.isPending}>
          Тост через WS
        </Button>
        {noSocket && <p className="text-sm text-muted-foreground">Тост отправлен, но открытых сокетов нет.</p>}
        {send.isError && (
          <Alert variant="destructive" className="w-full">
            <AlertTitle>Не удалось отправить тост</AlertTitle>
            <AlertDescription>{send.error.message || "Песочница ответила ошибкой."}</AlertDescription>
          </Alert>
        )}
      </CardContent>
    </Card>
  );
}
