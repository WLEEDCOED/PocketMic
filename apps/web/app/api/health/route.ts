import { availability } from "../../../lib/api";
export async function GET() {
  const state = await availability();
  const headers: Record<string, string> = { "Cache-Control": "no-store" };
  if (state.ready) headers["Vercel-CDN-Cache-Control"] = "max-age=15";
  return Response.json(state, { status: state.ready ? 200 : 503, headers });
}
