# Phomic interoperability

PocketMic implements the documented Phomic Wi-Fi v1, USB, and Bluetooth LE v2 wire formats in Rust. Use the existing Phomic iPhone application from the App Store. These modes require no account, Supabase, Vercel, TURN service, or hosted infrastructure. They are under interoperability testing.

The source reference is upstream commit `ddf71d35984ebbd52c62867006df0aecbd62ddeb`. The compatibility adapter is implemented inside PocketMic, with no changes to the iOS application.

## Connect

1. Verify the VB-CABLE playback and recording endpoints with PocketMic's 440 Hz test.
2. Open **Connect device** and select a Phomic transport. The state and any Windows errors appear below the controls.
3. For Bluetooth, open Phomic's Bluetooth tab and select this PC. Enter PocketMic's four-digit code when prompted. The adapter must support the Windows GATT peripheral role. Wait for actual advertising status before scanning.
4. For Wi-Fi, use the same private IPv4 LAN, open Phomic's Wi-Fi tab, select this PC, and enter the displayed code. DNS-SD advertises `_phomic._tcp.local.`. Windows Firewall must permit the app on the intended private LAN. TCP and UDP use port 50505.
5. For USB, install Apple's official Apple Devices software, attach and trust the iPhone, and choose USB in Phomic. PocketMic connects through Apple's existing loopback usbmux service on port 27015. USB has no Phomic pairing code.
6. Choose **CABLE Output** as the recording device in your receiving app. Keep physical headphones or speakers selected for playback.
7. **Stop Phomic**, desktop mute, and Emergency Stop control the existing audio pipeline. Starting another connection replaces the local receiver. WebRTC pairing remains available after stopping Phomic.

### USB troubleshooting

Install the free [Apple Devices app from Apple](https://apps.microsoft.com/detail/9NP83LWLPZ9K), open it once, and complete its initial setup yourself. Use a cable that carries data. Unlock the iPhone, approve its trust prompt only for your own trusted computer, and keep Phomic's USB tab open. No separate Phomic Windows receiver is required.

- `waiting_for_apple`: PocketMic cannot complete discovery through `127.0.0.1:27015`. Check that Apple Devices has been opened and its mobile-device component is running. An iPhone appearing in Device Manager alone does not establish that usbmux is running.
- `waiting_for_device`: Apple discovery has acknowledged the request, but no physical USB attachment has been reported. Check the cable, unlock, trust, and device visibility in Apple Devices.
- `waiting_for_phomic`: a USB device was reported but its Phomic listener has not accepted the connection. Open USB in Phomic; usbmux result 3 normally means no listener on port 50505.
- `connected`: the iPhone has sent a valid protocol hello and received a USB welcome. Confirm the received-frame counter increases and verify audio at **CABLE Output**. This state alone does not prove audible output.

PocketMic retries without restarting the mode when the Apple service starts/restarts or a device is reattached. Cancel with **Stop Phomic**. USB probes to a refused port close without `TIME_WAIT` to avoid retaining an ephemeral port for every retry.

## Audio and buffering

Bluetooth receives 48 kHz mono Opus in 10 ms writes. The existing PocketMic decoder and jitter buffer handle Opus. Legacy 16/24 kHz IMA-ADPCM frames are bounded and interpolated to 48 kHz. Wi-Fi and USB carry 480-sample signed PCM frames, which enter the existing playout and DSP path without a lossy re-encode. USB reads preserve partial TCP frames with bounded deadlines. Receiver queues are bounded to 12 frames and GATT callbacks to 64 events.

Use the existing connection profiles to tune buffering. Start with Balanced and measure the actual phone-to-cable onset delay before lowering buffering. The existing WASAPI output stage also primes its sample queue. Configured buffer sizes and the protocol's stated codec delay do not establish end-to-end latency.

The `latency_probe` example compares a physical reference microphone and **CABLE Output** using WASAPI timestamps. Place the iPhone and reference microphone together and produce at least three distinct claps. Record the actual median and range along with adapter, phone, profile, and dropout counts. A failed onset test produces no latency result.

## Security

Bluetooth LE v2 explicitly uses plain GATT access without OS pairing or encryption. Wi-Fi control and audio are also plaintext. The four-digit code checks initial access and offers limited guessing resistance. It does not authenticate or encrypt media. A nearby attacker or hostile LAN participant can observe or interfere with traffic. USB relies on Apple's local service and the trusted physical device connection. PocketMic adds no encryption to the Phomic protocol.

Each receiver is enabled explicitly. Wi-Fi accepts private, link-local, or loopback IPv4 peers, restricts UDP to the controlling peer IP and session ID, and caps JSON lines at 4 KiB. USB accepts physical USB attachments and bounds plist messages at 64 KiB. BLE gates audio on an accepted subscribed client, handles ownership changes, and bounds callback queues and codec frames. Remote mute silences the local DSP output while the sender stops sending audio. Use these modes only in an environment where their plaintext transport is acceptable.

See the [source security review](PHOMIC-SECURITY.md) for review scope, Apple trust implications, dependency findings, and the distinction between public source and the App Store binary.

## Verification status

Compilation and automated protocol tests are recorded in [TASKS.md](../TASKS.md). On 2 December 2026, the real Phomic iPhone client completed USB handshake and PocketMic displayed connected with 761 received frames. Apple usbmux was running with a valid Apple Inc. signature. The owner confirmed speech, mute and unmute actions; CABLE Output capture and mute behavior have not yet been independently measured. Physical unplug/replug, receiving-app acceptance, audio quality and end-to-end latency remain pending. The installed iOS app version has not been recorded; the App Store listing identified version 1.3.0 during source review on 1 December 2026. Wi-Fi and Bluetooth still need separate on-device acceptance.

On the current Windows host, peripheral support is reported but advertising aborts with Windows Bluetooth error 0. This was reproduced in the native probe and desktop UI. The receiver reports stopped with zero frames. Restarting the Bluetooth radio and retrying physical acceptance is pending. The new modes have no measured end-to-end latency yet.

## Upstream notices

The protocol is derived from Nordohm/Phomic under MIT, copyright 2026 Nordohm. The full notice is in [third_party/phomic/LICENSE](../third_party/phomic/LICENSE) and is bundled with the Windows installers. Apple usbmux and VB-CABLE remain separately installed components.

[Upstream source](https://github.com/Nordohm/Phomic) · [Protocol documentation](https://github.com/Nordohm/Phomic/blob/main/docs/protocols.md) · [Existing iPhone app](https://apps.apple.com/sa/app/phomic/id6835323092)
