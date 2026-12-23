import { Badge } from "@/components/ui/badge";
import { formatLatency } from "@/lib/latency";
import { useConnectionLatency, useConnectionState } from "@/realtime/react";

// What the user reads for each state of the socket, and the badge that goes with it.
const view = {
  idle: { label: "Сокет: выключен", variant: "outline" },
  connecting: { label: "Сокет: подключаемся…", variant: "secondary" },
  online: { label: "Сокет: на связи", variant: "success" },
  offline: { label: "Сокет: нет связи", variant: "destructive" },
} as const;

/** The state of the realtime socket and, while it is online, the latest ping, for the page header. */
export function ConnectionBadge() {
  const state = useConnectionState();
  const latency = formatLatency(useConnectionLatency());
  const { label, variant } = view[state];
  return (
    <Badge variant={variant} data-state={state} aria-live="polite">
      {label}
      {/* The number changes every few seconds: a screen reader should hear the state, not the ping. */}
      {state === "online" && latency && <span aria-hidden="true"> · {latency}</span>}
    </Badge>
  );
}
