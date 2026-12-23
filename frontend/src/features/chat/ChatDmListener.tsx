import { createConnectQueryKey } from "@connectrpc/connect-query";
import { useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { useLocation } from "react-router-dom";
import { EnvelopeCodec } from "@dim/rt";
import { useShowToast } from "@/components/feedback/Toaster";
import { Chat, DmNoticeSchema } from "@/gen/sandbox/chat/v1/chat_pb";
import { useRealtime } from "@/realtime/react";

const EVENT_NAME = "chat_dm";
const codec = EnvelopeCodec.of(DmNoticeSchema);

/** Conversation id currently open on /chat, from `?c=`. */
export function chatConversationParam(search: string): string | null {
  const value = new URLSearchParams(search).get("c");
  return value && value.length > 0 ? value : null;
}

export function chatHref(roomId: string): string {
  return `/chat?c=${encodeURIComponent(roomId)}`;
}

/**
 * Listens for DM notices on the personal user channel.
 * Shows a toast (unless that thread is already open) and refreshes the DM list.
 */
export function ChatDmListener() {
  const realtime = useRealtime();
  const show = useShowToast();
  const location = useLocation();
  const queryClient = useQueryClient();
  const openId = location.pathname === "/chat" ? chatConversationParam(location.search) : null;

  useEffect(() => {
    const channel = realtime.userChannel();
    return channel.bind(EVENT_NAME, (event) => {
      try {
        const notice = codec.unpackAs(DmNoticeSchema, event.envelope);
        void queryClient.invalidateQueries({
          queryKey: createConnectQueryKey({ schema: Chat.method.listDms, cardinality: "finite", input: {} }),
        });
        if (openId && openId === notice.roomId) {
          return;
        }
        const who = notice.displayName || notice.fromUserId;
        const preview = notice.preview.trim() || "новое сообщение";
        show(`${who}: ${preview}`, { href: chatHref(notice.roomId) });
      } catch (error) {
        console.error("chat_dm: notice could not be read", error);
      }
    });
  }, [realtime, show, queryClient, openId]);

  return null;
}
