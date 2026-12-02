# Contributing to PocketMic

PocketMic keeps its audio and transport core in Rust. The Tauri desktop and phone browser interface are clients of that core and the documented pairing service. Extend the existing architecture rather than creating a second audio pipeline.

## Start a change

1. Open an issue describing the concrete behavior and affected transport.
2. Branch from `main`, make a focused change, and preserve third-party license notices.
3. Run the checks listed in [README.md](README.md#build-from-source). Protocol and audio changes need meaningful regression coverage.
4. Submit a pull request describing what changed, why, and how it was verified. Distinguish simulated protocol tests from physical-device tests.

## Physical testing

For transport changes, record the phone/app version, Windows version, connection mode, buffering profile, and observed result. Follow [ACCEPTANCE.md](docs/ACCEPTANCE.md). Never report an unperformed test as passed or infer physical end-to-end latency from a configured buffer size. Bluetooth and Wi-Fi still need hardware acceptance; USB's remaining gates are in [TASKS.md](TASKS.md).

Do not add paid infrastructure or enable paid TURN services in the default configuration. Offline modes must continue to work without Vercel or Supabase. Public release candidates must disclose unsigned packages and the plaintext Phomic protocols.

## Protect private data

Never commit credentials, `.env` files, pairing tokens, SDP, private keys, recordings, or device serial numbers. Keep test credentials visibly synthetic. Report security issues privately according to [SECURITY.md](SECURITY.md), rather than opening a public issue with sensitive details.
