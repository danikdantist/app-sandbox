import { useMutation } from "@connectrpc/connect-query";
import { create } from "@bufbuild/protobuf";
import { useEffect, useState } from "react";
import { Room } from "@/gen/sandbox/room/v1/room_pb";
import { ToastSchema } from "@/gen/sandbox/notify/v1/notify_pb";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { useShowToast } from "@/components/feedback/Toaster";
import { EnvelopeCodec, type PresenceChannel, type PresenceMember, type RealtimeChannel } from "@dim/rt";
import { useConnectionState, useRealtime } from "@/realtime/react";
import { EnvelopeSchema } from "@dim/contracts/dim/rt/v1/frame_pb";

const EVENT_NAME = "room";
const codec = EnvelopeCodec.of(ToastSchema);

/** Private room, public lobby, presence list, and a client-typing demo. */
export function RoomCard({ backendLabel = "Go" }: { backendLabel?: "Go" | "Rust" }) {
  const realtime = useRealtime();
  const connection = useConnectionState();
  const show = useShowToast();
  const authorize = useMutation(Room.method.authorizeTopic);
  const publish = useMutation(Room.method.publishDemo);
  const publishLobby = useMutation(Room.method.publishLobby);
  const [privateCh, setPrivateCh] = useState<RealtimeChannel | null>(null);
  const [publicCh, setPublicCh] = useState<RealtimeChannel | null>(null);
  const [presenceCh, setPresenceCh] = useState<PresenceChannel | null>(null);
  const [members, setMembers] = useState<readonly PresenceMember[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const stops: Array<() => void> = [];
    if (privateCh) {
      stops.push(
        privateCh.bind(EVENT_NAME, (event) => {
          try {
            show(codec.unpackAs(ToastSchema, event.envelope).text);
          } catch (err) {
            console.error("room: toast", err);
          }
        }),
      );
      stops.push(
        privateCh.bind("client-typing", () => {
          show("Кто-то печатает…");
        }),
      );
    }
    if (publicCh) {
      stops.push(
        publicCh.bind(EVENT_NAME, (event) => {
          try {
            show(codec.unpackAs(ToastSchema, event.envelope).text);
          } catch (err) {
            console.error("lobby: toast", err);
          }
        }),
      );
    }
    if (presenceCh) {
      stops.push(presenceCh.onMembers(setMembers));
    }
    return () => {
      for (const stop of stops) stop();
    };
  }, [privateCh, publicCh, presenceCh, show]);

  const ticketFactory = (topic: string) => async () => {
    const sessionId = realtime.sessionId;
    if (!sessionId) {
      throw new Error("сокет ещё без session_id");
    }
    const response = await authorize.mutateAsync({ topic, sessionId });
    return response.ticket;
  };

  const onJoinPrivate = async () => {
    setBusy(true);
    setError(null);
    try {
      const ch = await realtime.subscribePrivate("sandbox", "demo", "room", ticketFactory("private:sandbox:demo:room"));
      setPrivateCh(ch);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Не удалось подписаться.");
    } finally {
      setBusy(false);
    }
  };

  const onJoinPublic = async () => {
    setBusy(true);
    setError(null);
    try {
      setPublicCh(await realtime.subscribePublic("sandbox", "demo", "lobby"));
    } catch (err) {
      setError(err instanceof Error ? err.message : "Не удалось подписаться на лобби.");
    } finally {
      setBusy(false);
    }
  };

  const onJoinPresence = async () => {
    setBusy(true);
    setError(null);
    try {
      const ch = await realtime.subscribePresence(
        "sandbox",
        "demo",
        "room",
        ticketFactory("presence:sandbox:demo:room"),
      );
      setPresenceCh(ch);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Не удалось войти в presence.");
    } finally {
      setBusy(false);
    }
  };

  const online = connection === "online";

  return (
    <Card>
      <CardHeader>
        <CardTitle>Каналы ws-common</CardTitle>
        <CardDescription>
          public без билета, private/presence с HMAC через {backendLabel}, client-typing без бэкенда, личный user —
          через userChannel().
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col items-start gap-4">
        <div className="flex flex-wrap gap-2">
          {!privateCh ? (
            <Button onClick={() => void onJoinPrivate()} disabled={!online || busy}>
              Private комната
            </Button>
          ) : (
            <>
              <Button onClick={() => publish.mutate({})} disabled={publish.isPending}>
                Сообщение в private
              </Button>
              <Button
                variant="outline"
                onClick={() =>
                  privateCh.trigger(
                    "client-typing",
                    create(EnvelopeSchema, { type: "sandbox.notify.v1.Toast", data: new Uint8Array() }),
                  )
                }
              >
                Client typing
              </Button>
              <Button
                variant="outline"
                onClick={() => {
                  void privateCh.unsubscribe().then(() => setPrivateCh(null));
                }}
              >
                Выйти из private
              </Button>
            </>
          )}
        </div>
        <div className="flex flex-wrap gap-2">
          {!publicCh ? (
            <Button onClick={() => void onJoinPublic()} disabled={!online || busy}>
              Public лобби
            </Button>
          ) : (
            <>
              <Button onClick={() => publishLobby.mutate({})} disabled={publishLobby.isPending}>
                Сообщение в lobby
              </Button>
              <Button
                variant="outline"
                onClick={() => {
                  void publicCh.unsubscribe().then(() => setPublicCh(null));
                }}
              >
                Выйти из lobby
              </Button>
            </>
          )}
        </div>
        <div className="flex flex-wrap gap-2">
          {!presenceCh ? (
            <Button onClick={() => void onJoinPresence()} disabled={!online || busy}>
              Presence комната
            </Button>
          ) : (
            <Button
              variant="outline"
              onClick={() => {
                void presenceCh.unsubscribe().then(() => {
                  setPresenceCh(null);
                  setMembers([]);
                });
              }}
            >
              Выйти из presence
            </Button>
          )}
        </div>
        {presenceCh && (
          <p className="text-sm text-muted-foreground">
            В комнате: {members.length ? members.map((m) => m.userId).join(", ") : "никого"}
          </p>
        )}
        {!online && <p className="text-sm text-muted-foreground">Ждём WebSocket…</p>}
        {error && (
          <Alert variant="destructive" className="w-full">
            <AlertTitle>Каналы</AlertTitle>
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}
      </CardContent>
    </Card>
  );
}
