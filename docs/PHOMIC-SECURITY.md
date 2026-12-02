# Phomic source security review — 2 December 2026

Scope: the public Nordohm/Phomic source at commit `ddf71d35984ebbd52c62867006df0aecbd62ddeb`, its protocol/privacy documentation, and PocketMic's Rust compatibility receiver. This is a source review, not a malware certification, a penetration test, or verification that the App Store binary matches this commit.

## Assessment

The reviewed iOS audio path sends microphone audio directly to the selected local computer. No audio upload, recording, account, advertising, or telemetry path was identified in that source. `UpdateCheck.swift` contacts Apple's HTTPS App Store lookup endpoint. Feedback opens a GitHub issue form; submitting it makes its contents public. These findings are consistent with the [upstream privacy policy](https://github.com/Nordohm/Phomic/blob/main/PRIVACY.md).

USB is the preferred mode for this integration on a trusted computer and cable: `ios/Sources/Phomic/UsbListener.swift` binds port 50505 to the iPhone's IPv4 loopback address. Windows connects through Apple's usbmux service. No LAN listening port is needed by PocketMic in USB mode. The listener explicitly uses `NWParameters(tls: nil, tcp: tcp)`: there is no application-layer encryption or Phomic pairing code. This is a smaller network exposure than Wi-Fi; it does not establish cryptographic authentication or encryption of the Phomic protocol.

Trusting a computer on the iPhone grants Apple device-management access beyond microphone streaming. Approve the trust prompt only on a computer you control. Apple Devices is a separate Apple dependency installed from its official Microsoft Store listing; PocketMic does not install a replacement USB driver or bundle upstream's Windows application. A compromised Windows account, malicious local usbmux replacement/port forward, or compromised iPhone remains outside this transport's protection. The current receiver does not cryptographically verify the local service's identity.

Bluetooth LE v2 uses plain GATT characteristics without OS pairing or encryption. Wi-Fi TCP control and UDP audio are also plaintext. The short access code does not encrypt media and provides limited resistance to guessing. Neither mode should be described as encrypted. Use WebRTC when its authenticated encrypted transport is required. Local operation needs no Vercel, Supabase, TURN subscription, or hosted service.

## PocketMic USB hardening

- Connect only to `127.0.0.1:27015`; accept only usbmux attachments marked `ConnectionType=USB`. Network attachments are ignored. Device tracking is bounded to 32 entries.
- Bound usbmux messages to 64 KiB, require protocol version 1 / plist message type 8, and validate `Result` message type, request tag, and numeric status for both Listen and Connect. A successful TCP open alone is not a successful device connection.
- Require the documented hello format within five seconds. Bound control lines to 4 KiB, validate each 972-byte PCM frame and session ID, preserve partial TCP reads, and bound media queues.
- Mute the audio pipeline while disconnected. Report waiting for Apple service, device, or Phomic separately. Retry service startup/restart and device reconnection; isolate tunnel failures from the device-discovery connection. Stop cancels bounded reads.
- Preserve the upstream MIT notice in source, installer resources, and release artifacts.

## Dependency review and remaining acceptance

The 2 December RustSec scan reports `RUSTSEC-2026-0620` for transitive `curve25519-dalek 4.1.3`. The advisory describes the nightly AVX-512 backend for this version; release builds must use stable Rust without that backend. [RustSec explicitly lists stable compilation as a workaround for 4.0.0–4.1.3](https://rustsec.org/advisories/RUSTSEC-2026-0620.html). `.cargo/audit.toml` records a documented exception for this supported stable build. Reassess the exception if the locked version or supported toolchain changes; it is not a claim that all dalek versions/backends are unaffected. Five unmaintained dependency warnings and yanked `pin-project-lite 0.2.18` / `sha2 0.11.2` also require maintenance tracking; the latter are registry warnings, not findings of malicious code. Do not silently upgrade incompatible cryptographic dependencies across major versions.

Automated protocol tests use local simulated usbmux/phone sockets. They cannot establish compatibility with the App Store app or audio privacy of its distributed binary. Subsequently, the real iPhone client completed USB handshake and delivered frames to PocketMic. The local service's Authenticode signature validated as Apple Inc.; this is a runtime diagnostic, not a service-identity check enforced by the Rust receiver. The owner reported speech and mute/unmute actions. A connected-session resource sample is recorded in [PERFORMANCE.md](PERFORMANCE.md). Independent CABLE Output capture, mute suppression, physical unplug/replug, receiving-app compatibility, audio quality and end-to-end latency remain unverified. PocketMic remains a release candidate.

[Protocol](https://github.com/Nordohm/Phomic/blob/main/docs/protocols.md) · [Apple Devices](https://apps.microsoft.com/detail/9NP83LWLPZ9K) · [MIT license](../third_party/phomic/LICENSE)
