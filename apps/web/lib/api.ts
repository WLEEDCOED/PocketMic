import { createHmac, randomBytes, randomInt } from "node:crypto";
import { createClient } from "@supabase/supabase-js";
import { cloudflareStun, pairingCode, pairingToken, type Session } from "@pocketmic/protocol";
import { z } from "zod";

const uuid = z.uuid();
const name = z.string().trim().min(1).max(36).regex(/^[^\p{Cc}\p{Cf}]+$/u);
const session = z.strictObject({ id: uuid });
const generation = z.strictObject({ id: uuid, generation: z.int().min(1).max(1000) });
const inputs = {
  create: z.strictObject({ name, relayOnly: z.boolean().optional() }),
  redeem: z.strictObject({ name, credential: z.string().regex(new RegExp(pairingToken.source + "|" + pairingCode.source)) }),
  approve: session, reject: session, revoke: session, heartbeat: session,
  reconnect: generation, ice: generation,
};
type Action = keyof typeof inputs;
const actionRates: Record<Action, [number, number]> = {
  create: [6, 300], redeem: [8, 300], approve: [20, 60], reject: [20, 60],
  revoke: [20, 60], heartbeat: [40, 60], reconnect: [8, 300], ice: [12, 300],
};
const overrides = z.partialRecord(z.enum(Object.keys(inputs) as [Action, ...Action[]]), z.tuple([z.int().min(1).max(1000), z.int().min(10).max(3600)]));
const cfResponse = z.object({
  iceServers: z.array(z.object({
    urls: z.array(z.string().regex(/^(?:stun:stun\.cloudflare\.com|turns?:turn\.cloudflare\.com):\d+(?:\?transport=(?:tcp|udp))?$/)).max(12),
    username: z.string().max(512).optional(), credential: z.string().max(512).optional(),
  })).max(8),
});

class ApiError extends Error {
  readonly code: string;
  readonly status: number;

  constructor(code: string, status: number) {
    super(code);
    this.code = code;
    this.status = status;
  }
}

class ConfigurationError extends Error {
  readonly variable: string;

  constructor(variable: string) {
    super("Invalid PocketMic deployment configuration");
    this.variable = variable;
  }
}

function number(value: string | undefined, fallback: number, min: number, max: number) {
  return z.coerce.number().int().min(min).max(max).parse(value ?? fallback);
}

function configuration() {
  const address = z.url().safeParse(process.env.NEXT_PUBLIC_SUPABASE_URL);
  if (!address.success) throw new ConfigurationError("NEXT_PUBLIC_SUPABASE_URL");
  const url = new URL(address.data);
  const isLocal = process.env.NODE_ENV !== "production" && ["localhost", "127.0.0.1"].includes(url.hostname);
  if ((url.protocol !== "https:" && !(isLocal && url.protocol === "http:"))
    || url.username || url.password || url.pathname !== "/" || url.search || url.hash) {
    throw new ConfigurationError("NEXT_PUBLIC_SUPABASE_URL");
  }
  const key = process.env.NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY;
  if (!key || key.length < 20 || !(key.startsWith("sb_publishable_") || (isLocal && key.startsWith("eyJ")))) {
    throw new ConfigurationError("NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY");
  }
  const secret = process.env.SUPABASE_SECRET_KEY;
  if (!secret || secret.length < 20 || !(secret.startsWith("sb_secret_") || (isLocal && secret.startsWith("eyJ")))) {
    throw new ConfigurationError("SUPABASE_SECRET_KEY");
  }
  const pepper = process.env.PAIRING_HMAC_KEY;
  if (!pepper || pepper.length < 32) throw new ConfigurationError("PAIRING_HMAC_KEY");
  return {
    url: url.origin,
    key,
    secret,
    pepper,
    turn: process.env.TURN_ENABLED === "true",
    max: number(process.env.MAX_ACTIVE_SESSIONS, 8, 1, 10000),
    pairing: number(process.env.PAIRING_EXPIRATION_SECONDS, 180, 30, 600),
    session: number(process.env.SESSION_EXPIRATION_SECONDS, 1800, 120, 7200),
    rates: overrides.parse(JSON.parse(process.env.RATE_LIMIT_CONFIGURATION || "{}")),
  };
}

