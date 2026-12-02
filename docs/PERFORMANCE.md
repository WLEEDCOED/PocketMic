# Performance measurements

## Connected Phomic USB candidate — 2 December 2026

The updated `artifacts/windows-phomic-usb/PocketMic.exe` completed a USB handshake with the real iPhone Phomic client and received PCM frames. A 25.46-second process-tree sample, including six owned WebView2 processes on the 16-logical-CPU host, measured **0.246% host CPU**, **173.5 MiB summed working set**, and **198.8 MiB private committed memory**. The interval overlapped the owner's speech/mute/unmute test. These are desktop-session resource measurements; they do not verify CABLE Output audio, mute suppression, quality or latency. Working sets can double-count shared pages, and private committed memory remains above the original 150 MB target. No Phomic end-to-end latency result exists yet.

```powershell
./scripts/measure-idle.ps1 -ProcessId <PocketMic-process-id> -Seconds 25 -WarmupSeconds 0
```

Measurements from 29 November 2026 on Windows 11 25H2, build 26200, with an Intel Core i7-12650H, 16 logical CPUs and WebView2 158.0.4370.45. The build used Rust stable and the optimized x64 profile.

## Desktop idle

The app warmed up for five seconds. The sample then covered 15.46 seconds with no active pairing or media.

| Metric | Observed |
| --- | ---: |
| CPU share of host, PocketMic and child processes | 0.341% |
| Aggregate working set | 406.4 MiB |
| Aggregate private committed memory | 181.5 MiB |
| Owned WebView2 processes | 6 |

The idle CPU sample met the initial 1% target. The 150 MB memory target was missed on this host. Aggregated working sets can count shared pages more than once. Private committed memory is also provided for comparison across runs.

```powershell
./scripts/measure-idle.ps1 -Executable ./artifacts/windows/PocketMic.exe -Seconds 15
```

### Windows release candidate

The candidate requests WebView2's low memory target when the window loses focus or is minimized. The interface also pauses polling while hidden. Each sample included PocketMic and its six WebView2 processes while no audio was streaming.

| Build and window state | Sample | Host CPU | Working set | Private committed |
| --- | ---: | ---: | ---: | ---: |
| Earlier build, minimized | 15.57 s | 0.0% | 421.0 MiB | 183.2 MiB |
| Candidate, visible | 15.47 s | 0.0% | 407.4 MiB | 183.5 MiB |
| Candidate, minimized | 15.51 s | 0.0% | 130.9 MiB | 187.1 MiB |

The minimized working set dropped by about 69%. Private committed memory remained above 150 MB in both candidate states, and visible working set remained above the target. CPU values are rounded samples from an idle process tree.

```powershell
./scripts/measure-idle.ps1 -ProcessId (Get-Process PocketMic).Id -Seconds 15
```

### Live smartphone on the production-configured build

The desktop displayed a direct ICE route and 48 kHz WASAPI output while receiving the physical phone's stream. A 25.39-second process-tree sample, including six WebView2 processes, measured 1.231% host CPU, 231.7 MiB summed working set, and 215.6 MiB private committed memory. The build sampled here preceded the jitter-buffer refill fix. Repeat this measurement after rebuilding and re-pairing. The end-to-end onset measurement still requires claps at both microphones while the stream is live.

## Synthetic audio processing

The release benchmark fed 3,000 ten-millisecond PCM frames through the 48 kHz playout and DSP path using encoded 440 Hz Opus packets. Decode timings include frames consuming already decoded PCM. Neither run had any RTP loss under the synthetic arrival schedule.

| Preset | Decode p50 / p95 | DSP p50 / p95 |
| --- | ---: | ---: |
| Natural | 25.8 / 118.0 µs | 6.0 / 8.7 µs |
| Meetings with RNNoise | 11.9 / 129.6 µs | 104.6 / 169.5 µs |

```powershell
cargo run --locked --release -p pocketmic-audio --example benchmark
```

The benchmark excludes browser microphone capture, network delay, WASAPI output, and recording through VB-CABLE. The live CPU sample above covers the running desktop process tree. End-to-end latency requires a separate acoustic onset measurement. [Acceptance procedure](ACCEPTANCE.md)
