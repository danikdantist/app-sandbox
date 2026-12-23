import { exposeTaskHandler } from "@/lib/worker/taskRunner";
import {
  BoardEngine,
  type BoardCanvasContext,
  type BoardEngineRequest,
  type BoardEngineResponse,
  type CanvasLayer,
} from "./engine";

function makeOffscreenLayer(width: number, height: number): CanvasLayer {
  const canvas = new OffscreenCanvas(width, height);
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("2D context unavailable on OffscreenCanvas");
  return { source: canvas, ctx: ctx as unknown as BoardCanvasContext };
}

function uniqueStandaloneBuffers(chunks: readonly Uint8Array[]): Transferable[] {
  const seen = new Set<ArrayBuffer>();
  for (const chunk of chunks) {
    if (
      chunk.buffer instanceof ArrayBuffer &&
      chunk.byteOffset === 0 &&
      chunk.byteLength === chunk.buffer.byteLength
    ) {
      seen.add(chunk.buffer);
    }
  }
  return [...seen];
}

const engine = new BoardEngine(makeOffscreenLayer);

exposeTaskHandler<BoardEngineRequest, BoardEngineResponse>(engine, {
  transferResult(response) {
    if (response.type === "preparedCommit") {
      return uniqueStandaloneBuffers(response.packets);
    }
    return [];
  },
});