function privateJson(data: object, status = 200) {
  return Response.json(data, { status, headers: { "Cache-Control": "private, no-store", "Vary": "Authorization, Origin" } });
}

async function readBody(request: Request) {
  if (!/^application\/json(?:\s*;|$)/i.test(request.headers.get("content-type") || "")) throw new ApiError("invalid_content_type", 415);
  const cap = 2048;
  if (!request.body || Number(request.headers.get("content-length")) > cap) throw new ApiError("request_size", 413);
  const reader = request.body.getReader();
  const bytes = new Uint8Array(cap);
  let count = 0;
  while (true) {
    const { value, done } = await reader.read();
    if (done) break;
    if (count + value.length > cap) {
      await reader.cancel();
      throw new ApiError("request_size", 413);
    }
    bytes.set(value, count);
    count += value.length;
  }
  try { return JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes.subarray(0, count))) as unknown; }
  catch { throw new ApiError("invalid_json", 400); }
}

function originCheck(request: Request) {
  const origin = request.headers.get("origin");
  const ownOrigin = new URL(request.url).origin;
  const allowed = [ownOrigin, process.env.NEXT_PUBLIC_APP_URL, process.env.VERCEL_URL && "https://" + process.env.VERCEL_URL];
  if (origin && !allowed.includes(origin)) throw new ApiError("origin_denied", 403);
}

function backend(url: string, key: string, timeout = 7000) {
  return createClient(url, key, {
    auth: { persistSession: false, autoRefreshToken: false, detectSessionInUrl: false },
    global: { fetch: (input, init) => fetch(input, {
      ...init,
      signal: init?.signal ? AbortSignal.any([init.signal, AbortSignal.timeout(timeout)]) : AbortSignal.timeout(timeout),
      cache: "no-store",
      redirect: "error",
    }) },
  });
}

function turnConfigured(c: ReturnType<typeof configuration>) {
  return Boolean(c.turn && process.env.CLOUDFLARE_TURN_KEY_ID && process.env.CLOUDFLARE_TURN_API_TOKEN);
}

export async function availability() {
  let c: ReturnType<typeof configuration>;
  try {
    c = configuration();
  } catch (error) {
    if (process.env.VERCEL && error instanceof ConfigurationError) {
      console.warn("PocketMic deployment configuration is invalid", { variable: error.variable });
    }
    return { configured: false, ready: false, turnConfigured: false, reason: "unconfigured" };
  }
  const state = { configured: true, turnConfigured: turnConfigured(c) };
  try {
    const check = await backend(c.url, c.secret, 3000).rpc("pm_health");
    if (!check.error && check.data === true) return { ...state, ready: true };
  } catch {
    // Provider errors are reduced to a public readiness state.
  }
  return { ...state, ready: false, reason: "database_unavailable" };
}

async function ice(s: Session, enabled: boolean) {
  const direct = [{ urls: [cloudflareStun] }];
  if (!enabled) {
    if (s.relayOnly) throw new ApiError("relay_unavailable", 503);
    return { iceServers: direct, turnAvailable: false };
  }
  try {
    const key = z.string().regex(/^[\w-]+$/).parse(process.env.CLOUDFLARE_TURN_KEY_ID);
    const token = z.string().min(10).parse(process.env.CLOUDFLARE_TURN_API_TOKEN);
    const ttl = number(process.env.TURN_CREDENTIAL_TTL_SECONDS, 1800, 60, 7200);
    const result = await fetch("https://rtc.live.cloudflare.com/v1/turn/keys/" + key + "/credentials/generate-ice-servers", {
      method: "POST", redirect: "error",
      headers: { Authorization: "Bearer " + token, "Content-Type": "application/json" },
      body: JSON.stringify({ ttl }), cache: "no-store", signal: AbortSignal.timeout(5000),
    });
    if (!result.ok) throw new Error("TURN provider");
    const provided = cfResponse.parse(await result.json()).iceServers
      .filter((server) => server.username && server.credential)
      .map((server) => ({ ...server, urls: server.urls.filter((u) => u.startsWith("turn") && !u.includes(":53?")) }))
      .filter((server) => server.urls.length > 0);
    if (provided.length === 0) throw new Error("No TURN servers");
    return { iceServers: [...direct, ...provided], turnAvailable: true, expiresIn: ttl };
  } catch {
    if (s.relayOnly) throw new ApiError("relay_unavailable", 503);
    return { iceServers: direct, turnAvailable: false };
  }
}

