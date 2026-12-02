# PocketMic 0.1.0 release status

## GitHub publication — 2 December 2026

- Confirmed the authenticated GitHub account is `WLEEDCOED` (ID 143017217). Set repository-local author and committer to that account's GitHub noreply identity; global Git identity is not used by this project.
- Prepared English and Arabic illustrated READMEs, a custom repository cover, a USB routing diagram, actual Audio Studio/VB-CABLE/USB controls screenshots, contribution instructions, issue forms, and RC1 release notes. Idle UI captures are explicitly identified as such.
- Checked local documentation/image targets and scanned publication candidates for credential patterns. Build directories, installed tools, `.env` files and provider metadata are ignored; the only initial credential-pattern match was an explicitly synthetic readiness-test fixture.
- Preserve the unsigned RC status, known experimental transports, measured-resource scope, and outstanding physical/latency tests. Publish the reviewed Windows binaries with SHA-256 checksums and the full Phomic MIT notice.
- Use standard runners for public-repository CI. Packaging runs only on manual dispatch with one-day artifact retention; no paid service or higher storage limit is configured.
- Published the source at `https://github.com/WLEEDCOED/PocketMic`. GitHub's commit API confirms both author and committer resolve to `WLEEDCOED`. Enabled private vulnerability reporting and configured repository description, homepage and topics.
- Published `v0.1.0-rc.1` as a prerelease authored by `WLEEDCOED`, with EXE, NSIS, MSI, SHA-256 manifest and Phomic MIT notice. All five GitHub asset digests matched local files; downloaded all five assets and verified SHA-256 again. Anonymous HTTP requests returned 200 for the setup installer and repository cover.
- Configured only the three public desktop build variables in GitHub's `production` environment; no server keys were copied. Fixed Supabase setup rate limiting by pinning the locally used CLI version and supplying the workflow's ephemeral GitHub token. The corrected web and hosted local-Supabase CI jobs passed; Windows and Rust audit completion is tracked with the workflow run.

## USB follow-up — 2 December 2026

- Reviewed upstream iOS USB listener, streaming, update-check code, protocol and privacy disclosures. Recorded source findings and residual plaintext/local-service trust limitations in `docs/PHOMIC-SECURITY.md`. App Store binary equivalence is not established.
- Installed the free official Apple Devices package `AppleInc.AppleDevices 1.1792.39682.0` through Microsoft's Store source. Windows detected Apple iPhone and Apple Mobile Device USB Composite Device with status OK. After launching Apple Devices, `AppleMobileDeviceProcess` listened on `127.0.0.1:27015`; its Authenticode signature validated as Apple Inc.
- Hardened Listen/Connect acknowledgement parsing and transaction tags, isolated tunnel failures, added Apple service retry and explicit waiting states, bounded tracked devices, and closed refused-port probes without retaining `TIME_WAIT`.
- Seven Rust transport tests passed outside the network sandbox, including malformed/rejected discovery acknowledgements and a simulated tunnel exercising refused port retry, fragmented PCM, mute/unmute and reconnect. These tests are not physical iPhone compatibility evidence.
- Stable `rustc 1.100.1` was verified. Current RustSec scan reports the transitive dalek AVX-512 advisory (its affected 4.1.3 backend requires nightly), five unmaintained warnings and two yanked-version warnings; details and remaining maintenance are documented in the security review.
- Strict workspace/all-targets Clippy, Cargo formatting, TypeScript and Vite production build passed. Built updated EXE, NSIS and MSI candidates in `artifacts/windows-phomic-usb`; all SHA-256 manifest entries matched and MIT notice was included. Packages are unsigned. Launched the updated EXE.
- The real iPhone Phomic client completed the USB handshake with the updated desktop and the screenshot showed connected with 761 received frames; this establishes initial App Store client interoperability. The owner reported speaking, muting for five seconds and unmuting. Those mute/audio actions were not independently measured at CABLE Output. Installed Phomic version still needs recording.
- A 25.46-second connected USB process-tree sample including six WebView2 processes measured 0.246% host CPU, 173.5 MiB summed working set and 198.8 MiB private committed memory. The sample overlapped owner speech/mute actions; it is not an end-to-end latency measurement.
- USB troubleshooting, source security review and bilingual setup documentation were updated. Windows UI automation was stopped by physical Escape. Real CABLE Output capture, physical unplug/replug, USB-specific receiving-app compatibility, audio quality and end-to-end latency remain pending. Do not mark the release production-ready.

## Phomic integration — 1 December 2026

