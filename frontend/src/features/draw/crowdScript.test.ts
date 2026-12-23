import { create, toBinary } from "@bufbuild/protobuf";
import { anyPack } from "@bufbuild/protobuf/wkt";
import { AuthRequestSchema, EnvelopeSchema } from "@dim/fast/gen/dim/fast/v1/fast_pb";
import { CommitStrokeCmdSchema, JoinCmdSchema } from "@/gen/sandbox/draw/v1/draw_pb";
import { describe, expect, it } from "vitest";
import { encodeAuthRequest, encodeCommit, encodeCommand, packStroke as crowdPack } from "../../../scripts/draw-crowd.mjs";
import { packStroke } from "./strokeCodec";

const token = "header.payload.sig";

describe("draw crowd wire format", () => {
  it("encodes the auth request the way the fast library does", () => {
    const library = toBinary(
      AuthRequestSchema,
      create(AuthRequestSchema, { protocolVersion: 1, credentials: new TextEncoder().encode(token) }),
    );
    expect([...encodeAuthRequest(token)]).toEqual([...library]);
  });

  it("encodes a join the way the fast library does", () => {
    const library = toBinary(
      EnvelopeSchema,
      create(EnvelopeSchema, { requestId: 1, payload: anyPack(JoinCmdSchema, create(JoinCmdSchema)) }),
    );
    expect([...encodeCommand(1, "type.googleapis.com/sandbox.draw.v1.JoinCmd", new Uint8Array())]).toEqual([...library]);
  });

  it("encodes a commit and the stroke the way the board does", () => {
    const packet = {
      status: "full" as const,
      eraser: false,
      strokeId: 3,
      seq: 4,
      size: 8,
      color: { r: 1, g: 2, b: 3 },
      points: [
        { x: 10, y: 10 },
        { x: 20, y: 12 },
      ],
    };
    const stroke = packStroke(packet);
    expect([...crowdPack(packet)]).toEqual([...stroke]);
    const library = toBinary(
      EnvelopeSchema,
      create(EnvelopeSchema, {
        requestId: 7,
        payload: anyPack(CommitStrokeCmdSchema, create(CommitStrokeCmdSchema, { stroke })),
      }),
    );
    expect([...encodeCommit(7, stroke)]).toEqual([...library]);
  });
});
