import { useCallback, useMemo, useState } from "react";
import type { BackendKind } from "@/api/transport";
import { Card, CardContent } from "@/components/ui/card";
import { useShowToast } from "@/components/feedback/Toaster";
import { BoardCanvas } from "./BoardCanvas";
import { BackendChoice, BlockWebTransportToggle, BrushControls, ConnectionInfo, type BrushSettings } from "./DrawPanel";
import type { StrokeOutcome } from "./controller";
import { parseHexColor } from "./strokeCodec";
import { useDrawSession } from "./useDrawSession";

/** The shared board: draw with the others, over WebTransport or, when it does not work, WebSocket. */
export function DrawWorkspace() {
  const [backend, setBackend] = useState<BackendKind>("go");
  const [brush, setBrush] = useState<BrushSettings>({ color: "#1d4ed8", size: 8, eraser: false });

  // Remounting DrawBoard on backend change cleanly closes the old fast session, clears the canvas,
  // and connects to the chosen backend's endpoints.
  return <DrawBoard key={backend} backend={backend} onBackendChange={setBackend} brush={brush} onBrushChange={setBrush} />;
}

function DrawBoard({
  backend,
  onBackendChange,
  brush,
  onBrushChange,
}: {
  backend: BackendKind;
  onBackendChange: (next: BackendKind) => void;
  brush: BrushSettings;
  onBrushChange: (next: BrushSettings) => void;
}) {
  const session = useDrawSession(backend);
  const showToast = useShowToast();

  const recorderBrush = useMemo(
    () => ({ size: brush.size, color: parseHexColor(brush.color), eraser: brush.eraser }),
    [brush],
  );

  const onOutcome = useCallback(
    (outcome: StrokeOutcome) => {
      if (outcome.kind === "rejected") showToast(outcome.reason);
      if (outcome.kind === "unconfirmed") showToast("Сервер не подтвердил штрих. Он может появиться позже.");
    },
    [showToast],
  );

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-4">
        <BackendChoice value={backend} onChange={onBackendChange} />
        <BlockWebTransportToggle pressed={session.webTransportBlocked} onChange={session.setWebTransportBlocked} />
      </div>
      <Card size="sm">
        <CardContent className="flex flex-col gap-3">
          <ConnectionInfo status={session.status} counters={session.counters} online={session.online} latencyMs={session.latencyMs} />
          <BrushControls brush={brush} onChange={onBrushChange} />
        </CardContent>
      </Card>
      <BoardCanvas
        surface={session.surface}
        ink={session.ink}
        pen={session.pen}
        brush={recorderBrush}
        onOutcome={onOutcome}
      />
    </div>
  );
}