- Added Rust BLE v2 WinRT peripheral, Wi-Fi v1 TCP/UDP and DNS-SD, and Apple usbmux transports. Added actual transport controls, runtime status, errors and plaintext disclosure to the existing desktop.
- PCM enters the existing jitter, DSP, and VB-CABLE path directly. BLE Opus reuses PocketMic's decoder. Bounded legacy ADPCM fallback is included. Remote mute silences the local output.
- Preserved WebRTC mode and its production build configuration. New transports use local services and require no cloud or paid infrastructure.
- Preserved the Nordohm MIT license in `third_party/phomic/LICENSE` and configured installer resources to include it.
- Strict workspace Clippy passed. Seven audio tests and six transport tests passed, including local TCP/UDP handshake and PCM delivery, and a simulated usbmux tunnel carrying interleaved JSON and PCM. Desktop TypeScript and the optimized Tauri build passed.
- Built EXE, NSIS, and MSI candidates in `artifacts/windows-phomic`, with the complete Phomic MIT notice and SHA-256 manifest. The binaries are unsigned.
- On this Windows host the adapter reports GATT peripheral support, but repeated actual advertising attempts abort with Windows Bluetooth error 0. The normal desktop UI reproduces this failure and correctly reports stopped with zero received frames. The owner has been asked to restart Bluetooth before another physical test.
- Actual Phomic App Store audio, Bluetooth latency, Wi-Fi and USB hardware compatibility remain unverified. Previous browser-mode iPhone results do not establish Phomic compatibility. No Phomic latency or audio quality result is claimed.

## Zero-cost production work

- Kept the existing Vercel Hobby project. Verified production-only scopes for the canonical URL, Supabase public configuration, sensitive pairing HMAC key, and sensitive Supabase server key. `TURN_ENABLED=false` and the direct session cap is eight. The deployed `/api/health` returns HTTP 200 with `configured: true`, `ready: true`, and `turnConfigured: false`.
- Created the dedicated `pocketmic` Supabase Free project in Mumbai (`ap-south-1`). Default RLS is enabled for new public tables, automatic Data API grants are off, anonymous sign-ins are enabled, and Realtime accepts private channels only. The CLI is installed and its separate device authorization is pending.
- Applied `202611290001_pocketmic.sql` and `202611290002_readiness.sql` in one transaction through the signed-in dashboard. Both versions appear in Supabase migration history. Hosted PostgreSQL returned `database_ready=true`, `server_can_check=true`, and `browser_can_check=false`. Local tests also verify a missing Realtime policy fails readiness.
- Built and launched the first production-configured Windows candidate. The revised unsigned EXE, NSIS, and MSI are in `artifacts/windows-production-retest`. They include the jitter-buffer correction. The earlier production and local-only builds remain in their own directories.
- Windows launched the candidate. The setup screen identified missing VB-CABLE endpoints and disabled the 440 Hz test. Rust tests, strict Clippy, TypeScript, Next.js and Vite builds, and all three Playwright tests passed. The npm audit found no known vulnerabilities. RustSec still reports five unmaintained transitive dependencies.
- The candidate reduced summed minimized working set from 421.0 to 130.9 MiB on the Windows test host. Candidate private committed memory was 187.1 MiB minimized and 183.5 MiB visible. Visible working set was 407.4 MiB. [Performance measurements](docs/PERFORMANCE.md)
- VB-CABLE is now installed. PocketMic passed the 440 Hz Windows loopback from CABLE Input to CABLE Output at −16.5 dBFS. OBS Studio 31.0.0 and Discord’s local Mic Test detected the reference tone on the selected CABLE Output. Windows Sound Recorder saved a local recording with the reference tone and surrounding silence visible in the waveform. [Hardware procedure](docs/ACCEPTANCE.md) · [Driver instructions](drivers/README.md)
- An iPhone paired with the Windows build and streamed over direct WebRTC into 48 kHz WASAPI playout. During this connection, PocketMic and WebView2 measured 1.231% host CPU, 231.7 MiB working set, and 215.6 MiB private memory. The session later showed revoked. Live speech quality, user-controlled mute, reconnect, and acoustic onset latency await a fresh session with the revised jitter buffer. [Performance measurements](docs/PERFORMANCE.md)

## Implemented

- Next.js web pages and authenticated API routes, Supabase SQL migrations, private Realtime policies, and optional Cloudflare STUN and TURN configuration.
- Anonymous desktop identity stored in Windows Credential Manager, short-lived QR and manual pairing, atomic redemption, explicit approval and revocation, and generation-scoped reconnect.
- Rust audio-only WebRTC receiver, Opus decoder, RTP ordering and loss concealment, bounded playout, DSP, real audio metrics and WASAPI virtual endpoint routing.
- Endpoint selection by Windows ID and a 440 Hz loopback test before a new session. Local gain, mute, RNNoise, gate, compressor, AGC, limiter, high-pass filter, three-band EQ, presets and playout profiles.
- English and Arabic React interfaces, system tray, startup preferences, global mute shortcut, emergency shutdown, sanitized diagnostics, packaging, and CI workflows.

