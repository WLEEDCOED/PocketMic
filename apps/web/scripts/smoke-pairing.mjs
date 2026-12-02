import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { createClient } from "@supabase/supabase-js";

function httpsOrigin(value, label) {
  if (!value) throw new Error(label + " must be set");
  const url = new URL(value);
  if (url.protocol !== "https:" || url.username || url.password || url.pathname !== "/" || url.search || url.hash) {
    throw new Error(label + " must be an HTTPS origin");
  }
  return url.origin;
}

const app = httpsOrigin(process.env.NEXT_PUBLIC_APP_URL, "NEXT_PUBLIC_APP_URL");
const supabase = httpsOrigin(process.env.NEXT_PUBLIC_SUPABASE_URL, "NEXT_PUBLIC_SUPABASE_URL");
const key = process.env.NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY;
if (!key?.startsWith("sb_publishable_")) throw new Error("Set the Supabase publishable key");

const ready = await fetch(app + "/api/health", { signal: AbortSignal.timeout(6000) });
const readiness = await ready.json();
assert.ok(ready.ok && readiness.ready === true, "Production database readiness is required");
assert.equal(readiness.turnConfigured, false, "TURN must be disabled");
const clients = [];
let desktop;
let approved;
let pairing;

async function anonymous() {
  const client = createClient(supabase, key, { auth: { persistSession: false, autoRefreshToken: false, detectSessionInUrl: false } });
  clients.push(client);
  const signIn = await client.auth.signInAnonymously();
  assert.ok(!signIn.error && signIn.data.session, "Anonymous Auth failed");
  const token = signIn.data.session.access_token;
  await client.realtime.setAuth(token);
  return { client, token };
}

async function api(actor, route, payload, expected = 200) {
  const response = await fetch(app + "/api/" + route, {
    method: "POST", signal: AbortSignal.timeout(10_000), redirect: "error",
    headers: { Authorization: "Bearer " + actor.token, "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  assert.equal(response.status, expected, route + " returned an unexpected status");
  return response.json();
}

async function join(actor, topic, privateChannel, listen) {
  const channel = actor.client.channel(topic, { config: {
    private: privateChannel, broadcast: { self: false, ack: true }, presence: { enabled: false },
  } });
  listen?.(channel);
  const joined = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("Realtime did not produce a subscription verdict")), 8000);
    channel.subscribe((status) => {
      if (status === "SUBSCRIBED" || status === "CHANNEL_ERROR") {
        clearTimeout(timer);
        resolve(status === "SUBSCRIBED");
      }
    });
  });
  return { channel, joined };
}

async function roundTrip(source, challenge, received) {
  assert.equal(await source.send({ type: "broadcast", event: "smoke", payload: { challenge } }), "ok");
  const timeout = setTimeout(() => received.reject(new Error("Approved private broadcast was not delivered")), 5000);
  try { await received.promise; } finally { clearTimeout(timeout); }
}

try {
  desktop = await anonymous();
  const phone = await anonymous();
  const other = await anonymous();
  pairing = await api(desktop, "pairing/create", { name: "PocketMic smoke desktop" }, 201);
  const id = pairing.session.id;
  const pending = await api(phone, "pairing/redeem", { name: "PocketMic smoke phone", credential: pairing.qr });
  assert.equal(pending.session.state, "pending");
  assert.ok(!pending.session.topic, "Pending phones must not receive a signaling topic");
  await api(other, "pairing/redeem", { name: "PocketMic smoke unrelated", credential: pairing.code }, 404);
  await api(phone, "pairing/approve", { id }, 404);
  await api(other, "session/heartbeat", { id }, 404);
  await api(phone, "ice/credentials", { id, generation: pending.session.generation }, 404);

  approved = (await api(desktop, "pairing/approve", { id })).session;
  const { session: phoneView } = await api(phone, "session/heartbeat", { id });
  assert.ok(phoneView.topic === approved.topic, "Approved members must receive the same topic");
  assert.equal((await join(other, approved.topic, true)).joined, false, "Unrelated user joined a private topic");
  assert.equal((await join(other, "pm-smoke-" + randomUUID(), false)).joined, false, "Project accepted a public channel");
  const sender = await join(phone, approved.topic, true);
  const challenge = randomUUID();
  const received = Promise.withResolvers();
  const receiver = await join(desktop, approved.topic, true, (channel) => {
    channel.on("broadcast", { event: "smoke" }, ({ payload }) => {
      if (payload?.challenge === challenge) received.resolve(true);
    });
  });
  assert.ok(sender.joined && receiver.joined, "Approved private channel failed");
  await roundTrip(sender.channel, challenge, received);
  const ice = await api(phone, "ice/credentials", { id, generation: approved.generation });
  assert.equal(ice.turnAvailable, false);
  assert.ok(ice.iceServers.every(({ urls }) => urls.every((url) => url.startsWith("stun:"))));

  const next = (await api(phone, "session/reconnect", { id, generation: approved.generation })).session;
  assert.equal(next.generation, approved.generation + 1, "Reconnect did not rotate the generation");
  assert.ok(next.topic && next.topic !== approved.topic, "Reconnect did not rotate the topic");
  await api(phone, "ice/credentials", { id, generation: approved.generation }, 404);
  const revoked = (await api(desktop, "session/revoke", { id })).session;
  assert.equal(revoked.state, "revoked");
  await api(phone, "ice/credentials", { id, generation: next.generation }, 404);
  assert.equal((await join(phone, next.topic, true)).joined, false, "Revoked phone rejoined the topic");
  console.log("Anonymous Auth, atomic pairing, approval, private signaling, direct ICE, reconnect and revocation passed.");
} finally {
  if (desktop && pairing?.session?.id) {
    await api(desktop, "session/revoke", { id: pairing.session.id }).catch(() => {});
  }
  await Promise.allSettled(clients.map(async (client) => {
    await client.removeAllChannels();
    client.realtime.disconnect();
    await client.auth.signOut({ scope: "local" });
  }));
}
