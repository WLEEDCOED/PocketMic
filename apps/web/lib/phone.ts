import { createClient, type RealtimeChannel, type SupabaseClient } from "@supabase/supabase-js";
import { parseSignal, type Session, type Signal } from "@pocketmic/protocol";

type Status = "idle" | "pairing" | "pending" | "ready" | "asking" | "connecting" | "live" | "recovering" | "ended";
type Ice = { iceServers: RTCIceServer[]; turnAvailable: boolean };
export interface PhoneStatus {
  state: Status;
  session?: Session;
  error?: string;
  level: number;
  muted: boolean;
  route?: string;
  rttMs?: number;
  turn?: boolean;
}
type Update = (status: PhoneStatus) => void;
const terminal = new Set(["revoked", "expired", "rejected"]);
const clientOptions = { auth: { persistSession: false, detectSessionInUrl: false, autoRefreshToken: true } };

export function initialStatus(): PhoneStatus { return { state: "idle", level: 0, muted: false }; }

export class Phone {
  private client?: SupabaseClient;
  private status = initialStatus();
  private channel?: RealtimeChannel;
  private pc?: RTCPeerConnection;
  private stream?: MediaStream;
  private context?: AudioContext;
  private analyser?: AnalyserNode;
  private wake?: WakeLockSentinel;
  private poll?: ReturnType<typeof setTimeout>;
  private measure?: ReturnType<typeof setInterval>;
  private retry?: ReturnType<typeof setInterval>;
  private recovery?: ReturnType<typeof setTimeout>;
  private epoch = 0;
  private deadline = 0;
  private previousStart = false;
  private disposed = false;
  private readonly abort = new AbortController();

  constructor(private readonly onStatus: Update) {}

  private set(change: Partial<PhoneStatus>) {
    if (this.disposed) return;
    this.status = { ...this.status, ...change };
    this.onStatus(this.status);
  }

  private async post<T>(path: string, data: object): Promise<T> {
    const jwt = (await this.client?.auth.getSession())?.data.session?.access_token;
    if (!jwt) throw new Error("unauthorized");
    const response = await fetch("/api/" + path, {
      method: "POST", headers: { Authorization: "Bearer " + jwt, "Content-Type": "application/json" },
      credentials: "omit", cache: "no-store",
      signal: AbortSignal.any([this.abort.signal, AbortSignal.timeout(9500)]), body: JSON.stringify(data),
    });
    const result = await response.json();
    if (!response.ok) throw new Error(typeof result.error === "string" ? result.error : "network");
    return result as T;
  }

  async pair(credential: string, name: string) {
    if (this.disposed || !["idle", "ended"].includes(this.status.state)) return;
    this.set({ ...initialStatus(), session: undefined, error: undefined, state: "pairing" });
    try {
      const url = process.env.NEXT_PUBLIC_SUPABASE_URL;
      const key = process.env.NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY;
      if (!window.isSecureContext) throw new Error("insecure");
      if (!url || !key) throw new Error("service_unavailable");
      this.client ||= createClient(url, key, clientOptions);
      if (!(await this.client.auth.getSession()).data.session) {
        const auth = await this.client.auth.signInAnonymously();
        if (auth.error) throw new Error(auth.error.status === 429 ? "rate_limited" : "auth_failed");
      }
      const result = await this.post<{ session: Session }>("pairing/redeem", { credential, name });
      this.previousStart = false;
      this.deadline = performance.now() + 25_000;
      this.set({ session: result.session, state: "pending" });
      this.schedulePoll(1200);
    } catch (e) {
      this.set({ state: "idle", error: errorCode(e) });
    }
  }

  private schedulePoll(ms: number) {
    if (this.disposed) return;
    clearTimeout(this.poll);
    this.poll = setTimeout(() => { void this.heartbeat(); }, ms);
  }

  private async heartbeat() {
    const current = this.status.session;
    if (!current || this.status.state === "ended") return;
    try {
      const { session } = await this.post<{ session: Session }>("session/heartbeat", { id: current.id });
      if (this.status.session?.id !== current.id || this.disposed || terminal.has(this.status.session.state)) return;
      if (terminal.has(session.state)) {
        this.end(session.state);
        return;
      }
      this.deadline = performance.now() + 25_000;
      if (session.generation >= this.status.session.generation) this.set({ session });
      if (session.state === "approved" && this.status.state === "pending") this.set({ state: "ready" });
      this.schedulePoll(session.state === "approved" ? 6500 : 2500);
    } catch (e) {
      const code = errorCode(e);
      if (code === "session_unavailable" || code === "unauthorized" || performance.now() > this.deadline) this.end("desktop_unavailable");
      else this.schedulePoll(3000);
    }
  }

