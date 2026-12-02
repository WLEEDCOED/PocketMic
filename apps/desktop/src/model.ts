export type Locale = "en" | "ar";
export type View = "overview" | "connect" | "studio" | "devices" | "settings" | "diagnostics" | "setup";
export type Profile = "ultra_low" | "balanced" | "high_quality" | "unstable";
export interface Dsp {
  inputDb: number; outputDb: number; mute: boolean; denoise: boolean; gate: boolean; agc: boolean;
  compressor: boolean; limiter: boolean; highPass: boolean; eq: boolean; eqDb: [number, number, number]; profile: Profile;
}
export type Toggle = keyof Pick<Dsp, "denoise" | "gate" | "agc" | "compressor" | "limiter" | "highPass" | "eq">;
export interface Preferences {
  language: Locale; computerName: string; minimizeToTray: boolean; startMinimized: boolean; startup: boolean;
  hotkey: string; relayOnly: boolean; playbackId: string | null; recordingId: string | null; audio: Dsp;
}
export interface Snapshot {
  phomic: null | { mode: string; state: string; phone: string | null; muted: boolean; received: number; error: string | null };
  preferences: Preferences; headline: string; problem: string | null; cloudConfigured: boolean; activeSeconds: number | null;
  pairing: null | { code: string | null; link: string | null; qrSvg: string | null; session: {
    id: string; state: string; phoneName?: string; expiresAt: string; relayOnly: boolean; generation: number;
  } };
  peer: null | { state: string; iceState: string; route?: string; rttMs?: number; turnAvailable: boolean };
  audio: null | { sampleRate: number | null; issue: string | null; network: {
    received: number; lost: number; jitterMs: number; bufferMs: number; bitrate: number;
    underruns: number; overruns: number; decodeUs: number; dspUs: number;
  } };
  levels: null | { peakDb: number; rmsDb: number; clips: number; waveform: number[] };
}
export type Endpoint = { id: string; name: string; isCapture: boolean; cableHint: boolean };
export type Test = { peakDb: number; signalShare: number; playbackHz: number; recordingHz: number };
export type Health = { configured: boolean; ready?: boolean; turnConfigured: boolean };
export const natural: Dsp = {
  inputDb: 0, outputDb: 0, mute: false, denoise: false, gate: false, agc: false,
  compressor: false, limiter: true, highPass: true, eq: false, eqDb: [0, 0, 0], profile: "balanced",
};
export const presets: Record<string, Partial<Dsp>> = {
  natural,
  gaming: { denoise: true, gate: true, compressor: true, profile: "ultra_low" },
  meetings: { denoise: true, agc: true, compressor: true },
  podcast: { compressor: true, eq: true, eqDb: [-2, 1.5, 2] },
  studio: { compressor: true, profile: "high_quality", eq: true, eqDb: [-1, 1.5, 1] },
  raw: { limiter: false, highPass: false },
};
