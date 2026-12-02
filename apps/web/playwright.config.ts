import { defineConfig, devices } from "@playwright/test";
const executablePath = process.env.POCKETMIC_TEST_CHROMIUM;
export default defineConfig({
  testDir: "./tests/e2e",
  reporter: "list",
  workers: 1,
  use: {
    ...devices["Desktop Chrome"],
    launchOptions: { executablePath, args: ["--autoplay-policy=no-user-gesture-required", "--disable-features=WebRtcHideLocalIpsWithMdns"] },
    baseURL: "http://127.0.0.1:3027",
  },
  webServer: {
    command: "pnpm exec next dev --hostname 127.0.0.1 --port 3027",
    url: "http://127.0.0.1:3027",
    timeout: 90_000,
    env: {
      NEXT_PUBLIC_SUPABASE_URL: "https://pocketmic-test.supabase.co",
      NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY: "sb_publishable_pocketmic-local-e2e",
    },
  },
});