export async function handle(request: Request, action: Action) {
  try {
    originCheck(request);
    const access = /^Bearer ([\w.-]{20,6144})$/.exec(request.headers.get("authorization") || "")?.[1];
    if (!access) throw new ApiError("unauthorized", 401);
    const input = inputs[action].safeParse(await readBody(request));
    if (!input.success) throw new ApiError("invalid_input", 400);
    const c = configuration();
    const user = await backend(c.url, c.key).auth.getUser(access);
    const actor = user.data.user;
    if (!actor?.is_anonymous || user.error) throw new ApiError("unauthorized", 401);
    const admin = backend(c.url, c.secret);
    const hash = (scope: string, value: string) => createHmac("sha256", c.pepper).update(scope + ":" + value).digest("hex");
    const limit = async (scope: string, max: number, seconds: number) => {
      const hit = await admin.rpc("pm_rate", { p_scope: scope, p_limit: max, p_seconds: seconds });
      if (hit.error) throw new ApiError("service_unavailable", 503);
      if (!hit.data) throw new ApiError("rate_limited", 429);
    };
    const [max, seconds] = c.rates[action] || actionRates[action];
    await limit(hash("actor:" + action, actor.id), max, seconds);
    if (action === "redeem" || action === "create") {
      const ip = request.headers.get("x-vercel-forwarded-for")?.split(",")[0]?.trim()
        || (process.env.VERCEL ? "unknown" : "development");
      await limit(hash("origin:" + action, ip), max * 5, seconds);
    }

    const args: Record<string, string | number | boolean> = { p_action: action, p_actor: actor.id };
    const data = input.data;
    if ("id" in data) args.p_id = data.id;
    if ("generation" in data && typeof data.generation === "number") args.p_generation = data.generation;
    if ("name" in data && typeof data.name === "string") args.p_name = data.name;
    let qr: string | undefined;
    let code: string | undefined;
    if (action === "create") {
      if ("relayOnly" in data && data.relayOnly && !turnConfigured(c)) throw new ApiError("relay_unavailable", 503);
      qr = randomBytes(32).toString("base64url");
      const alphabet = "23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
      code = Array.from({ length: 8 }, () => alphabet[randomInt(alphabet.length)]).join("");
      Object.assign(args, { p_hash: hash("qr", qr), p_code_hash: hash("code", code), p_seconds: c.pairing, p_max: c.max,
        p_relay_only: "relayOnly" in data && data.relayOnly === true });
    }
    if (action === "redeem" && "credential" in data) {
      const isQr = pairingToken.test(data.credential);
      args[isQr ? "p_hash" : "p_code_hash"] = hash(isQr ? "qr" : "code", data.credential);
    }
    if (action === "approve") args.p_seconds = c.session;
    const result = await admin.rpc("pm_session", args);
    if (result.error?.code === "P0001") throw new ApiError("capacity", 429);
    if (result.error) throw new ApiError("service_unavailable", 503);
    if (!result.data) throw new ApiError(action === "redeem" ? "invalid_pairing" : "session_unavailable", 404);
    if (action === "ice") return privateJson(await ice(result.data as Session, c.turn));
    return privateJson({ session: result.data, qr, code }, action === "create" ? 201 : 200);
  } catch (error) {
    if (error instanceof ApiError) return privateJson({ error: error.code }, error.status);
    return privateJson({ error: "service_unavailable" }, 503);
  }
}
