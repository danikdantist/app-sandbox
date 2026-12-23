import { cn } from "@/lib/utils";

export type ChatBubbleMessage = {
  id: string;
  authorId: string;
  displayName: string;
  body: string;
  sentAtLabel: string;
  mine: boolean;
};

/** One chat line. Layout only — no transport knowledge. */
export function MessageBubble({ message }: { message: ChatBubbleMessage }) {
  return (
    <div className={cn("flex flex-col gap-0.5", message.mine ? "items-end" : "items-start")}>
      <div className="flex items-baseline gap-2 text-xs text-muted-foreground">
        <span className="font-medium text-foreground">{message.displayName || message.authorId}</span>
        <time>{message.sentAtLabel}</time>
      </div>
      <div
        className={cn(
          "max-w-[85%] rounded-2xl px-3 py-2 text-sm whitespace-pre-wrap",
          message.mine ? "bg-primary text-primary-foreground" : "bg-muted text-foreground",
        )}
      >
        {message.body}
      </div>
    </div>
  );
}
