#!/usr/bin/env node
// A toast sent through one backend of app-sandbox arrives on the platform WebSocket. Run by check.sh.
//
//   node ws-toast.mjs /api/go|/api/rust
//
// Environment: DIM_WS_CLIENT (path of dim-infra/scripts/lib/ws-client.mjs), WS_HOST, CA_FILE, APP_HOST, TOKEN.
import https from "node:https";
import { pathToFileURL } from "node:url";

const { ca, connect, edge, env, fail, fields, helloFrame, text } = await import(pathToFileURL(process.env.DIM_WS_CLIENT).href);

const sandboxHost = env("APP_HOST");
const allowedOrigin = `https://${sandboxHost}`;

const sendToast = (token, prefix = "/api/go") =>
  new Promise((resolve, reject) => {
    const req = https.request(
      {
        host: edge,
        port: 443,
        servername: sandboxHost,
        ca,
        method: "POST",
        path: `${prefix}/sandbox.notify.v1.Notify/SendToast`,
        headers: {
          Host: sandboxHost,
          Authorization: `Bearer ${token}`,
          "Content-Type": "application/json",
          "Connect-Protocol-Version": "1",
        },
      },
      (res) => {
        let body = "";
        res.on("data", (c) => (body += c));
        res.on("end", () => resolve({ status: res.statusCode, body }));
      },
    );
    req.on("error", reject);
    req.end("{}");
  });

const runToastCheck = async (prefix) => {
  const token = env("TOKEN");
  const ws = await connect(allowedOrigin);
  if (ws.status !== 101) fail(`upgrade answered ${ws.status}`);
  ws.send(helloFrame(token));
  const welcome = await ws.next(5000);
  if (!welcome || !fields(welcome).has(2)) fail("no Welcome after Hello");

  const reply = await sendToast(token, prefix);
  if (reply.status !== 200) fail(`SendToast (${prefix}) answered ${reply.status}: ${reply.body}`);
  if (JSON.parse(reply.body).delivered !== true) fail(`SendToast (${prefix}) did not report delivery: ${reply.body}`);

  const frame = await ws.next(5000);
  if (!frame) fail(`no event after SendToast (${prefix})`);
  const event = fields(fields(frame).get(8)?.[0] ?? Buffer.alloc(0));
  const name = text(event.get(2));
  const envelope = fields(event.get(3)?.[0] ?? Buffer.alloc(0));
  const type = text(envelope.get(1));
  const toastText = text(fields(envelope.get(2)?.[0] ?? Buffer.alloc(0)).get(1));
  if (name !== "notify" || type !== "sandbox.notify.v1.Toast") fail(`unexpected event ${name} / ${type}`);
  if (!toastText.startsWith("Привет, я пришёл из WS")) fail(`unexpected toast text: ${toastText}`);
  ws.close();
  console.log(`toast (${prefix}): ${toastText}`);
};

await runToastCheck(process.argv[2] ?? "/api/go");
