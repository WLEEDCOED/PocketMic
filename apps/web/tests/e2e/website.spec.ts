import { expect, test } from "@playwright/test";
import { mkdir } from "node:fs/promises";

test("landing pages and responsive Arabic connection UI", async ({ page, request }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toContainText("Your microphone.");
  if (process.env.POCKETMIC_TEST_SCREENSHOTS) {
    await mkdir("../../docs/screenshots", { recursive: true });
    await page.screenshot({ path: "../../docs/screenshots/website.png", fullPage: true, caret: "initial" });
  }
  await page.getByRole("link", { name: "Download for Windows" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Download PocketMic");
  for (const path of ["guide", "troubleshooting", "privacy", "security", "releases"]) {
    expect((await request.get("/" + path)).ok()).toBeTruthy();
  }
  const response = await request.get("/connect");
  expect(response.headers()["permissions-policy"]).toContain("microphone=(self)");
  expect(response.headers()["content-security-policy"]).toContain("frame-ancestors 'none'");
  expect(response.headers()["cache-control"]).toContain("no-store");
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/connect");
  await expect(page.getByRole("button", { name: "Send pairing request" })).toBeDisabled();
  if (process.env.POCKETMIC_TEST_SCREENSHOTS) await page.screenshot({ path: "../../docs/screenshots/phone.png", fullPage: true, caret: "initial" });
  await page.getByRole("button", { name: "العربية" }).click();
  await expect(page.locator("html")).toHaveAttribute("dir", "rtl");
  await expect(page.getByText("رمز الاقتران", { exact: true })).toBeVisible();
  await page.getByLabel("رمز الاقتران").fill("ABCD289J");
  await expect(page.getByRole("button", { name: "إرسال طلب الاقتران" })).toBeEnabled();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});

test("phone awaits desktop approval and asks microphone only after a tap", async ({ page }) => {
  const user = { id: "00000000-0000-4000-8000-000000000002", aud: "authenticated", role: "authenticated", is_anonymous: true };
  const token = "eyJhbGciOiJIUzI1NiJ9." + Buffer.from(JSON.stringify({ sub: user.id, exp: Math.floor(Date.now() / 1000) + 3600 })).toString("base64url") + ".test";
  await page.route("https://pocketmic-test.supabase.co/auth/v1/signup", async (route) =>
    route.fulfill({ json: { access_token: token, token_type: "bearer", expires_in: 3600, refresh_token: "example", user } }));
  const s = { id: "00000000-0000-4000-8000-000000000001", generation: 1, desktopName: "Test Windows PC", relayOnly: false,
    expiresAt: new Date(Date.now() + 60_000).toISOString() };
  let approved = false;
  await page.route("**/api/pairing/redeem", (route) => route.fulfill({ json: { session: { ...s, state: "pending" } } }));
  await page.route("**/api/session/heartbeat", (route) => route.fulfill({ json: { session: { ...s, state: approved ? "approved" : "pending" } } }));
  await page.addInitScript(() => {
    Object.defineProperty(navigator.mediaDevices, "getUserMedia", { value: async () => {
      document.documentElement.dataset.microphoneAsked = "true";
      throw new DOMException("test", "NotAllowedError");
    } });
  });
  await page.goto("/connect#qr=" + "x".repeat(43));
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Waiting for approval");
  await expect(page).toHaveURL(/\/connect$/);
  await expect(page.locator("html")).not.toHaveAttribute("data-microphone-asked");
  approved = true;
  await expect(page.getByRole("button", { name: "Start microphone" })).toBeVisible();
  await expect(page.locator("html")).not.toHaveAttribute("data-microphone-asked");
  await page.getByRole("button", { name: "Start microphone" }).click();
  await expect(page.getByRole("main").getByRole("alert")).toContainText("Microphone access was denied");
});
