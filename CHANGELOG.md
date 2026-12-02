# Changelog

## USB interoperability follow-up — 2 December 2026

- Validate Apple usbmux Listen/Connect results and transaction tags before reporting availability.
- Retry Apple service startup/restart, retain discovery after refused tunnels, bound tracked USB devices, and prevent refused-port probes from retaining `TIME_WAIT` sockets.
- Show specific waiting states and bilingual USB prerequisites. Document official Apple Devices setup and reviewed Phomic security limitations.
- Extend simulated USB tests to fragmented PCM, mute/unmute, refused-port recovery, reconnection, and rejected or mismatched discovery acknowledgements. Physical App Store acceptance remains pending.

## Phomic interoperability candidate — 1 December 2026

- Add offline Rust Phomic BLE v2 GATT peripheral, Wi-Fi TCP/UDP and DNS-SD, and Apple usbmux adapters.
- Route PCM and Opus through the existing playout, DSP, mute, and VB-CABLE output. Bound local receiver queues and Phomic concealment to five frames.
- Expose real transport state and errors, and disclose plaintext audio. Preserve the browser WebRTC mode.
- Include Nordohm's complete MIT notice in installer resources and alongside the EXE.
- Automated Wi-Fi and USB framing tests pass. Windows Bluetooth advertising currently aborts on the test host. Actual App Store interoperability and Phomic latency remain pending.

## Production acceptance for 0.1.0

- Configured a dedicated Supabase Free project and the existing Vercel Hobby deployment. Applied both migrations, enabled anonymous Auth and private Realtime, and verified HTTP 200 readiness.
- Fixed the optional rate-limit override schema. Regression tests cover empty and partial override maps.
- Verified 440 Hz routing into Windows Sound Recorder, OBS, and Discord’s local Mic Test. Built production-configured Windows EXE and MSI candidates. The physical smartphone established a direct WebRTC stream to Windows.
- Fixed jitter-buffer refill so an empty queue cannot advance the expected RTP sequence. The next packet can refill the buffer without being falsely reported or discarded as lost.

## Windows candidate improvements

- Add a database readiness probe and distinguish missing cloud configuration from an unavailable database.
- Restrict verified playback and recording to VB-CABLE and display a restart hint when endpoints are missing.
- Use WebView2 low-memory mode in the background and pause desktop polling while hidden.
- Add a private signaling smoke test, process-tree resource measurement and WASAPI onset probe.

## 0.1.0

- Windows desktop, browser pairing UI and Vercel API source.
- Anonymous identities, single-use QR and manual codes, explicit approval and private signaling.
- Audio-only WebRTC receiver with Opus decoding, bounded playout and local DSP.
- Windows WASAPI virtual endpoint setup and 440 Hz cable verification.
- English and Arabic layouts, system tray, startup preferences and sanitized diagnostics.

See [TASKS.md](TASKS.md) for evidence and pending release gates.
