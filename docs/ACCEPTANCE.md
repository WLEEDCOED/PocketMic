# Acceptance tests

## Automated

Run on Windows x64 using Node.js 24 and Rust stable.

```powershell
pnpm install --frozen-lockfile
pnpm check
pnpm test
pnpm build:web
$env:CMAKE_POLICY_VERSION_MINIMUM='3.5'
cargo test --locked --workspace
cargo build --locked -p pocketmic-transport --example browser_probe
$env:POCKETMIC_BROWSER_PROBE = Join-Path $PWD 'target\debug\examples\browser_probe.exe'
pnpm --filter @pocketmic/web exec playwright install chromium
pnpm --filter @pocketmic/web test:e2e
```

The embedded PostgreSQL tests run the migration against PostgreSQL compiled to WebAssembly and provide minimal Auth and Realtime schema fixtures. The Playwright consent test supplies successful pairing responses and a deliberately denied microphone permission. The Chromium audio test uses a genuine WebRTC connection with a synthetic 440 Hz source and verifies the decoded samples in the production Rust receive path. Its SDP exchange uses the test process’s standard input and output.

For the real local Supabase services, start a Docker engine and run `supabase start`, `supabase db lint --level error` and `supabase test db`. Use a dedicated staging project for production-like Auth and Realtime checks.

## Windows and phone hardware

1. On a clean Windows 10 x64 and Windows 11 x64 machine, verify WebView2, install the appropriate PocketMic installer, and check the shortcut and tray icon. Remove it from Windows Apps after the test.
2. Install official VB-CABLE under the owner’s authority and restart if prompted. In PocketMic, select the playback and recording endpoints of the same cable. Run the 440 Hz test and save the result. Run it again with a deliberately mismatched endpoint and confirm it fails.
3. With staged cloud configuration, create a QR session. Scan it in iPhone Safari. Decline approval once and confirm the phone cannot start. Generate a fresh code and approve on the PC.
4. Tap **Start microphone** and deny browser permission. Confirm the phone shows a recovery message. Permit access and repeat. Speak into the phone while recording a short sample from the cable’s recording endpoint in Windows Sound Recorder.
5. Repeat with Android Chrome and a manual code. Confirm the verified endpoint appears in Discord, OBS, Zoom, Teams and Windows. Mute, unmute, disconnect and use Emergency Stop while watching the receiving level. Confirm the phone releases its active track.
6. Start with both devices on the same LAN. Record the selected ICE route and RTT. Try separate Wi-Fi networks and mobile data where direct ICE works. The direct-only release should report relay-only mode as unavailable.
7. Interrupt the network, unplug or disable the selected endpoint, switch browser apps, lock the phone, and suspend Windows. Check that audio stays on the verified endpoint or stops. Reconnect with the desktop ready and confirm consent is required when capture ended.
8. While streaming, quit from the tray. Check that media stops and the phone cannot reuse the session. Repeat with revoked sessions and expired leases. Test single-instance activation and Windows startup defaults.

## Live Auth and Realtime

Use two independent anonymous browser identities plus an unrelated third identity in the dedicated staging project. Confirm a pending phone cannot join the private signaling topic. Confirm only the desktop can approve. Try concurrent redemption with the QR and the manual code and verify exactly one phone receives the pending session. Confirm the third identity cannot read, join, publish, approve, or mint TURN credentials. Ensure Supabase rejects public channels. Rotate the connection generation, and verify a prior subscription cannot affect the new peer. Revoke an active session and check that both peers close. Refresh their Auth tokens while connected and verify legitimate subscriptions continue.

The direct-only smoke script creates three disposable anonymous identities and uses normal Auth, pairing and Realtime requests. It requires the app URL, Supabase URL and publishable key in the process environment. It never needs the database password or service key.

```powershell
node ./apps/web/scripts/smoke-pairing.mjs
```

## Discord

In Discord on Windows, open **User Settings → Voice & Video** and choose **CABLE Output (VB-Audio Virtual Cable)** as the input. Select your physical headphones or speakers for output. If Discord shows VB-CABLE as the Windows default speaker, choose your physical device explicitly before running Mic Test. With the phone streaming, start **Mic Test** and speak into the phone. Verify the playback stops on PocketMic mute, returns when unmuted, and stops on disconnect. Start a fresh pairing to verify recovery. Run the test outside a call. [Discord Mic Testing](https://support.discord.com/hc/en-us/articles/360020641332-Mic-Testing)

## Local Windows routing results

On 29 November 2026, the Windows 11 candidate passed the 440 Hz cable test at −16.5 dBFS using **CABLE Input** for playback and **CABLE Output** for capture. The Windows Sound Recorder waveform showed the two-second tone surrounded by silence. OBS Studio 31.0.0 showed the tone and returned to idle. Discord’s local Mic Test detected the tone in Studio input mode with playback sent to physical speakers. The temporary OBS and Discord settings were restored. These tests exercised the real Windows cable path with a reference tone. Phone speech and live control checks are pending.

An iPhone paired with the Windows release build and established direct WebRTC. The Windows app showed live audio and 48 kHz WASAPI output. The revised build containing the jitter-buffer correction established another direct iPhone stream. The first desktop mute test dropped the post-DSP meter to −100 dBFS. The session was revoked before an unmute recovery measurement could be confirmed.

## Performance

Record Windows build, CPU, audio endpoint formats, WebView2 version, network topology and profile. Measure the app plus its owned WebView2 descendants at idle and during a sustained call. Measure analog-to-recorded latency with an external timing reference or synchronized two-channel capture. Log network RTT, jitter budget, decode cost, DSP cost and output buffering independently. Count underruns and RAM growth over multiple hours.

See [TASKS.md](../TASKS.md) for executed checks and outstanding hardware work.

With a real phone stream and the virtual recording endpoint available, list the Windows inputs and run the latency probe with the exact two recording names.

```powershell
cargo run --locked --release -p pocketmic-audio --example latency_probe -- --list
cargo run --locked --release -p pocketmic-audio --example latency_probe -- "REFERENCE MIC NAME" "CABLE Output" 45
./scripts/measure-idle.ps1 -ProcessId (Get-Process -Name PocketMic).Id -Seconds 30
```

Use the recording names exactly as printed by `--list`. The optional final number sets the sampling window in seconds. Place the phone next to the reference microphone. Wait for the ready message, then clap near both inputs at least three times, two seconds apart. The probe compares WASAPI capture timestamps on the reference mic and the PocketMic cable. It keeps onset timestamps in memory and discards the samples. Record the median and range with the network, phone, and audio profile. Reference-device processing and acoustic placement contribute to the estimate.
