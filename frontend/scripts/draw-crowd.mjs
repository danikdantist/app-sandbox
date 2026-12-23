/**
 * Many synthetic players on the shared board.
 *
 * One real browser tab is the observer. This process opens N WebSocket clients with the same access token
 * (the room keys players by connection, not by subject), drains every incoming frame, and draws strokes.
 *
 *   DRAW_TOKEN='eyJ…' npm run crowd -- --players 20 --seconds 120
 *
 * Token: the Authorization header of any /api request in the open sandbox tab, without the "Bearer " prefix.
 * Default socket is the Go listener itself (ws://127.0.0.1:8100/api/draw/ws), so the local Caddy certificate
 * is not involved. Override with DRAW_WS_URL.
 */

import { pathToFileURL } from "node:url";

const PROTOCOL_VERSION = 1;
const BOARD_WIDTH = 1600;
const BOARD_HEIGHT = 1000;
const HEADER_SIZE = 15;
const MAX_STEP = 127;
const DRAFT_EVERY_MS = 35;
const STATUS = { start: 0, move: 1, end: 2, full: 3 };

const JOIN_TYPE = "type.googleapis.com/sandbox.draw.v1.JoinCmd";
const COMMIT_TYPE = "type.googleapis.com/sandbox.draw.v1.CommitStrokeCmd";

function varint(value) {
  const out = [];
  let n = value >>> 0;
  while (n > 0x7f) {
    out.push((n & 0x7f) | 0x80);
    n >>>= 7;
  }
  out.push(n);
  return out;
}

function concat(parts) {
  const size = parts.reduce((n, p) => n + p.length, 0);
  const out = new Uint8Array(size);
  let offset = 0;
  for (const part of parts) {
    out.set(part, offset);
    offset += part.length;
  }
  return out;
}

function tag(field, wire) {
  return Uint8Array.from(varint((field << 3) | wire));
}

function fieldVarint(field, value) {
  return concat([tag(field, 0), Uint8Array.from(varint(value))]);
}

function fieldBytes(field, bytes) {
  const body = typeof bytes === "string" ? new TextEncoder().encode(bytes) : bytes;
  return concat([tag(field, 2), Uint8Array.from(varint(body.length)), body]);
}

/** AuthRequest: protocol version and the raw access token. */
export function encodeAuthRequest(token) {
  return concat([
    fieldVarint(1, PROTOCOL_VERSION),
    fieldBytes(2, new TextEncoder().encode(token)),
  ]);
}

/** CommitStrokeCmd inside an envelope. `stroke` is one packed "full" packet. */
export function encodeCommit(requestId, stroke) {
  return encodeCommand(requestId, COMMIT_TYPE, fieldBytes(1, stroke));
}

/** Envelope around a command. `value` is the already-encoded protobuf body (empty for JoinCmd). */
export function encodeCommand(requestId, typeUrl, value) {
  const parts = [fieldBytes(1, typeUrl)];
  if (value.length > 0) parts.push(fieldBytes(2, value));
  return concat([fieldVarint(1, requestId), fieldBytes(3, concat(parts))]);
}

function readVarint(buf, index) {
  let shift = 0;
  let n = 0;
  let i = index;
  while (i < buf.length) {
    const b = buf[i++];
    n |= (b & 0x7f) << shift;
    if ((b & 0x80) === 0) return [n >>> 0, i];
    shift += 7;
    if (shift > 28) break;
  }
  throw new Error("truncated varint");
}

/** Walks a protobuf message and returns the first varint of `field`, or undefined. */
export function firstVarint(buf, field) {
  let i = 0;
  while (i < buf.length) {
    const [key, afterKey] = readVarint(buf, i);
    i = afterKey;
    const number = key >>> 3;
    const wire = key & 7;
    if (wire === 0) {
      const [value, next] = readVarint(buf, i);
      if (number === field) return value;
      i = next;
    } else if (wire === 2) {
      const [len, next] = readVarint(buf, i);
      i = next + len;
    } else if (wire === 5) {
      i += 4;
    } else if (wire === 1) {
      i += 8;
    } else {
      throw new Error(`unsupported wire type ${wire}`);
    }
  }
  return undefined;
}

function clamp(v, max) {
  return Math.min(max, Math.max(0, Math.round(v)));
}

function normalize(points) {
  const out = [];
  for (const p of points) {
    const next = { x: clamp(p.x, 65535), y: clamp(p.y, 65535) };
    const prev = out[out.length - 1];
    if (!prev) {
      out.push(next);
      continue;
    }
    const dx = next.x - prev.x;
    const dy = next.y - prev.y;
    const steps = Math.ceil(Math.max(Math.abs(dx), Math.abs(dy)) / MAX_STEP);
    for (let k = 1; k < steps; k++) {
      out.push({ x: prev.x + Math.round((dx * k) / steps), y: prev.y + Math.round((dy * k) / steps) });
    }
    out.push(next);
  }
  return out;
}

