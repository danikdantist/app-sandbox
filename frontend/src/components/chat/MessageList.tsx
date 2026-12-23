import { useEffect, useRef } from "react";
import { MessageBubble, type ChatBubbleMessage } from "./MessageBubble";

/** Scrollable list of messages; sticks to the bottom when new lines arrive. */
export function MessageList({ messages, emptyLabel }: { messages: ChatBubbleMessage[]; emptyLabel: string }) {
  const endRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: "smooth", block: "end" });
  }, [messages.length, messages.at(-1)?.id]);

  if (messages.length === 0) {
    return <p className="py-8 text-center text-sm text-muted-foreground">{emptyLabel}</p>;
  }

  return (
    <div className="flex flex-1 flex-col gap-3 overflow-y-auto px-1 py-2">
      {messages.map((m) => (
        <MessageBubble key={m.id} message={m} />
      ))}
      <div ref={endRef} />
    </div>
  );
}
