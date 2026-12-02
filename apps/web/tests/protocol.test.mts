import assert from "node:assert/strict";
import test from "node:test";
import { parseSignal, pairingCode, pairingToken } from "../../../packages/shared-types/index.ts";

test("pairing formats are strict", () => {
  assert.ok(pairingCode.test("ABCD289J"));
  assert.ok(!pairingCode.test("ABCD280J"));
  assert.ok(!pairingCode.test("prefixABCD289J"));
  assert.ok(pairingToken.test("x".repeat(43)));
  assert.ok(!pairingToken.test("x".repeat(44)));
});

test("peer signaling validates generation, direction and size", () => {
  const offer = { from: "phone", generation: 1, kind: "offer", data: "v=0\r\n" };
  assert.deepEqual(parseSignal(offer, 1, "phone"), offer);
  assert.equal(parseSignal(offer, 2, "phone"), undefined);
  assert.equal(parseSignal(offer, 1, "desktop"), undefined);
  assert.equal(parseSignal({ ...offer, kind: "answer" }, 1, "phone"), undefined);
  assert.equal(parseSignal({ ...offer, data: "v=0" + "x".repeat(32_768) }, 1, "phone"), undefined);
});

test("candidate fields are bounded and normalized", () => {
  const candidate = { candidate: "candidate:1 1 udp 2122260223 127.0.0.1 51000 typ host", sdpMid: "0", sdpMLineIndex: 0 };
  const ice = { from: "desktop", generation: 1, kind: "ice", data: candidate };
  assert.equal(parseSignal(ice, 1, "desktop")?.kind, "ice");
  assert.equal(parseSignal({ ...ice, data: { ...candidate, sdpMLineIndex: 1 } }, 1, "desktop"), undefined);
});
