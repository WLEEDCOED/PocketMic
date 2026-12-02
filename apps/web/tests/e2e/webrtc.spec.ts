import { expect, test } from "@playwright/test";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";

test("Chromium sends a 440 Hz Opus tone to the production Rust RTP receiver", async ({ page }) => {
  const probe = process.env.POCKETMIC_BROWSER_PROBE;
  test.skip(!probe, "Build the Rust browser_probe example and set POCKETMIC_BROWSER_PROBE.");
  const child = spawn(probe!, { stdio: ["pipe", "pipe", "inherit"], windowsHide: true });
  const lines = createInterface({ input: child.stdout });
  const next = lines[Symbol.asyncIterator]();
  try {
    await page.goto("/");
    const offer = await page.evaluate(async () => {
      const pc = new RTCPeerConnection();
      const context = new AudioContext();
      const destination = context.createMediaStreamDestination();
      const oscillator = context.createOscillator();
      const gain = context.createGain();
      oscillator.frequency.value = 440;
      gain.gain.value = 0.25;
      oscillator.connect(gain).connect(destination);
      oscillator.start();
      await context.resume();
      const track = destination.stream.getAudioTracks()[0];
      pc.addTransceiver(track, { direction: "sendonly", streams: [destination.stream] });
      await pc.setLocalDescription(await pc.createOffer());
      if (pc.iceGatheringState !== "complete") await new Promise<void>((resolve, reject) => {
        const timer = setTimeout(() => reject(new Error("Browser ICE timed out")), 7000);
        pc.addEventListener("icegatheringstatechange", () => {
          if (pc.iceGatheringState === "complete") { clearTimeout(timer); resolve(); }
        });
      });
      Object.assign(window, { testPeer: pc, testContext: context });
      return pc.localDescription!.sdp;
    });
    child.stdin.end(JSON.stringify(offer) + "\n");
    const answer = await next.next();
    if (answer.done || !answer.value) throw new Error("Rust receiver did not return an answer");
    await page.evaluate(async (sdp) => {
      const { testPeer } = window as unknown as { testPeer: RTCPeerConnection };
      await testPeer.setRemoteDescription({ type: "answer", sdp });
    }, JSON.parse(answer.value));
    const report = await next.next();
    if (report.done || !report.value) throw new Error("Rust receiver did not return measurements");
    const data = JSON.parse(report.value);
    expect(data.packets).toBeGreaterThan(10);
    expect(data.samples).toBe(24_000);
    expect(data.frequencyShare).toBeGreaterThan(0.65);
  } finally {
    lines.close();
    child.kill();
  }
});
