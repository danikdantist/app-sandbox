import type { BackendKind } from "@/api/transport";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Toggle } from "@/components/ui/toggle";
import { MAX_BRUSH, MIN_BRUSH } from "./constants";
import { formatLatency } from "@/lib/latency";
import type { SessionCounters, SessionStatus } from "./session";
import { describeStatus, fallbackText } from "./statusText";

export interface BrushSettings {
  color: string;
  size: number;
  eraser: boolean;
}

/** Colour, thickness and tool. */
export function BrushControls({ brush, onChange }: { brush: BrushSettings; onChange: (brush: BrushSettings) => void }) {
  return (
    <div className="flex flex-wrap items-center gap-4">
      <label className="flex items-center gap-2 text-sm">
        Цвет
        <input
          type="color"
          value={brush.color}
          aria-label="Цвет"
          className="h-9 w-12 cursor-pointer rounded-md border bg-transparent p-1"
          onChange={(e) => onChange({ ...brush, color: e.target.value, eraser: false })}
        />
      </label>
      <label className="flex items-center gap-2 text-sm">
        Толщина
        <input
          type="range"
          min={MIN_BRUSH}
          max={MAX_BRUSH}
          value={brush.size}
          aria-label="Толщина кисти"
          className="w-40"
          onChange={(e) => onChange({ ...brush, size: Number(e.target.value) })}
        />
        <span className="w-8 text-right tabular-nums text-muted-foreground">{brush.size}</span>
      </label>
      <div className="flex gap-1">
        <Button size="sm" variant={brush.eraser ? "outline" : "default"} onClick={() => onChange({ ...brush, eraser: false })}>
          Кисть
        </Button>
        <Button size="sm" variant={brush.eraser ? "default" : "outline"} onClick={() => onChange({ ...brush, eraser: true })}>
          Ластик
        </Button>
      </div>
    </div>
  );
}

/** Which backend the board talks to (`Go` or `Rust`). */
export function BackendChoice({
  value,
  onChange,
}: {
  value: BackendKind;
  onChange: (next: BackendKind) => void;
}) {
  return (
    <div className="flex items-center gap-1" aria-label="Бэкенд доски">
      <Button
        size="sm"
        variant={value === "go" ? "default" : "outline"}
        aria-pressed={value === "go"}
        onClick={() => onChange("go")}
      >
        Go
      </Button>
      <Button
        size="sm"
        variant={value === "rust" ? "default" : "outline"}
        aria-pressed={value === "rust"}
        onClick={() => onChange("rust")}
      >
        Rust
      </Button>
    </div>
  );
}

/** Forces the WebTransport timeout, so the fallback to WebSocket can be watched. */
export function BlockWebTransportToggle({ pressed, onChange }: { pressed: boolean; onChange: (pressed: boolean) => void }) {
  return (
    <Toggle variant="outline" size="sm" pressed={pressed} onPressedChange={onChange}>
      Запретить WebTransport
    </Toggle>
  );
}

/** Protocol, time to connect, ping, why it fell back, counters, and who is drawing. */
export function ConnectionInfo({
  status,
  counters,
  online,
  latencyMs,
}: {
  status: SessionStatus;
  counters: SessionCounters;
  online: number;
  latencyMs: number | null;
}) {
  const latency = formatLatency(latencyMs);
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-sm">
      {status.phase === "ready" ? (
        <>
          <Badge variant={status.protocol === "webtransport" ? "success" : "secondary"}>
            {status.protocol === "webtransport" ? "WebTransport" : "WebSocket"}
          </Badge>
          <span className="text-muted-foreground">подключились за {Math.round(status.elapsedMs)} мс</span>
          {latency && <span className="text-muted-foreground tabular-nums">пинг {latency}</span>}
          {status.fallbackReason && (
            <span className="text-muted-foreground">запасной путь: {fallbackText(status.fallbackReason)}</span>
          )}
        </>
      ) : (
        <Badge variant={status.phase === "failed" ? "destructive" : "outline"}>{describeStatus(status)}</Badge>
      )}
      <span className="text-muted-foreground tabular-nums">
        быстрый канал: ↑{counters.fastSent} ↓{counters.fastReceived}
      </span>
      <span className="text-muted-foreground tabular-nums">
        надёжный: ↑{counters.commandsSent} ↓{counters.eventsReceived}
      </span>
      <span className="ml-auto tabular-nums">рисуют: {online}</span>
    </div>
  );
}