  async start(browserProcessing: boolean, keepAwake: boolean) {
    if (this.status.state !== "ready" || !this.status.session) return;
    if (!navigator.mediaDevices?.getUserMedia || !window.RTCPeerConnection) { this.set({ error: "unsupported" }); return; }
    const epoch = ++this.epoch;
    this.set({ error: undefined, state: "asking", muted: false, route: undefined, rttMs: undefined });
    try {
      try {
        this.context = new AudioContext();
        void this.context.resume().catch(() => {});
      } catch { this.context = undefined; }
      const stream = await navigator.mediaDevices.getUserMedia({
        video: false,
        audio: { channelCount: { ideal: 1 }, echoCancellation: false, autoGainControl: browserProcessing, noiseSuppression: browserProcessing },
      });
      if (!this.active(epoch)) { stream.getTracks().forEach((track) => track.stop()); return; }
      this.stream = stream;
      for (const track of stream.getAudioTracks()) track.onended = () => { if (this.active(epoch)) this.interrupted("capture_ended"); };
      if (this.context) {
        this.analyser = this.context.createAnalyser();
        this.analyser.fftSize = 256;
        this.context.createMediaStreamSource(stream).connect(this.analyser);
      }
      if (keepAwake && "wakeLock" in navigator) {
        void navigator.wakeLock.request("screen").then((lock) => {
          if (this.active(epoch)) this.wake = lock;
          else void lock.release();
        }).catch(() => {});
      }
      const rotate = this.previousStart;
      this.previousStart = true;
      await this.connect(epoch, rotate);
    } catch (e) {
      if (this.active(epoch)) this.interrupted(errorCode(e));
    }
  }

  private active(epoch: number) { return !this.disposed && this.epoch === epoch; }

  private async connect(epoch: number, rotate: boolean) {
    const client = this.client;
    const stream = this.stream;
    let session = this.status.session;
    if (!session || !client || !stream) throw new Error("session_unavailable");
    this.set({ state: rotate ? "recovering" : "connecting" });
    if (rotate) {
      const result = await this.post<{ session: Session }>("session/reconnect", { id: session.id, generation: session.generation });
      session = result.session;
      if (!this.active(epoch)) return;
      this.set({ session });
    }
    const { generation, topic, relayOnly, id } = session;
    if (!topic) throw new Error("session_unavailable");
    const ice = await this.post<Ice>("ice/credentials", { id, generation });
    if (!this.active(epoch)) return;
    const jwt = (await client.auth.getSession()).data.session?.access_token;
    if (!jwt) throw new Error("unauthorized");
    await client.realtime.setAuth(jwt);
    if (!this.active(epoch)) return;
    this.set({ turn: ice.turnAvailable });
    const pc = new RTCPeerConnection({ iceServers: ice.iceServers, iceTransportPolicy: relayOnly ? "relay" : "all" });
    const channel = client.channel(topic, { config: { private: true, broadcast: { ack: true, self: false } } });
    this.pc = pc;
    this.channel = channel;
    const valid = () => this.active(epoch) && this.pc === pc;
    const waiting: RTCIceCandidateInit[] = [];
    const sent: RTCIceCandidateInit[] = [];
    const seen = new Set<string>();
    let candidatesSent = false;
    let answering = false;
    let recovering = false;
    let attempts = 0;

    const send = (kind: string, data: unknown) => channel.send({ type: "broadcast", event: "signal", payload: { kind, data, generation, from: "phone" } });
    const signal = async (s: Signal) => {
      if (!valid()) return;
      if (s.kind === "answer" && !pc.remoteDescription && !answering) {
        answering = true;
        try {
          await pc.setRemoteDescription({ type: "answer", sdp: s.data });
          for (const c of waiting.splice(0)) await pc.addIceCandidate(c).catch(() => {});
        } finally { answering = false; }
      } else if (s.kind === "ice" && seen.size < 48 && !seen.has(s.data.candidate!)) {
        seen.add(s.data.candidate!);
        if (!pc.remoteDescription || answering) waiting.push(s.data);
        else await pc.addIceCandidate(s.data).catch(() => {});
      }
    };

    await new Promise<void>((resolve, reject) => {
      const timeout = setTimeout(() => reject(new Error("signaling")), 9000);
      channel.on("broadcast", { event: "signal" }, ({ payload }) => {
        const parsed = parseSignal(payload, generation, "desktop");
        if (parsed) void signal(parsed).catch(() => { if (valid()) this.interrupted("webrtc_failed"); });
      }).subscribe((status) => {
        if (status === "SUBSCRIBED") { clearTimeout(timeout); resolve(); }
        if (status === "CHANNEL_ERROR" || status === "TIMED_OUT" || status === "CLOSED") {
          clearTimeout(timeout);
          reject(new Error("signaling"));
        }
      });
    });
    if (!valid()) return;

    const recover = () => {
      if (recovering || !valid()) return;
      recovering = true;
      this.closePeer(false);
      void this.connect(epoch, true).catch((e) => { if (this.active(epoch)) this.interrupted(errorCode(e)); });
    };
    pc.onconnectionstatechange = () => {
      if (!valid()) return;
      clearTimeout(this.recovery);
      if (pc.connectionState === "connected") {
        this.set({ state: "live", error: undefined });
        clearInterval(this.retry);
      } else if (pc.connectionState === "disconnected") {
        this.set({ state: "recovering" });
        this.recovery = setTimeout(recover, 4200);
      } else if (pc.connectionState === "failed") {
        if (rotate) this.interrupted("webrtc_failed");
        else recover();
      }
    };

    pc.onicecandidate = ({ candidate }) => {
      if (!candidate || sent.length >= 48 || !valid()) return;
      const data = candidate.toJSON();
      sent.push(data);
      if (candidatesSent) void send("ice", data).catch(() => {});
    };
    const track = stream.getAudioTracks()[0];
    const media = pc.addTransceiver(track, { direction: "sendonly", streams: [stream] });
    const codecs = RTCRtpSender.getCapabilities?.("audio")?.codecs.filter((codec) => codec.mimeType.toLowerCase() === "audio/opus");
    if (codecs?.length && media.setCodecPreferences) media.setCodecPreferences(codecs);
    const offer = await pc.createOffer();
    await pc.setLocalDescription(offer);
    if (!valid()) return;
    const publish = async () => {
      if (!valid() || pc.connectionState === "connected") return;
      if (attempts++ >= 11) {
        if (rotate) this.interrupted("webrtc_failed");
        else recover();
        return;
      }
      await send("offer", offer.sdp);
      for (const candidate of sent) {
        if (valid()) void send("ice", candidate).catch(() => {});
      }
      candidatesSent = true;
    };
    const transmit = () => { void publish().catch(() => {}); };
    transmit();
    this.retry = setInterval(transmit, 2200);
    const samples = new Float32Array(256);
    let lastStats = 0;
    this.measure = setInterval(() => {
      if (!valid()) return;
      this.analyser?.getFloatTimeDomainData(samples);
      this.set({ level: this.status.muted ? 0 : Math.sqrt(samples.reduce((sum, value) => sum + value * value, 0) / samples.length) });
      if (pc.connectionState !== "connected" || performance.now() - lastStats < 1500) return;
      lastStats = performance.now();
      void pc.getStats().then((report) => {
        if (!valid()) return;
        const pairs = [...report.values()].filter((entry) => entry.type === "candidate-pair");
        const transport = [...report.values()].find((entry) => entry.type === "transport" && entry.selectedCandidatePairId);
        const pair = transport ? report.get(transport.selectedCandidatePairId) : pairs.find((entry) => entry.nominated && entry.state === "succeeded");
        if (!pair) return;
        const local = report.get(pair.localCandidateId)?.candidateType;
        const remote = report.get(pair.remoteCandidateId)?.candidateType;
        this.set({ route: local && remote ? (local === "relay" || remote === "relay" ? "relayed" : "direct") : undefined,
          rttMs: typeof pair.currentRoundTripTime === "number" ? pair.currentRoundTripTime * 1000 : undefined });
      }).catch(() => {});
    }, 150);
  }

