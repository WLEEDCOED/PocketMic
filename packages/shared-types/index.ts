export const cloudflareStun = "stun:stun.cloudflare.com:3478";
export const version = "0.1.0";
export const pairingCode = /^[23456789ABCDEFGHJKLMNPQRSTUVWXYZ]{8}$/;
export const pairingToken = /^[A-Za-z0-9_-]{43}$/;
export type Role = "phone" | "desktop";
export type SessionState = "waiting" | "pending" | "approved" | "rejected" | "revoked" | "expired";
export interface Session {
  id: string;
  state: SessionState;
  generation: number;
  topic?: string;
  desktopName: string;
  phoneName?: string;
  relayOnly: boolean;
  expiresAt: string;
}
export type Signal = {
  generation: number;
  from: Role;
} & (
  | { kind: "offer" | "answer"; data: string }
  | { kind: "ice"; data: RTCIceCandidateInit }
);
export function parseSignal(value: unknown, generation: number, from: Role): Signal | undefined {
  if (!value || typeof value !== "object") return;
  const s = value as Partial<Signal>;
  if (s.from !== from || s.generation !== generation) return;
  if (s.kind === "offer" || s.kind === "answer") {
    if (s.kind !== (from === "phone" ? "offer" : "answer")) return;
    if (typeof s.data === "string" && s.data.length <= 32_768 && s.data.startsWith("v=0")) return s as Signal;
  }
  if (s.kind === "ice" && s.data && typeof s.data === "object") {
    const c = s.data;
    if (typeof c.candidate !== "string" || !c.candidate.startsWith("candidate:") || c.candidate.length > 1024) return;
    if (c.sdpMid != null && (typeof c.sdpMid !== "string" || c.sdpMid.length > 32)) return;
    if (c.sdpMLineIndex != null && c.sdpMLineIndex !== 0) return;
    if (c.usernameFragment != null && (typeof c.usernameFragment !== "string" || c.usernameFragment.length > 256)) return;
    return { from, generation, kind: "ice", data: { candidate: c.candidate, sdpMid: c.sdpMid, sdpMLineIndex: c.sdpMLineIndex, usernameFragment: c.usernameFragment } };
  }
}
