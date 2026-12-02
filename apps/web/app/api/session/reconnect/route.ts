import { handle } from "../../../../lib/api";
export const runtime = "nodejs";
export async function POST(request: Request) { return handle(request, "reconnect"); }
