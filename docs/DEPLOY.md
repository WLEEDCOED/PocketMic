# Deploy PocketMic

Use dedicated staging and production resources. The desktop builds point to the environment they were built for.

## Zero-cost production

Keep the existing PocketMic Vercel Hobby project and create a dedicated project inside a Supabase **Free** organization with an available project slot. Check the organization plan before creating the project. Set `TURN_ENABLED=false` and leave the Cloudflare TURN credentials unset. The hosted direct-only configuration is capped at eight active sessions. Some network pairs will need to share a Wi-Fi network for the acceptance test.

PocketMic’s public production origin is [pocketmic-alpha.vercel.app](https://pocketmic-alpha.vercel.app). The dedicated Supabase Free project is `pocketmic` in Mumbai (`ap-south-1`). Vercel Production holds its public connection variables and stores the production HMAC key and server key as write-only secrets. Keep both secrets out of chat, shell arguments and source files.

Use the official Supabase CLI sign-in flow. The workspace copy on Windows is `.toolchains/supabase/supabase.exe`. A successful sign-in grants the CLI access to your Supabase organization. [Supabase CLI sign-in](https://supabase.com/docs/reference/cli/supabase-login)

## Supabase

1. Create a dedicated PocketMic project on the intended plan. Copy the project URL and **publishable key** from **Connect** or **Settings → API Keys**. Create or copy a **secret key** for the Vercel server. Store it in the Vercel server environment.
2. Enable **Allow anonymous sign-ins** in Authentication. Set an IP limit appropriate for the expected audience. PocketMic authenticates with email-free identities on both devices. The current desktop identity flow uses Windows Credential Manager and has no interactive CAPTCHA challenge.
3. In Realtime settings, disable **Allow public access**. The private Realtime policy belongs to a dedicated database. Enable anonymous Auth and run the isolation tests before allowing production users.
4. From the repo root, authenticate the Supabase CLI and apply both migrations. Review the target project ref and the dry run before pushing.

```text
supabase login
supabase link --project-ref YOUR_POCKETMIC_PROJECT_REF
supabase db push --dry-run
supabase db push
```

5. Enable Supabase Cron in the dashboard and schedule `select public.pm_cleanup();` every hour. The default keeps expired sessions and rate-limit buckets for one day. Run routine orphaned anonymous-user cleanup only on a dedicated instance, with a reviewed retention period and filters for identities still needed by desktop installations.

On the dedicated production project, versions `202611290001` and `202611290002` were applied together from the dashboard and recorded in migration history. The active `pocketmic-hourly-cleanup` job calls `public.pm_cleanup()` at the top of each hour. Use the CLI to preview and apply future migrations after linking the dedicated project.

[Supabase anonymous Auth](https://supabase.com/docs/guides/auth/auth-anonymous) · [Private Realtime settings](https://supabase.com/docs/guides/realtime/settings) · [Realtime authorization](https://supabase.com/docs/guides/realtime/authorization)

## Vercel

1. Use the existing PocketMic Vercel Hobby project for production. Its **Framework Preset** is Next.js, **Root Directory** is `apps/web`, **Include source files outside the Root Directory** is on, and **Node.js Version** is 24.x. Vercel detects pnpm from the workspace lockfile.
2. In Environment Variables, set the three website public variables and the two server secrets shown below. Set Preview and Production values independently. Generate the pairing HMAC key from at least 32 cryptographically random bytes.
3. Deploy Preview and copy its actual HTTPS origin. Set `NEXT_PUBLIC_APP_URL` to the intended canonical origin and redeploy if the URL changed. Use a staging URL and matching Supabase project for staging builds. Preview deployment protection can require an operator to allow phone access for on-device tests.
4. Check `GET /api/version`, `GET /api/health` and `/connect` over HTTPS. Health returns HTTP 200 with `ready: true` only when the server credentials can invoke the readiness RPC and Postgres reports both signaling policies and enabled Realtime RLS. HTTP 503 indicates either missing configuration or a database readiness failure. Verify anonymous Auth and private-only routing separately using the acceptance guide.
5. Deploy production after the staging gates pass. Set `POCKETMIC_APP_URL`, `POCKETMIC_SUPABASE_URL` and `POCKETMIC_SUPABASE_PUBLISHABLE_KEY` from the verified production environment, then rebuild the installers.

| Variable | Location |
| --- | --- |
| `NEXT_PUBLIC_APP_URL` | Website HTTPS origin |
| `NEXT_PUBLIC_SUPABASE_URL` | Supabase project URL |
| `NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY` | Supabase public key |
| `SUPABASE_SECRET_KEY` | Vercel server-only |
| `PAIRING_HMAC_KEY` | Vercel server-only, unique per environment |
| `TURN_ENABLED` | `false` in production |
| `MAX_ACTIVE_SESSIONS` | `8` in production |
| `NEXT_PUBLIC_DOWNLOAD_URL`, `NEXT_PUBLIC_CHECKSUM_URL`, `NEXT_PUBLIC_REPOSITORY_URL` | Optional release links |

The service requires TLS. To exercise the Vercel deployment manually, use the full HTTPS origin from the deployment result. The Next.js development server is for local development and automated tests.

[Vercel monorepo configuration](https://vercel.com/docs/monorepos) · [Vercel CLI deployment](https://vercel.com/docs/cli/deploy)

## Cloudflare TURN

Start with `TURN_ENABLED=false`. To enable relay, create a Realtime TURN key in the PocketMic Cloudflare account and configure **server-only** `CLOUDFLARE_TURN_KEY_ID` and `CLOUDFLARE_TURN_API_TOKEN`. Set `TURN_ENABLED=true` in the intended Vercel environment. The API issues temporary credentials only for approved, live generations. Set `TURN_CREDENTIAL_TTL_SECONDS` at least as long as `SESSION_EXPIRATION_SECONDS` so the credential remains valid for a full session. A new generation requests fresh credentials. Use relay-only diagnostics to verify the selected candidate pair on both devices.

Set a practical `MAX_ACTIVE_SESSIONS`. `RATE_LIMIT_CONFIGURATION` can override entries in the server rate map with a JSON object such as `{"redeem":[8,300]}`. Provider Auth adds its own anonymous sign-up rate limit.

As of 29 November 2026, Vercel Hobby is for personal noncommercial use. Supabase Free projects can pause after inactivity and have usage quotas. Cloudflare charges for TURN egress after the applicable allowance. Review all three dashboards and current terms before opening a deployment to other users. Track function requests, Realtime connections and relay egress. Set provider usage notifications or budget alerts where the project plan supports them.

[Cloudflare TURN credentials](https://developers.cloudflare.com/realtime/turn/generate-credentials/) · [TURN pricing](https://developers.cloudflare.com/realtime/turn/pricing/) · [Vercel Hobby](https://vercel.com/docs/plans/hobby) · [Supabase pricing](https://supabase.com/pricing)

## Packaging

Build NSIS and MSI with Tauri on Windows x64. Run `scripts/package.ps1` to collect the executable, installers and SHA-256 hashes. The GitHub release workflow creates downloadable build artifacts and expects production public variables in a protected environment. Use an owner-provided code-signing certificate and verify the signature before publishing. Windows SmartScreen may warn for unsigned or unfamiliar releases. VB-CABLE is installed separately.

The packaging workflow is manual (`workflow_dispatch`) and retains its Actions artifact for one day. Publishing a tag does not start another packaging run. Reviewed binaries are distributed as GitHub Release assets. CI uses standard GitHub-hosted runners on this public repository; no larger runners, paid subscriptions, or higher cache/storage limits are configured.
