import { useState } from "react";
import type { BackendKind } from "@/api/transport";
import { BackendTransportScope } from "@/app/providers";
import { Button } from "@/components/ui/button";
import { ChatWorkspace } from "@/features/chat";

/** User chat: open rooms and DMs over ws-common. Both Go and Rust share the same Postgres database. */
export function ChatPage() {
  const [backend, setBackend] = useState<BackendKind>("go");

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-3">
        <div className="flex items-center gap-1" aria-label="Бэкенд чата">
          <Button
            size="sm"
            variant={backend === "go" ? "default" : "outline"}
            aria-pressed={backend === "go"}
            onClick={() => setBackend("go")}
          >
            Go
          </Button>
          <Button
            size="sm"
            variant={backend === "rust" ? "default" : "outline"}
            aria-pressed={backend === "rust"}
            onClick={() => setBackend("rust")}
          >
            Rust
          </Button>
        </div>
        <span className="text-xs text-muted-foreground">
          Оба бэкенда работают с общей БД и одним ws-common — переключение меняет API-сервер.
        </span>
      </div>
      <BackendTransportScope backend={backend}>
        <ChatWorkspace key={backend} />
      </BackendTransportScope>
    </div>
  );
}
