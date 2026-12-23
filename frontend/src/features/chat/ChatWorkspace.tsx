import { create, toBinary } from "@bufbuild/protobuf";
import { useMutation, useQuery } from "@connectrpc/connect-query";
import { useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useSearchParams } from "react-router-dom";
import { EnvelopeSchema } from "@dim/contracts/dim/rt/v1/frame_pb";
import { EnvelopeCodec, type PresenceChannel, type PresenceMember, type RealtimeChannel } from "@dim/rt";
import { useAuth } from "@/auth/AuthProvider";
import {
  Composer,
  ConversationSidebar,
  MessageList,
  PresenceList,
  TypingIndicator,
  type ChatBubbleMessage,
  type SidebarItem,
} from "@/components/chat";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Chat, ChatMessageSchema, RoomKind } from "@/gen/sandbox/chat/v1/chat_pb";
import type { ChatMessage, Conversation } from "@/gen/sandbox/chat/v1/chat_pb";
import { useConnectionState, useRealtime } from "@/realtime/react";
import { chatConversationParam } from "./ChatDmListener";
import { NicknameSetup } from "./NicknameSetup";
import { ensureNicknames, nicknameKey, useNicknames, useProfileBatcher } from "./profileBatch";

const codec = EnvelopeCodec.of(ChatMessageSchema);
const TYPING_TTL_MS = 3000;
const TYPING_THROTTLE_MS = 2000;

type TypingPeer = { userId: string; until: number };

function topicParts(c: Conversation): { module: string; kind: string; id: string } {
  const parts = c.privateTopic.split(":");
  if (parts.length !== 4) {
    throw new Error(`bad topic ${c.privateTopic}`);
  }
  return { module: parts[1]!, kind: parts[2]!, id: parts[3]! };
}