/** One stroke packet, same layout as features/draw/strokeCodec.ts. */
export function packStroke(packet) {
  const points = normalize(packet.points);
  const out = new Uint8Array(HEADER_SIZE + (points.length - 1) * 2);
  const view = new DataView(out.buffer);
  out[0] = STATUS[packet.status] | (packet.eraser ? 1 << 2 : 0);
  view.setUint16(1, packet.strokeId & 0xffff, true);
  view.setUint16(3, packet.seq & 0xffff, true);
  out[5] = packet.size;
  out[6] = packet.color.r;
  out[7] = packet.color.g;
  out[8] = packet.color.b;
  view.setUint16(9, points.length, true);
  view.setUint16(11, points[0].x, true);
  view.setUint16(13, points[0].y, true);
  for (let i = 1; i < points.length; i++) {
    view.setInt8(HEADER_SIZE + (i - 1) * 2, points[i].x - points[i - 1].x);
    view.setInt8(HEADER_SIZE + (i - 1) * 2 + 1, points[i].y - points[i - 1].y);
  }
  return out;
}

function frame(lane, payload) {
  const out = new Uint8Array(payload.length + 1);
  out[0] = lane;
  out.set(payload, 1);
  return out;
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/** A wandering line that stays on the board and inside one fast packet. */
export function wander(random, from) {
  let x = from?.x ?? 80 + Math.floor(random() * (BOARD_WIDTH - 160));
  let y = from?.y ?? 80 + Math.floor(random() * (BOARD_HEIGHT - 160));
  const points = [{ x, y }];
  const count = 18 + Math.floor(random() * 22);
  let dx = Math.floor(random() * 17) - 8;
  let dy = Math.floor(random() * 17) - 8;
  for (let i = 0; i < count; i++) {
    dx = Math.max(-10, Math.min(10, dx + Math.floor(random() * 7) - 3));
    dy = Math.max(-10, Math.min(10, dy + Math.floor(random() * 7) - 3));
    if (dx === 0 && dy === 0) dx = 4;
    x = Math.max(8, Math.min(BOARD_WIDTH - 8, x + dx));
    y = Math.max(8, Math.min(BOARD_HEIGHT - 8, y + dy));
    points.push({ x, y });
  }
  return points;
}

function hueColor(index, total) {
  const h = (index * 360) / total;
  const s = 0.65;
  const l = 0.45;
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = l - c / 2;
  let r = 0;
  let g = 0;
  let b = 0;
  if (h < 60) [r, g, b] = [c, x, 0];
  else if (h < 120) [r, g, b] = [x, c, 0];
  else if (h < 180) [r, g, b] = [0, c, x];
  else if (h < 240) [r, g, b] = [0, x, c];
  else if (h < 300) [r, g, b] = [x, 0, c];
  else [r, g, b] = [c, 0, x];
  return {
    r: Math.round((r + m) * 255),
    g: Math.round((g + m) * 255),
    b: Math.round((b + m) * 255),
  };
}

function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

class Inbox {
  constructor(socket) {
    this.reliable = [];
    this.fast = 0;
    this.notify = () => {};
    socket.addEventListener("message", (event) => {
      const data = new Uint8Array(event.data);
      if (data[0] === 1) this.fast++;
      else if (data[0] === 0) this.reliable.push(data.subarray(1));
      this.notify();
    });
  }

  async wait(predicate, timeoutMs, label) {
    const deadline = Date.now() + timeoutMs;
    for (;;) {
      // Synchronous scan: a socket event cannot land in the middle of it.
      for (let i = 0; i < this.reliable.length; ) {
        if (predicate(this.reliable[i])) return this.reliable.splice(i, 1)[0];
        this.reliable.splice(i, 1);
      }
      const left = deadline - Date.now();
      if (left <= 0) throw new Error(label);
      await new Promise((resolve) => {
        const timer = setTimeout(resolve, Math.min(50, left));
        this.notify = () => {
          clearTimeout(timer);
          resolve();
        };
      });
    }
  }

  nextReliable(timeoutMs) {
    return this.wait(() => true, timeoutMs, "auth timed out");
  }

  /** The reliable frame whose envelope answers `requestId`. Other frames are drained. */
  reply(requestId, timeoutMs) {
    return this.wait(
      (body) => firstVarint(body, 2) === requestId,
      timeoutMs,
      `no answer to request ${requestId}`,
    );
  }
}

function openSocket(url) {
  return new Promise((resolve, reject) => {
    const socket = new WebSocket(url);
    socket.binaryType = "arraybuffer";
    socket.addEventListener("open", () => resolve(socket), { once: true });
    socket.addEventListener("error", () => reject(new Error(`websocket failed: ${url}`)), { once: true });
  });
}

/**
 * One player: authenticate, join, then draw `strokes` finished lines. Stays connected afterwards so the
 * board keeps counting them and so their socket keeps draining everyone else's drafts.
 */
export async function runPlayer(options) {
  const socket = await openSocket(options.url);
  const inbox = new Inbox(socket);
  const send = (lane, payload) => socket.send(frame(lane, payload));

  send(0, encodeAuthRequest(options.token));
  const auth = await inbox.nextReliable(5000);
  const status = firstVarint(auth, 1);
  if (status !== 1) throw new Error(`auth refused (status ${status})`);

  const live = { socket, committed: 0, fast: () => inbox.fast };
  let requestId = 1;
  send(0, encodeCommand(requestId, JOIN_TYPE, new Uint8Array()));
  await inbox.reply(requestId, 5000);
  options.onReady?.(live);

  const random = mulberry32(options.seed);
  const color = hueColor(options.index, options.players);
  const size = 6 + Math.floor(random() * 10);
  let strokeId = 1;
  let seq = 1;
  let cursor = undefined;

  const deadline = options.seconds ? Date.now() + options.seconds * 1000 : 0;
  for (let n = 0; !options.shouldStop() && (deadline ? Date.now() < deadline : n < options.strokes); n++) {
    const points = wander(random, cursor);
    cursor = points[points.length - 1];
    const base = { eraser: false, strokeId, size, color };

    send(1, packStroke({ ...base, status: "start", seq: seq++, points: [points[0]] }));
    let sentUpTo = 0;
    while (sentUpTo < points.length - 1 && !options.shouldStop()) {
      await sleep(DRAFT_EVERY_MS);
      const end = Math.min(points.length - 1, sentUpTo + 6);
      const slice = points.slice(sentUpTo, end + 1);
      const last = end === points.length - 1;
      send(1, packStroke({ ...base, status: last ? "end" : "move", seq: seq++, points: slice }));
      sentUpTo = end;
    }

    requestId = (requestId + 1) & 0xffff || 1;
    const full = packStroke({ ...base, status: "full", seq: seq++, points });
    send(0, encodeCommit(requestId, full));
    await inbox.reply(requestId, 5000);
    live.committed++;
    strokeId = (strokeId + 1) & 0xffff || 1;
    await sleep(40 + Math.floor(random() * 120));
  }

  return live;
}

function parseArgs(argv) {
  const out = { players: 20, strokes: 30, seconds: 0, url: process.env.DRAW_WS_URL || "ws://127.0.0.1:8100/api/draw/ws" };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    const next = argv[i + 1];
    if (arg === "--players") out.players = Number(next);
    else if (arg === "--strokes") out.strokes = Number(next);
    else if (arg === "--seconds") out.seconds = Number(next);
    else if (arg === "--url") out.url = next;
    else if (arg === "--token") out.token = next;
    else continue;
    i++;
  }
  out.token = (out.token || process.env.DRAW_TOKEN || "").replace(/^Bearer\s+/i, "").trim();
  return out;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (!args.token) {
    console.error("Access token required: DRAW_TOKEN=… npm run crowd — or --token. Copy it from the Authorization header of any /api request.");
    process.exit(1);
  }
  if (!Number.isInteger(args.players) || args.players < 1 || !Number.isInteger(args.strokes) || args.strokes < 1) {
    console.error("--players and --strokes must be integers of 1 or more");
    process.exit(1);
  }
  if (!Number.isInteger(args.seconds) || args.seconds < 0) {
    console.error("--seconds must be an integer of 0 or more");
    process.exit(1);
  }

  const howLong = args.seconds ? `${args.seconds}s` : `${args.strokes} strokes`;
  console.log(`Connecting ${args.players} players to ${args.url}, drawing for ${howLong}. Watch the board in the browser. Stop with Ctrl+C.`);

  let stop = false;
  const players = [];
  const shutdown = () => {
    stop = true;
    for (const player of players) {
      try {
        player.socket.close();
      } catch {
        // already closed
      }
    }
  };
  process.on("SIGINT", () => {
    shutdown();
    process.exit(0);
  });

  const tasks = [];
  for (let index = 0; index < args.players; index++) {
    tasks.push(
      runPlayer({
        url: args.url,
        token: args.token,
        index,
        players: args.players,
        strokes: args.strokes,
        seconds: args.seconds,
        seed: 1000 + index * 97,
        shouldStop: () => stop,
        onReady(player) {
          players.push(player);
          console.log(`player ${index + 1} seated`);
        },
      }),
    );
    await sleep(30);
  }

  const report = setInterval(() => {
    const strokes = players.reduce((n, p) => n + p.committed, 0);
    const fast = players.reduce((n, p) => n + p.fast(), 0);
    console.log(`seated ${players.length}, strokes committed ${strokes}, remote packets read ${fast}`);
  }, 2000);

  await Promise.all(tasks);
  clearInterval(report);
  const strokes = players.reduce((n, p) => n + p.committed, 0);
  console.log(`Done: ${players.length} players, ${strokes} strokes. Sockets stay open so the board still shows them. Ctrl+C closes them.`);
  await new Promise(() => {});
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href;
if (invoked) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.message : error);
    process.exit(1);
  });
}