  mute() {
    if (!this.stream) return;
    const muted = !this.status.muted;
    this.stream.getAudioTracks().forEach((track) => { track.enabled = !muted; });
    this.set({ muted });
  }

  private closePeer(notify: boolean) {
    clearTimeout(this.recovery);
    clearInterval(this.retry);
    clearInterval(this.measure);
    const pc = this.pc;
    const channel = this.channel;
    this.pc = undefined;
    this.channel = undefined;
    pc?.close();
    if (channel) {
      const remove = () => { void this.client?.removeChannel(channel); };
      if (notify && this.status.session) {
        const timeout = setTimeout(remove, 500);
        void channel.send({ type: "broadcast", event: "signal", payload: {
          kind: "stop", from: "phone", generation: this.status.session.generation,
        } }).catch(() => {}).finally(() => { clearTimeout(timeout); remove(); });
      } else remove();
    }
  }

  private stopMedia(notify: boolean) {
    this.epoch++;
    this.stream?.getTracks().forEach((track) => track.stop());
    this.stream = undefined;
    this.closePeer(notify);
    void this.context?.close().catch(() => {});
    this.context = undefined;
    this.analyser = undefined;
    void this.wake?.release().catch(() => {});
    this.wake = undefined;
  }

  stop() {
    this.stopMedia(true);
    if (this.status.session && this.status.state !== "ended") {
      this.set({ state: "ready", level: 0, muted: false, rttMs: undefined, route: undefined });
    }
  }

  private interrupted(error: string) { this.stop(); this.set({ error }); }

  private end(error?: string) {
    this.stopMedia(true);
    clearTimeout(this.poll);
    this.set({ state: "ended", error, level: 0, muted: false, rttMs: undefined, route: undefined });
  }

  async disconnect() {
    const id = this.status.session?.id;
    this.end();
    if (id) await this.post("session/revoke", { id }).catch(() => {});
  }

  dispose() {
    this.disposed = true;
    this.abort.abort();
    this.stopMedia(false);
    clearTimeout(this.poll);
    void this.client?.auth.stopAutoRefresh();
    this.client?.realtime.disconnect();
  }
}

function errorCode(error: unknown): string {
  if (error instanceof DOMException) {
    if (error.name === "NotAllowedError" || error.name === "SecurityError") return "permission_denied";
    if (error.name === "NotFoundError" || error.name === "NotReadableError") return "microphone_unavailable";
    return "network";
  }
  return error instanceof Error ? error.message : "network";
}