function formatTime(seconds: bigint | undefined): string {
  if (seconds === undefined) {
    return "";
  }
  const d = new Date(Number(seconds) * 1000);
  return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

/** The SSO name, used only as a suggestion for the chat nickname. */
function suggestedNickname(user: { profile?: Record<string, unknown> } | null | undefined): string {
  const profile = user?.profile;
  if (!profile) {
    return "";
  }
  for (const key of ["name", "preferred_username", "email"]) {
    const v = profile[key];
    if (typeof v === "string" && v.trim()) {
      return v.trim();
    }
  }
  return "";
}

/** Chat entry point: asks for a nickname first, then shows the chat itself. */
export function ChatWorkspace() {
  const { user } = useAuth();
  const { data, error, refetch } = useQuery(Chat.method.getProfile, {});

  if (error) {
    return (
      <Alert variant="destructive">
        <AlertTitle>Ошибка</AlertTitle>
        <AlertDescription>{error.message || "Не удалось загрузить профиль чата"}</AlertDescription>
      </Alert>
    );
  }
  const nickname = data?.profile?.nickname ?? "";
  if (!data) {
    return <p className="text-sm text-muted-foreground">Загрузка…</p>;
  }
  if (!nickname) {
    return <NicknameSetup suggested={suggestedNickname(user)} onSaved={() => void refetch()} />;
  }
  return <ChatRoom nickname={nickname} />;
}

/** Full chat UI: open rooms, DMs, history, presence, typing over ws-common. */
function ChatRoom({ nickname }: { nickname: string }) {
  const { user } = useAuth();
  const me = typeof user?.profile.sub === "string" ? user.profile.sub : "";
  const realtime = useRealtime();
  const queryClient = useQueryClient();
  const batcher = useProfileBatcher();
  const batcherRef = useRef(batcher);
  batcherRef.current = batcher;
  const connection = useConnectionState();
  const online = connection === "online";

  // Lists go through useQuery so StrictMode remounts share one in-flight request per key.
  const {
    data: roomsData,
    error: roomsError,
    refetch: refetchRooms,
  } = useQuery(Chat.method.listRooms, {});
  const {
    data: dmsData,
    error: dmsError,
    refetch: refetchDms,
  } = useQuery(Chat.method.listDms, {});
  const { mutateAsync: createRoomAsync } = useMutation(Chat.method.createRoom);
  const { mutateAsync: openDmAsync } = useMutation(Chat.method.openDm);
  const { mutateAsync: authorizeAsync } = useMutation(Chat.method.authorizeTopic);
  const { mutateAsync: listMessagesAsync } = useMutation(Chat.method.listMessages);
  const { mutateAsync: sendMessageAsync } = useMutation(Chat.method.sendMessage);

  const rooms = roomsData?.rooms ?? [];
  const dms = dmsData?.dms ?? [];

  const [searchParams, setSearchParams] = useSearchParams();
  const selectedId = chatConversationParam(searchParams.toString());
  const setSelectedId = useCallback(
    (id: string | null) => {
      setSearchParams(
        (prev) => {
          const next = new URLSearchParams(prev);
          if (id) {
            next.set("c", id);
          } else {
            next.delete("c");
          }
          return next;
        },
        { replace: true },
      );
    },
    [setSearchParams],
  );
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [members, setMembers] = useState<readonly PresenceMember[]>([]);
  const [typing, setTyping] = useState<TypingPeer[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [joining, setJoining] = useState(false);
  const [channelEpoch, setChannelEpoch] = useState(0);

  // Names come from the nickname cache: every id on screen is listed here once.
  const labelOf = useNicknames([
    ...messages.map((m) => m.authorId),
    ...members.map((m) => m.userId),
    ...dms.map((d) => d.otherUserId),
    ...typing.map((t) => t.userId),
  ]);

  // The own nickname is already known from the profile, so it is not fetched back.
  useEffect(() => {
    if (me) {
      queryClient.setQueryData(nicknameKey(me), nickname);
    }
  }, [queryClient, me, nickname]);

  const privateChRef = useRef<RealtimeChannel | null>(null);
  const presenceChRef = useRef<PresenceChannel | null>(null);
  const lastTypingSent = useRef(0);
  const authorizeAsyncRef = useRef(authorizeAsync);
  const listMessagesAsyncRef = useRef(listMessagesAsync);
  authorizeAsyncRef.current = authorizeAsync;
  listMessagesAsyncRef.current = listMessagesAsync;

  const selected = useMemo(
    () => rooms.find((r) => r.id === selectedId) ?? dms.find((d) => d.id === selectedId) ?? null,
    [rooms, dms, selectedId],
  );

  const refreshLists = useCallback(async () => {
    await Promise.all([refetchRooms(), refetchDms()]);
  }, [refetchRooms, refetchDms]);

  useEffect(() => {
    const listErr = roomsError ?? dmsError;
    if (listErr) {
      setError(listErr.message || "Не удалось загрузить список");
    }
  }, [roomsError, dmsError]);
  useEffect(() => {
    const timer = window.setInterval(() => {
      const now = Date.now();
      setTyping((prev) => {
        const next = prev.filter((p) => p.until > now);
        return next.length === prev.length ? prev : next;
      });
    }, 500);
    return () => window.clearInterval(timer);
  }, []);
  const leaveChannels = useCallback(async () => {
    const priv = privateChRef.current;
    const pres = presenceChRef.current;
    privateChRef.current = null;
    presenceChRef.current = null;
    setMembers([]);
    setTyping([]);
    if (priv) {
      await priv.unsubscribe().catch(() => undefined);
    }
    if (pres) {
      await pres.unsubscribe().catch(() => undefined);
    }
    setChannelEpoch((n) => n + 1);
  }, []);

  useEffect(() => {
    let cancelled = false;

    const run = async () => {
      await leaveChannels();
      if (!selected) {
        setMessages([]);
        return;
      }
      if (!online) {
        setError("Сокет офлайн");
        return;
      }
      setJoining(true);
      setError(null);
      try {
        const parts = topicParts(selected);
        const ticketFor = (topic: string) => async () => {
          const sessionId = realtime.sessionId;
          if (!sessionId) {
            throw new Error("сокет ещё без session_id");
          }
          const resp = await authorizeAsyncRef.current({ topic, sessionId });
          return resp.ticket;
        };
        const history = await listMessagesAsyncRef.current({ roomId: selected.id, limit: 50 });
        // Names first, so the page opens with nicknames instead of ids. A failed lookup does not block it.
        await ensureNicknames(
          queryClient,
          batcherRef.current,
          history.messages.map((m) => m.authorId),
        );
        if (cancelled) {
          return;
        }
        setMessages([...history.messages]);

        const priv = await realtime.subscribePrivate(parts.module, parts.kind, parts.id, ticketFor(selected.privateTopic));
        const pres = await realtime.subscribePresence(
          parts.module,
          parts.kind,
          parts.id,
          ticketFor(selected.presenceTopic),
        );
        if (cancelled) {
          await priv.unsubscribe().catch(() => undefined);
          await pres.unsubscribe().catch(() => undefined);
          return;
        }
        privateChRef.current = priv;
        presenceChRef.current = pres;
        setChannelEpoch((n) => n + 1);
      } catch (err) {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : "Не удалось войти в беседу");
          setMessages([]);
        }
      } finally {
        if (!cancelled) {
          setJoining(false);
        }
      }
    };

    void run();
    return () => {
      cancelled = true;
      void leaveChannels();
    };
  }, [selected?.id, online]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    const priv = privateChRef.current;
    const pres = presenceChRef.current;
    const stops: Array<() => void> = [];
    if (priv) {
      stops.push(
        priv.bind("message", (event) => {
          try {
            const msg = codec.unpackAs(ChatMessageSchema, event.envelope);
            setMessages((prev) => (prev.some((m) => m.id === msg.id) ? prev : [...prev, msg]));
          } catch (err) {
            console.error("chat message", err);
          }
        }),
      );
      stops.push(
        priv.bind("client-typing", (event) => {
          try {
            const tip = codec.unpackAs(ChatMessageSchema, event.envelope);
            if (!tip.authorId || tip.authorId === me) {
              return;
            }
            setTyping((prev) => {
              const rest = prev.filter((p) => p.userId !== tip.authorId);
              return [...rest, { userId: tip.authorId, until: Date.now() + TYPING_TTL_MS }];
            });
          } catch {
            // ignore empty/malformed typing payloads
          }
        }),
      );
    }
    if (pres) {
      stops.push(pres.onMembers(setMembers));
    }
    return () => {
      for (const stop of stops) stop();
    };
  }, [channelEpoch, me]);

  const onCreateRoom = async () => {
    const title = window.prompt("Название комнаты");
    if (!title?.trim()) {
      return;
    }
    try {
      const resp = await createRoomAsync({ title: title.trim() });
      await refreshLists();
      if (resp.room) {
        setSelectedId(resp.room.id);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Не удалось создать комнату");
    }
  };

  const onOpenDm = async () => {
    const other = window.prompt("user id собеседника (sub из JWT)");
    if (!other?.trim()) {
      return;
    }
    try {
      const resp = await openDmAsync({ otherUserId: other.trim() });
      await refreshLists();
      if (resp.dm) {
        setSelectedId(resp.dm.id);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Не удалось открыть ЛС");
    }
  };

  const onSend = async (body: string) => {
    if (!selected) {
      return;
    }
    try {
      const resp = await sendMessageAsync({
        roomId: selected.id,
        body,
      });
      if (resp.message) {
        setMessages((prev) => (prev.some((m) => m.id === resp.message!.id) ? prev : [...prev, resp.message!]));
      }
    } catch (err) {
      // Show the reason (for example, no nickname) and rethrow so the composer keeps the text.
      setError(err instanceof Error ? err.message : "Не удалось отправить сообщение");
      throw err;
    }
  };

  const onTyping = () => {
    const ch = privateChRef.current;
    if (!ch || !me) {
      return;
    }
    const now = Date.now();
    if (now - lastTypingSent.current < TYPING_THROTTLE_MS) {
      return;
    }
    lastTypingSent.current = now;
    // Only the author id goes out; receivers look the name up.
    const tip = create(ChatMessageSchema, { authorId: me, body: "" });
    ch.trigger(
      "client-typing",
      create(EnvelopeSchema, {
        type: ChatMessageSchema.typeName,
        data: toBinary(ChatMessageSchema, tip),
      }),
    );
  };

  const roomItems: SidebarItem[] = rooms.map((r) => ({ id: r.id, label: r.title || r.id, kind: "room" }));
  const dmItems: SidebarItem[] = dms.map((d) => ({
    id: d.id,
    label: labelOf(d.otherUserId) || d.id,
    kind: "dm",
  }));

  const bubbles: ChatBubbleMessage[] = messages.map((m) => ({
    id: m.id,
    authorId: m.authorId,
    displayName: labelOf(m.authorId),
    body: m.body,
    sentAtLabel: formatTime(m.sentAt?.seconds),
    mine: m.authorId === me,
  }));

  const title =
    selected == null
      ? "Выберите беседу"
      : selected.kind === RoomKind.ROOM
        ? selected.title
        : `ЛС с ${labelOf(selected.otherUserId)}`;

  return (
    <div className="flex min-h-[28rem] gap-4">
      <ConversationSidebar
        rooms={roomItems}
        dms={dmItems}
        selectedId={selectedId}
        onSelect={setSelectedId}
        onCreateRoom={() => void onCreateRoom()}
        onOpenDm={() => void onOpenDm()}
      />
      <section className="flex min-w-0 flex-1 flex-col gap-3">
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div>
            <h1 className="text-lg font-semibold">{title}</h1>
            <p className="text-xs text-muted-foreground">
              Postgres + ws-common · {online ? "сокет онлайн" : "сокет офлайн"}
            </p>
          </div>
          <Button type="button" variant="outline" size="sm" onClick={() => void refreshLists()}>
            Обновить список
          </Button>
        </div>
        {error && (
          <Alert variant="destructive">
            <AlertTitle>Ошибка</AlertTitle>
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}
        {selected && (
          <>
            <PresenceList
              members={members.map((m) => ({
                id: m.userId,
                label: m.userId === me ? `${labelOf(m.userId)} (вы)` : labelOf(m.userId),
              }))}
            />
            <div className="flex min-h-0 flex-1 flex-col rounded-lg border border-border bg-card/30 p-3">
              <MessageList messages={bubbles} emptyLabel={joining ? "Подключение…" : "Пока нет сообщений"} />
              <TypingIndicator names={typing.map((t) => labelOf(t.userId))} />
              <Composer disabled={!online || joining} onSend={onSend} onTyping={onTyping} />
            </div>
          </>
        )}
        {!selected && (
          <p className="text-sm text-muted-foreground">
            Создайте комнату или откройте ЛС по <code className="text-xs">sub</code> другого пользователя. В двух
            браузерах под разными аккаунтами видно presence и typing.
          </p>
        )}
      </section>
    </div>
  );
}
