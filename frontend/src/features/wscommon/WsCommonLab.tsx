import { useMutation } from "@connectrpc/connect-query";
import { useEffect, useRef, useState } from "react";
import { useBackendTransport } from "@/app/providers";
import { WsCommon, EchoEventSchema } from "@/gen/sandbox/wscommon/v1/wscommon_pb";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EnvelopeCodec, type PresenceChannel, type PresenceMember } from "@dim/rt";
import { useConnectionState, useRealtime } from "@/realtime/react";

const LAB_TOPIC = "presence:sandbox:wscommon:lab";
const codec = EnvelopeCodec.of(EchoEventSchema);
const MAX_FEED = 80;
const MAX_RTT = 60;

type FeedLine = { id: number; text: string };

/** Diagnostics for ws-common: ping RTT, Echo via SendToUser / Broadcast, disconnect check. */
export function WsCommonLab() {
  const realtime = useRealtime();
  const connection = useConnectionState();
  const goTransport = useBackendTransport("go");
  const rustTransport = useBackendTransport("rust");
  const echoGo = useMutation(WsCommon.method.echo, { transport: goTransport });
  const echoRust = useMutation(WsCommon.method.echo, { transport: rustTransport });
  const echoMany = useMutation(WsCommon.method.echoMany, { transport: goTransport });
  const authorizeLab = useMutation(WsCommon.method.authorizeLab, { transport: goTransport });

  const [feed, setFeed] = useState<FeedLine[]>([]);
  const [lab, setLab] = useState<PresenceChannel | null>(null);
  const [members, setMembers] = useState<readonly PresenceMember[]>([]);
  const [autoPing, setAutoPing] = useState(false);
  const [rtts, setRtts] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const nextId = useRef(1);

  const log = (text: string) => {
    const id = nextId.current++;
    setFeed((prev) => [{ id, text }, ...prev].slice(0, MAX_FEED));
  };

  useEffect(() => {
    return realtime.userChannel().bind("echo", (event) => {
      try {
        const payload = codec.unpackAs(EchoEventSchema, event.envelope);
        const text = `← echo (${payload.via}): ${payload.text}`;
        const id = nextId.current++;
        setFeed((prev) => [{ id, text }, ...prev].slice(0, MAX_FEED));
      } catch (err) {
        console.error("wscommon: echo", err);
      }
    });
  }, [realtime]);

  useEffect(() => {
    if (!lab) {
      setMembers([]);
      return;
    }
    let prev = new Set<string>();
    return lab.onMembers((next) => {
      setMembers(next);
      const ids = new Set(next.map((m) => m.userId));
      for (const id of ids) {
        if (!prev.has(id)) {
          log(`presence + ${id}`);
        }
      }
      for (const id of prev) {
        if (!ids.has(id)) {
          log(`presence − ${id}`);
        }
      }
      prev = ids;
    });
  }, [lab]);

  useEffect(() => {
    if (!autoPing || connection !== "online") {
      return;
    }
    let cancelled = false;
    const tick = async () => {
      try {
        const ms = await realtime.ping();
        if (cancelled) return;
        setRtts((prev) => [...prev.slice(-(MAX_RTT - 1)), ms]);
        log(`ping → pong, ${ms} мс`);
      } catch (err) {
        if (!cancelled) {
          log(`ping ошибка: ${err instanceof Error ? err.message : String(err)}`);
        }
      }
    };
    void tick();
    const timer = setInterval(() => void tick(), 1000);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [autoPing, connection, realtime]);

  const joinLab = async () => {
    setBusy(true);
    setError(null);
    try {
      const sessionId = realtime.sessionId;
      if (!sessionId) {
        throw new Error("сокет ещё без session_id");
      }
      const ch = await realtime.subscribePresence("sandbox", "wscommon", "lab", async () => {
        const sid = realtime.sessionId;
        if (!sid) {
          throw new Error("сокет ещё без session_id");
        }
        const response = await authorizeLab.mutateAsync({ sessionId: sid });
        return response.ticket;
      });
      setLab(ch);
      log(`вошли в ${LAB_TOPIC}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Не удалось войти в lab.");
    } finally {
      setBusy(false);
    }
  };

  const leaveLab = async () => {
    if (!lab) return;
    await lab.unsubscribe();
    setLab(null);
    log(`вышли из ${LAB_TOPIC}`);
  };

  const onPing = async () => {
    setError(null);
    try {
      const ms = await realtime.ping();
      setRtts((prev) => [...prev.slice(-(MAX_RTT - 1)), ms]);
      log(`ping → pong, ${ms} мс`);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Ping не удался.");
    }
  };

  const onEchoGo = async () => {
    setError(null);
    try {
      const result = await echoGo.mutateAsync({});
      log(`→ Echo через Go, delivered: ${result.delivered}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Echo не удался.");
    }
  };

  const onEchoRust = async () => {
    setError(null);
    try {
      const result = await echoRust.mutateAsync({});
      log(`→ Echo через Rust, delivered: ${result.delivered}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Echo через Rust не удался.");
    }
  };

  const onEchoMany = async () => {
    setError(null);
    try {
      const userIds = members.map((m) => m.userId);
      const result = await echoMany.mutateAsync({ userIds });
      log(`→ EchoMany (${userIds.length} id), delivered_users: ${result.deliveredUsers}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : "EchoMany не удался.");
    }
  };

  const onDisconnectAndEcho = async () => {
    setError(null);
    log("→ закрываем сокет…");
    if (lab) {
      await lab.unsubscribe();
      setLab(null);
    }
    realtime.stop();
    try {
      const result = await echoGo.mutateAsync({});
      log(`→ Echo при закрытом сокете, delivered: ${result.delivered}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Echo не удался.");
    }
  };

  const onReconnect = () => {
    realtime.start();
    log("→ переподключение…");
  };

  const online = connection === "online";
  const maxRtt = Math.max(1, ...rtts);

  return (
    <div className="flex flex-col gap-6">
      <Card>
        <CardHeader>
          <CardTitle>Проверка ws-common</CardTitle>
          <CardDescription>
            Сокет к <code className="text-xs">ws.localhost</code>: Ping/Pong, Echo через Go и Rust (SendToUser),
            EchoMany (Broadcast), presence-lab «кто на странице».
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col gap-4">
          <div className="flex flex-wrap gap-2">
            <Button onClick={() => void onPing()} disabled={!online}>
              Ping
            </Button>
            <Button onClick={() => void onEchoGo()} disabled={echoGo.isPending}>
              Эхо через Go
            </Button>
            <Button variant="outline" onClick={() => void onEchoRust()} disabled={echoRust.isPending}>
              Эхо через Rust
            </Button>
            <Button onClick={() => void onEchoMany()} disabled={echoMany.isPending || !lab}>
              Эхо всем на странице
            </Button>
            <Button variant="outline" onClick={() => void onDisconnectAndEcho()}>
              Отключиться и отправить
            </Button>
            {!online && (
              <Button variant="secondary" onClick={onReconnect}>
                Переподключить сокет
              </Button>
            )}
          </div>
          <div className="flex flex-wrap items-center gap-3">
            <label className="flex items-center gap-2 text-sm">
              <input
                type="checkbox"
                checked={autoPing}
                onChange={(e) => setAutoPing(e.target.checked)}
                disabled={!online}
              />
              авто-ping раз в секунду
            </label>
            {!lab ? (
              <Button size="sm" variant="outline" onClick={() => void joinLab()} disabled={!online || busy}>
                Войти в lab (presence)
              </Button>
            ) : (
              <Button size="sm" variant="outline" onClick={() => void leaveLab()}>
                Выйти из lab
              </Button>
            )}
            {lab && (
              <div className="w-full text-sm text-muted-foreground">
                <p className="mb-1">На странице ({members.length}):</p>
                {members.length === 0 ? (
                  <p>никого</p>
                ) : (
                  <ul className="list-inside list-disc font-mono text-xs">
                    {members.map((m) => (
                      <li key={m.userId}>{m.userId}</li>
                    ))}
                  </ul>
                )}
              </div>
            )}
          </div>
          {rtts.length > 0 && (
            <div className="flex h-16 items-end gap-px rounded-md border border-border bg-muted/30 p-2" aria-label="График RTT">
              {rtts.map((ms, i) => (
                <div
                  key={`${i}-${ms}`}
                  title={`${ms} мс`}
                  className="min-w-[2px] flex-1 rounded-sm bg-foreground/70"
                  style={{ height: `${Math.max(8, (ms / maxRtt) * 100)}%` }}
                />
              ))}
            </div>
          )}
          {!online && <p className="text-sm text-muted-foreground">Сокет не online ({connection}).</p>}
          {error && (
            <Alert variant="destructive">
              <AlertTitle>ws-common</AlertTitle>
              <AlertDescription>{error}</AlertDescription>
            </Alert>
          )}
        </CardContent>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>Лента</CardTitle>
          <CardDescription>Исходящие действия и входящие echo / pong.</CardDescription>
        </CardHeader>
        <CardContent>
          <ul className="max-h-80 space-y-1 overflow-y-auto font-mono text-xs">
            {feed.length === 0 && <li className="text-muted-foreground">Пока пусто.</li>}
            {feed.map((line) => (
              <li key={line.id}>{line.text}</li>
            ))}
          </ul>
        </CardContent>
      </Card>
    </div>
  );
}
