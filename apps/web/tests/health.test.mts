import assert from "node:assert/strict";
import test from "node:test";
import { availability } from "../lib/api.ts";

test("health accepts omitted and partial rate overrides", async (t) => {
  const env: NodeJS.ProcessEnv = {
    NEXT_PUBLIC_SUPABASE_URL: "https://pocketmic.example",
    NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY: "sb_publishable_test_key_for_readiness",
    SUPABASE_SECRET_KEY: "sb_secret_test_only_for_readiness",
    PAIRING_HMAC_KEY: "test-only-hmac-key-for-checking-readiness",
    TURN_ENABLED: "false",
  };
  t.mock.property(process, "env", env);
  const readiness = t.mock.method(globalThis, "fetch", (input: RequestInfo | URL) => {
    assert.equal(String(input), "https://pocketmic.example/rest/v1/rpc/pm_health");
    return Promise.resolve(Response.json(true));
  });
  const healthy = { configured: true, turnConfigured: false, ready: true };

  assert.deepEqual(await availability(), healthy);
  env.RATE_LIMIT_CONFIGURATION = '{"redeem":[8,300]}';
  assert.deepEqual(await availability(), healthy);
  env.RATE_LIMIT_CONFIGURATION = '{"unknown":[8,300]}';
  assert.equal((await availability()).configured, false);
  assert.equal(readiness.mock.callCount(), 2);
});
