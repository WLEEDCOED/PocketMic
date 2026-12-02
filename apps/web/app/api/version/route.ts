import { version } from "@pocketmic/protocol";
export async function GET() { return Response.json({ version, protocol: 1 }, { headers: { "Cache-Control": "no-store" } }); }
