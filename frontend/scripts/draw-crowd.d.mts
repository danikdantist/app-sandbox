import type { Point, StrokePacket } from "../src/features/draw/strokeCodec";

/** Types for the plain-JS stress script, so tests can import it under `strict`. */

export interface CrowdPlayer {
  socket: WebSocket;
  /** Strokes the server confirmed for this player. */
  committed: number;
  /** Fast packets from other players read so far. */
  fast(): number;
}

export interface RunPlayerOptions {
  url: string;
  token: string;
  index: number;
  players: number;
  strokes: number;
  /** Draw until this many seconds pass. 0 means use `strokes` instead. */
  seconds: number;
  seed: number;
  shouldStop(): boolean;
  onReady?(player: CrowdPlayer): void;
}

export function encodeAuthRequest(token: string): Uint8Array;
export function encodeCommand(requestId: number, typeUrl: string, value: Uint8Array): Uint8Array;
export function encodeCommit(requestId: number, stroke: Uint8Array): Uint8Array;
export function firstVarint(buf: Uint8Array, field: number): number | undefined;
export function packStroke(packet: StrokePacket): Uint8Array;
export function wander(random: () => number, from?: Point): Point[];
export function runPlayer(options: RunPlayerOptions): Promise<CrowdPlayer>;
