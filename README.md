<div align="center">

![PocketMic — Your phone. Your microphone.](assets/branding/github-cover.png)

**Turn your phone into a Windows microphone.**

Rust audio processing · iPhone USB through Phomic · browser WebRTC · English and العربية

[![Windows x64](https://img.shields.io/badge/Windows-x64-1877C9?style=flat-square)](#download)
[![Release candidate](https://img.shields.io/badge/release-0.1.0--rc.1-D7AC58?style=flat-square)](https://github.com/WLEEDCOED/PocketMic/releases/tag/v0.1.0-rc.1)
[![MIT](https://img.shields.io/badge/license-MIT-63E5AC?style=flat-square)](LICENSE)

[**Download for Windows**](#download) · [**العربية**](docs/README.ar.md) · [USB guide](docs/PHOMIC.md) · [Security](SECURITY.md) · [Website](https://pocketmic-alpha.vercel.app)

</div>

PocketMic receives your phone's microphone audio, processes it locally in Rust, and feeds a Windows virtual microphone through VB-CABLE. Select **CABLE Output** in your recording, voice-chat, or streaming application. Keep your headphones or speakers selected for playback.

**Current status:** release candidate. USB streaming was established with the real Phomic iPhone app, and the owner confirmed speech and mute/unmute. Browser WebRTC streaming and the 440 Hz cable loopback were also exercised. Independent USB output capture, unplug/replug acceptance, audio quality, and end-to-end latency measurements remain open. [Detailed evidence and limits](TASKS.md)

## Download

| Windows x64 package | Link |
| --- | --- |
| Setup installer, recommended | [PocketMic_0.1.0_x64-setup.exe](https://github.com/WLEEDCOED/PocketMic/releases/download/v0.1.0-rc.1/PocketMic_0.1.0_x64-setup.exe) |
| MSI installer | [PocketMic_0.1.0_x64_en-US.msi](https://github.com/WLEEDCOED/PocketMic/releases/download/v0.1.0-rc.1/PocketMic_0.1.0_x64_en-US.msi) |
| Standalone executable | [PocketMic.exe](https://github.com/WLEEDCOED/PocketMic/releases/download/v0.1.0-rc.1/PocketMic.exe) |
| SHA-256 checksums | [SHA256SUMS.txt](https://github.com/WLEEDCOED/PocketMic/releases/download/v0.1.0-rc.1/SHA256SUMS.txt) |

These builds are **unsigned release candidates**. Windows may show an unfamiliar-app warning. VB-CABLE, Apple Devices, and Phomic are obtained separately from their official publishers; their installers are not bundled. The standalone release includes a separate [Phomic MIT notice](https://github.com/WLEEDCOED/PocketMic/releases/download/v0.1.0-rc.1/PHOMIC-LICENSE.txt).

## What you can do

- **Use an iPhone over USB.** Receive the existing Phomic App Store app through Apple's local usbmux service. No PocketMic cloud account, Wi-Fi connection, or hosted service is needed in this mode.
- **Connect a phone browser.** Pair an iPhone or Android browser using a QR or manual code, approve it on Windows, and stream through encrypted WebRTC.
- **Shape the signal locally.** Use RNNoise, a noise gate, gain, compression, limiting, a high-pass filter, and a three-band equalizer with presets and buffering profiles.
- **See the real state.** View audio meters, transport state, errors, and diagnostics. Stop audio from the app, system tray, or configured shortcut.
- **Use English or Arabic.** The desktop and browser interfaces support both languages, including right-to-left layout.

### Connection status

| Mode | What is verified | Transport security |
| --- | --- | --- |
| **Phomic USB** | Real iPhone handshake and audio-frame reception; owner reports working speech and mute/unmute. Further output and reconnect acceptance pending. | Physical USB via Apple's local service. No Phomic application-layer encryption. |
| **Browser WebRTC** | Real smartphone pairing and direct streaming; browser protocol and isolation tests. | DTLS-SRTP media encryption and private signaling. |
| **Phomic Wi-Fi** | Implemented in Rust; local TCP/UDP protocol tests pass. Real iPhone acceptance pending. | Plaintext LAN control and audio. |
| **Phomic Bluetooth LE v2** | Implemented with Rust/Windows WinRT. Advertising aborts on the current test adapter; real streaming remains unverified. | Plain GATT; no OS pairing or encryption. |

Wi-Fi and Bluetooth remain experimental. Their controls report actual runtime state; the project does not claim successful hardware support where it has not been observed.

## Start with iPhone USB

![USB audio routing illustration](docs/images/usb-routing.svg)

1. Install PocketMic and [Microsoft WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) if needed.
2. Install [VB-Audio VB-CABLE](https://vb-audio.com/Cable/) from the publisher's website. Follow its administrator/reboot instructions.
3. In **Virtual microphone setup**, choose **CABLE Input** for playback and **CABLE Output** for recording. Run the **440 Hz cable test** to verify the pair.
4. Install and open Apple's free [Apple Devices](https://apps.microsoft.com/detail/9NP83LWLPZ9K) app on Windows. Connect an unlocked iPhone using a data-capable cable. Approve the iPhone's trust prompt only for your own trusted PC.
5. Open [Phomic on the iPhone](https://apps.apple.com/sa/app/phomic/id6835323092), select its **USB** tab, then select **Phomic USB** in PocketMic's **Connect device** screen.
6. Wait for **connected** and an increasing received-frame count. Speak and verify the level in your receiving app with **CABLE Output** selected.

PocketMic retries when the Apple service starts or the device becomes available. `waiting_for_apple`, `waiting_for_device`, and `waiting_for_phomic` identify the stage. [USB troubleshooting](docs/PHOMIC.md#usb-troubleshooting)

## Screenshots

Actual PocketMic desktop captures. The audio studio and USB controls below were captured while the phone listener was idle; these images are UI documentation, not fabricated live-audio evidence.

| Audio Studio | Virtual microphone setup |
| --- | --- |
| ![Audio Studio with local DSP controls](docs/screenshots/audio-studio.jpg) | ![Verified VB-CABLE endpoints in PocketMic](docs/screenshots/cable-setup.jpg) |

<details>
<summary>USB controls and browser pairing</summary>

![USB controls showing an actual waiting state](docs/screenshots/usb-controls.jpg)

<img src="docs/screenshots/phone.png" alt="Phone browser pairing form with an example placeholder" width="320" />

</details>

## Use your microphone in Windows apps

| Application | Input selection |
| --- | --- |
| Discord | **User Settings → Voice & Video → Input Device → CABLE Output** |
| OBS Studio | Add **Audio Input Capture**, then select **CABLE Output** |
| Windows Sound Recorder | Select **CABLE Output** as the recording input |
| Other voice/recording apps | Select **CABLE Output** in their microphone settings |

The reference tone was detected in Discord's local Mic Test, OBS, and Windows Sound Recorder. That verifies the virtual cable integration; USB-specific speech acceptance in each application remains separate. Avoid selecting the cable as your speaker output unless you intentionally want to route application playback into the microphone.

## Browser connection

Open **Connect device** after stopping the Phomic receiver. Use the QR or manual code on the [phone connection page](https://pocketmic-alpha.vercel.app/connect), approve the request in PocketMic, and start the phone microphone. Keep the phone page visible.

The current hosted configuration uses Vercel Hobby and Supabase Free. **TURN is disabled**: start with both devices on the same Wi-Fi network. Some network combinations will not establish a direct connection. The local Phomic modes do not depend on these services.

## Security and privacy

PocketMic processes audio locally. Browser WebRTC media is encrypted. **Phomic protocols do not add application-layer encryption**, including USB; Bluetooth and Wi-Fi are explicitly plaintext. The four-digit Phomic access code does not encrypt media. USB also relies on the permissions granted when trusting the PC in iOS.

The public Phomic source was reviewed, but its equivalence to the distributed App Store binary was not established. Read the [Phomic source security review](docs/PHOMIC-SECURITY.md), [security model](SECURITY.md), and [third-party notices](docs/THIRD_PARTY.md).

## Performance, measured rather than promised

A 25.46-second connected USB sample on the test PC, including six owned WebView2 processes, measured **0.246% total host CPU**, **173.5 MiB summed working set**, and **198.8 MiB private committed memory**. The sample overlapped the owner's speech/mute test. Working sets can count shared pages more than once; results vary by machine and settings.

**No measured Phomic end-to-end latency result is available yet.** Codec frame size and buffering settings are not an end-to-end latency measurement. [Methods and results](docs/PERFORMANCE.md)

## Build from source

Use Windows x64, Rust **stable**, Node.js 24, pnpm 10, Visual Studio Build Tools with Desktop development with C++, the Windows SDK, WebView2, and CMake 3.16 or newer.

```powershell
pnpm install --frozen-lockfile
pnpm check
pnpm test
$env:CMAKE_POLICY_VERSION_MINIMUM='3.5'
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
pnpm build:desktop --ci
./scripts/package.ps1
```

Offline Phomic modes work without cloud build variables. Browser mode needs the three **public** `POCKETMIC_*` build variables documented in [.env.example](.env.example). Server secrets belong in the hosted environment and must never be embedded in a desktop build. [Deployment guide](docs/DEPLOY.md)

## Project map

| Component | Location |
| --- | --- |
| Tauri desktop and React interface | [apps/desktop](apps/desktop) |
| Rust audio, WASAPI, DSP, Opus and playout | [crates/audio-engine](crates/audio-engine) |
| WebRTC and Phomic transport adapters | [crates/transport](crates/transport) |
| Next.js phone interface and pairing API | [apps/web](apps/web) |
| Shared protocol types | [packages/shared-types](packages/shared-types) |
| SQL migrations and RLS tests | [supabase](supabase) |

[Architecture](docs/ARCHITECTURE.md) · [Acceptance tests](docs/ACCEPTANCE.md) · [Release status](TASKS.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md)

## License and acknowledgements

PocketMic is released under the [MIT license](LICENSE) and maintained at [WLEEDCOED/PocketMic](https://github.com/WLEEDCOED/PocketMic). Phomic interoperability follows [Nordohm/Phomic](https://github.com/Nordohm/Phomic), copyright 2026 Nordohm, with its [full MIT notice preserved](third_party/phomic/LICENSE). Apple Devices and VB-CABLE remain separately licensed dependencies. PocketMic is an independent project and is not affiliated with Apple, VB-Audio, Discord, OBS, or Phomic's author.
