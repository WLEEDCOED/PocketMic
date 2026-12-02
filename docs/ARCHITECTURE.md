# PocketMic architecture

```mermaid
flowchart LR
    Phone["Safari or Chrome"] -->|"HTTPS pairing and leases"| API["Next.js on Vercel"]
    Desktop["Tauri and Rust"] -->|"HTTPS pairing and approval"| API
    API -->|"Auth and atomic RPCs"| DB["Supabase"]
    Phone <-->|"Private Broadcast"| Signal["Supabase Realtime"]
    Desktop <-->|"Private Broadcast"| Signal
    Phone -->|"DTLS-SRTP with Opus"| RTP["Rust WebRTC RTP receiver"]
    RTP --> Jitter["Bounded RTP queue and jitter buffer"]
    Phomic["Existing Phomic iPhone app"] -->|"USB PCM through Apple usbmux"| Local["Rust Phomic receiver"]
    Phomic -->|"LAN PCM or BLE Opus / ADPCM"| Local
    Local -->|"Bounded channel, no hosted signaling"| Jitter
    Jitter --> DSP["Opus decode and local DSP"]
    DSP --> WASAPI["WASAPI playback endpoint"]
    WASAPI --> Cable["Virtual cable recording endpoint"]
    Cable --> Apps["Windows recording applications"]
```

## Media and signaling

The Phomic adapters run locally and independently of cloud pairing. USB connects only to Apple's loopback usbmux service, validates device-discovery and tunnel replies, and accepts physical USB attachments. Wi-Fi uses DNS-SD plus TCP control and UDP PCM. BLE uses the Windows WinRT GATT peripheral role. PCM enters the existing playout and DSP path directly; BLE Opus reuses the existing decoder. Each mode reports actual state and errors, and none adds application-layer encryption. [Protocol, trust boundaries and hardware status](PHOMIC.md)

The phone is the sole offerer. Both ends exchange generation-scoped SDP and trickle ICE messages over a private Realtime Broadcast topic. The phone retries its initial offer, each peer buffers remote candidates received before SDP, and both reject stale generations. Reconnect generates a new topic and peer instead of renegotiating the old peer. The browser uses media permission only after a tap. Stops release the audio track and peer resources.

WebRTC sends encrypted media directly when possible. Cloudflare STUN assists NAT traversal. Optional TURN credentials allow the peers to select a relay. Vercel handles the Auth-backed session API. Supabase handles signaling and session metadata. PCM remains in the native audio pipeline. Tauri IPC carries preferences, status, bounded waveform summaries, and metrics.

## Windows audio

WebRTC uses negotiated Opus at a 48 kHz RTP clock. The native receiver passes owned packets through a bounded channel. The playout stage reorders RTP sequence numbers across wraparound, budgets jitter from arrival times and RTP timestamps, and asks Opus for packet-loss concealment. The audio worker transforms mono Float32 blocks of 480 samples. RNNoise is optional. The Windows callback resamples for the endpoint’s sample clock and uses queue occupancy to compensate for drift.

The WASAPI callback does bounded work and returns silence after stop. VB-CABLE links **CABLE Input** playback to **CABLE Output** recording. The driver owns the Windows input device. Reopening a missing playback endpoint always uses the previously verified device ID.

The four profiles change jitter-buffer policy. The High Quality profile increases the playout budget. It currently uses the browser’s negotiated Opus settings. Linear output resampling and time-domain DSP need independent audio-quality benchmarks.

Windows routing verifies VB-Audio driver identification when it is available. The WebView2 window requests the low-memory target on focus loss and tray hide. While hidden, React pauses periodic IPC snapshots. WebRTC, the device output, leases and the tray remain native.

## Roadmap

Complete USB output, physical reconnection, audio-quality and end-to-end latency acceptance first. Phomic Wi-Fi and BLE need real iPhone acceptance; BLE advertising currently aborts on the test adapter. Future work may include signed installers, a custom virtual microphone, other operating systems, and push-to-talk. The existing Phomic App Store application is the native iPhone client; no separate iOS application is required. Keep the existing browser WebRTC mode and the zero-cost, TURN-disabled default.