## Automatically tested

- Rust audio and transport tests, including real Opus decoding and bounded-buffer behavior.
- PostgreSQL migration against embedded PostgreSQL and minimal Auth and Realtime fixtures. The tests cover ownership, token reuse, rate limits, RLS, generation rotation, and revoked sessions.
- Chromium verifies the encrypted media path from a browser-generated 440 Hz signal to the Rust decoder. Playwright also exercises the mobile layout, Arabic RTL and explicit capture consent using mocked pairing API responses.
- TypeScript, ESLint, production Next.js and Vite builds, Cargo formatting and strict Clippy. Production npm audit found no known vulnerabilities. The updated Cargo lockfile passed RustSec with unmaintained transitive dependency warnings.

## Deployed and smoke-tested

- Vercel linked a new PocketMic project with root `apps/web`, Next.js and Node 24. The CLI assigned the first web build to the public production domain. A separate protected preview also built successfully.
- [Public website](https://pocketmic-alpha.vercel.app) and [production health](https://pocketmic-alpha.vercel.app/api/health)
- The original HTTPS phone route returned 200 with microphone scoped to the same origin, no-store caching and frame denial. The version endpoint returned 0.1.0. An unauthenticated pairing request returned 401. The replacement deployment fixed the HTTP 503 by allowing the documented optional rate-limit overrides. Tests cover absent, partial and unrecognized overrides.
- The deployed pairing smoke test passed with disposable anonymous identities. It verified one-time redemption, desktop approval, private-only Realtime, approved broadcast, direct-only ICE credentials, reconnect generation rotation, and revocation. It exercised signaling without phone media.
- The provider assigned the public URL. Use the actual URL above when deploying the production database configuration. The canonical public URL is set for the next production deployment. Deployment protection on the preview requires authorized access.

## Windows x64 artifacts

- Tauri built a production-configured x64 executable, NSIS installer, and MSI. Windows reports all three artifacts are unsigned. The checksums were verified and the executable paired through the public production site.
- The executable ran on Windows 11 25H2. The native overview displayed and the setup screen opened with the cable test disabled until endpoints are selected. A 15.46-second idle sample including six WebView2 processes measured 0.341% host CPU, 181.5 MiB private memory and 406.4 MiB summed working set. The initial memory target was missed. [Performance measurements](docs/PERFORMANCE.md)
- Installation and removal on clean Windows systems still require acceptance testing.

## Physically verified and pending hardware acceptance

- Windows reported CABLE Input, CABLE In 16ch, and CABLE Output after driver installation. The PocketMic test used CABLE Input and CABLE Output.
- Verify the revised jitter buffer with a fresh phone session, then validate audio quality and latency. Additional coverage includes iPhone Safari and Android Chrome, Windows 10, mobile data, different networks, hot-plug, sleep recovery, and sustained streaming. Relay coverage is outside the zero-cost release. [Acceptance procedure](docs/ACCEPTANCE.md)

## Blocked by external configuration

- A replacement Supabase server key is in Vercel. Revoking the original unused project key is pending the owner’s confirmation. The Supabase CLI still requires separate authorization on this Windows account. The production release was configured through the signed-in dashboard.
- Public download links await on-device acceptance and explicit publication authorization.
- Relay acceptance is outside the zero-cost release. Production TURN is disabled.
- Signing requires the owner’s certificate. Public artifact publication is pending.

## Experimental or pending implementation

- Reconnect rotates the ICE session and creates a fresh peer. In-place ICE restart is unimplemented. Quality profiles control playout buffering, and Opus bitrate follows browser negotiation.
- Cold startup timing, acoustic end-to-end microphone latency, hours-long stability and audio-quality measurements are pending. The first live CPU and memory sample is recorded above.
- A persistent trusted-device directory, monitoring output, native mobile background capture, and a custom signed driver remain open. The current devices view handles the current phone and virtual endpoints. Native tray labels and some native errors are English.
- Live PostgREST concurrency and Realtime authorization caching require a Supabase deployment or working local Supabase containers. Docker’s Linux engine was unavailable on this machine. The CI workflow includes the real Supabase database test job.

[Build and deployment](docs/DEPLOY.md) · [Security](SECURITY.md)

[Security review](security_best_practices_report.md)
