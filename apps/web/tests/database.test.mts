import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { PGlite } from "@electric-sql/pglite";

test("PostgreSQL migration enforces ownership, single use, leases and private signaling", async (t) => {
  const db = new PGlite();
  t.after(() => db.close());
  await db.exec(`
    create role anon;
    create role authenticated;
    create role service_role;
    create schema auth;
    create schema realtime;
    create function auth.uid() returns uuid language sql stable as
      'select nullif(current_setting(''request.jwt.claim.sub'', true), '''')::uuid';
    create function realtime.topic() returns text language sql stable as
      'select current_setting(''realtime.topic'', true)';
    create table auth.users (id uuid primary key);
    create table realtime.messages (extension text not null, payload jsonb);
    alter table realtime.messages enable row level security;
    grant usage on schema auth, realtime to authenticated;
    grant select, insert on realtime.messages to authenticated;
  `);
  const migration = await readFile(new URL("../../../supabase/migrations/202611290001_pocketmic.sql", import.meta.url), "utf8");
  await db.exec(migration);
  const readiness = await readFile(new URL("../../../supabase/migrations/202611290002_readiness.sql", import.meta.url), "utf8");
  await db.exec(readiness);
  await db.exec("set role service_role");
  assert.equal((await db.query<{ ready: boolean }>("select public.pm_health() as ready")).rows[0].ready, true);
  await db.exec("reset role");
  await db.exec("set role authenticated");
  await assert.rejects(db.query("select public.pm_health()"));
  await db.exec("reset role");
  await db.exec("begin; drop policy pm_signal_read on realtime.messages; set local role service_role");
  assert.equal((await db.query<{ ready: boolean }>("select public.pm_health() as ready")).rows[0].ready, false);
  await db.exec("rollback");
  const desktop = "00000000-0000-4000-8000-000000000001";
  const phone = "00000000-0000-4000-8000-000000000002";
  const stranger = "00000000-0000-4000-8000-000000000003";
  await db.query("insert into auth.users values ($1),($2),($3)", [desktop, phone, stranger]);
  type Snapshot = { id: string; state: string; topic?: string; generation: number };
  const session = async (actor: string, action: string, id: string | null = null, hash: string | null = null, manual: string | null = null,
    seconds = 300, generation: number | null = null) =>
    (await db.query<{ session: Snapshot | null }>("select public.pm_session($1,$2,$3,$4,$5,'device',$6,100,false,$7) as session",
      [action, actor, id, hash, manual, seconds, generation])).rows[0].session;

  const waiting = await session(desktop, "create", null, "token", "manual");
  assert.equal(waiting?.state, "waiting");
  assert.equal(await session(desktop, "redeem", null, "token"), null);
  assert.equal(await session(stranger, "redeem", null, "invalid"), null);
  assert.equal((await session(phone, "redeem", null, "token"))?.state, "pending");
  assert.equal(await session(stranger, "redeem", null, null, "manual"), null);
  assert.equal(await session(phone, "approve", waiting!.id), null);
  assert.equal(await session(stranger, "heartbeat", waiting!.id), null);
  const approved = await session(desktop, "approve", waiting!.id);
  assert.ok(approved?.topic);

  const identity = async (user: string, topic: string) => {
    await db.query("select set_config('request.jwt.claim.sub',$1,false), set_config('realtime.topic',$2,false)", [user, topic]);
  };
  const allowed = async () => (await db.query<{ allowed: boolean }>("select public.pm_can_signal(realtime.topic()) as allowed")).rows[0].allowed;

  await db.exec("set role authenticated");
  await identity(stranger, approved.topic);
  assert.equal(await allowed(), false);
  await assert.rejects(db.query("insert into realtime.messages values ('broadcast','{}')"));
  await identity(phone, approved.topic);
  assert.equal(await allowed(), true);
  await db.query("insert into realtime.messages values ('broadcast','{}')");
  assert.equal((await db.query("select payload from realtime.messages")).rows.length, 1);
  await assert.rejects(db.query("insert into realtime.messages values ('presence','{}')"));
  await assert.rejects(db.query("select public.pm_session('heartbeat',$1,$2)", [phone, waiting!.id]));
  await db.exec("reset role");

  const next = await session(phone, "reconnect", waiting!.id, null, null, 300, 1);
  assert.ok(next?.topic);
  assert.notEqual(next.topic, approved.topic);
  assert.equal(await session(phone, "ice", waiting!.id, null, null, 300, 1), null);
  assert.equal((await session(phone, "ice", waiting!.id, null, null, 300, 2))?.state, "approved");
  assert.equal((await session(desktop, "revoke", waiting!.id))?.state, "revoked");
  assert.equal(await session(phone, "reconnect", waiting!.id, null, null, 300, 2), null);
  await db.exec("set role authenticated");
  await identity(phone, next.topic);
  assert.equal(await allowed(), false);
  assert.equal((await db.query("select payload from realtime.messages")).rows.length, 0);
  await db.exec("reset role");
  await session(desktop, "create", null, "expired-token", "expired-code", -1);
  assert.equal(await session(phone, "redeem", null, "expired-token"), null);
  const rate = () => db.query<{ allowed: boolean }>("select public.pm_rate('test-scope',2,60) as allowed");
  assert.equal((await rate()).rows[0].allowed, true);
  assert.equal((await rate()).rows[0].allowed, true);
  assert.equal((await rate()).rows[0].allowed, false);
});
