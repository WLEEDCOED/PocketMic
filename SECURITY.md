# Security

Report suspected vulnerabilities using [GitHub private vulnerability reporting](https://github.com/WLEEDCOED/PocketMic/security/advisories/new), which is enabled for this repository. Include the version, affected component, and sanitized evidence. Keep pairing tokens, access tokens, SDP, private addresses, and recordings out of reports.

## Trust boundaries

Phomic interoperability uses plain BLE GATT, plaintext LAN control/audio, or Apple's local usbmux service. Its four-digit pairing code provides limited access control. It does not provide encryption or authenticated media. The desktop discloses the active transport and this limitation. [Phomic security and acceptance](docs/PHOMIC.md)

The [Phomic source review](docs/PHOMIC-SECURITY.md) records the USB loopback boundary, Apple computer-trust permissions, parser hardening, dependency warnings, and the unverified relationship between upstream source and the App Store binary.

- The desktop trusts the configured Vercel and Supabase services, which coordinate peer identity and negotiation. DTLS-SRTP encrypts media, including media transiting TURN. PocketMic has no independently verified peer fingerprint.
- Vercel verifies the Supabase anonymous identity before calling server-only SQL functions. A database row lock and atomic token consumption enforce one device claim. Manual attempts use distributed per-identity and per-origin buckets.
- A private signaling topic is exposed only after explicit desktop approval. Generation changes and revocation rotate the topic. Enable private-only Realtime in the Supabase project.
- Existing Realtime connections may retain cached authorization briefly. Both clients poll lease state and close media on revocation or loss of the authorization lease. Desktop Emergency Stop also silences output locally before contacting the server.
- The desktop stores refresh credentials in Windows Credential Manager. Browser authentication lives in memory. QR credentials travel in the URL fragment, which the browser removes before attempting redemption. Pairing requests, diagnostics and the phone capture page use redaction and no-store behavior.
- Vercel secrets and Cloudflare TURN keys stay server-side. The build embeds public cloud configuration. The app contains no analytics or recording pipeline.

## Review scope

The Windows candidate checks VB-CABLE driver identification before opening a test or playback stream. This prevents a physical speaker and microphone pair from passing the tone check through acoustic feedback. The readiness RPC is restricted to `service_role` and exposes a boolean check of the expected Realtime policies and RLS state. The dedicated hosted project accepts private Realtime channels. The live smoke test verified approved signaling, rejection of public channels and unrelated users, generation rotation, and revocation.

The embedded PostgreSQL tests run both migrations and exercise RLS with test Auth and Realtime schema functions. Live token refresh and existing subscription authorization caching still need focused acceptance. See [the acceptance guide](docs/ACCEPTANCE.md). A third-party security audit remains outstanding.

[Security review](security_best_practices_report.md)
