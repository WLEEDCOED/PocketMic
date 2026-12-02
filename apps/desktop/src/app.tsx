import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Activity, Cable, CircleAlert, LayoutGrid, QrCode, Settings2, Shield, SlidersHorizontal, Smartphone, Square } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import type { Endpoint, Health, Preferences, Snapshot, View } from "./model";
import { labels } from "./strings";
import { Button } from "./ui";
import { Connect, Overview } from "./connection";
import { Diagnostics, Setup } from "./setup";
import { Settings, Studio } from "./studio";

const items = [
  ["overview", LayoutGrid], ["connect", QrCode], ["studio", SlidersHorizontal], ["devices", Smartphone],
  ["settings", Settings2], ["diagnostics", Activity], ["setup", Cable],
] as const;

export function App() {
  const [data, setData] = useState<Snapshot>();
  const [view, go] = useState<View>("overview");
  const [endpoints, setEndpoints] = useState<Endpoint[]>([]);
  const [health, setHealth] = useState<Health>();
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const [phomicCode, setPhomicCode] = useState("");
  const ar = data?.preferences.language === "ar";
  const t = (en: string, arabic: string) => ar ? arabic : en;
  const l = (key: string) => labels[key]?.[ar ? 1 : 0] || key;
  const refresh = useCallback(async () => { setEndpoints(await invoke<Endpoint[]>("endpoints")); }, []);

  useEffect(() => {
    let alive = true;
    let requesting = false;
    let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      if (!alive || document.hidden || requesting) return;
      requesting = true;
      let delay = 1200;
      try {
        const state = await invoke<Snapshot>("snapshot");
        if (!alive) return;
        setData(state);
        delay = state.peer ? 220 : state.pairing ? 350 : 1200;
      } catch (error) {
        if (alive) setNotice(String(error));
      } finally {
        requesting = false;
        if (alive && !document.hidden) timer = setTimeout(poll, delay);
      }
    };
    const navigation = listen<View>("pocketmic:navigate", (event) => { go(event.payload); void refresh().catch(() => {}); });
    const messages = listen<string>("pocketmic:notice", (event) => setNotice(event.payload));
    const updateVisibility = () => {
      clearTimeout(timer);
      if (document.hidden) return;
      void poll();
      void refresh().catch((error) => { if (alive) setNotice(String(error)); });
    };
    document.addEventListener("visibilitychange", updateVisibility);
    updateVisibility();
    const timerDevices = setInterval(() => { if (!document.hidden) void refresh().catch(() => {}); }, 5000);
    return () => {
      alive = false;
      clearTimeout(timer);
      clearInterval(timerDevices);
      document.removeEventListener("visibilitychange", updateVisibility);
      void navigation.then((off) => off()).catch(() => {});
      void messages.then((off) => off()).catch(() => {});
    };
  }, [refresh]);
  useEffect(() => {
    document.documentElement.lang = ar ? "ar" : "en";
    document.documentElement.dir = ar ? "rtl" : "ltr";
  }, [ar]);

  const action = async <T,>(command: string, payload?: Record<string, unknown>, apply?: (data: T) => void) => {
    setBusy(true);
    setNotice("");
    try {
      const result = await invoke<T>(command, payload);
      apply?.(result);
      setData(await invoke<Snapshot>("snapshot"));
    } catch (error) { setNotice(String(error)); }
    finally { setBusy(false); }
  };
  const navigate = (next: View) => { go(next); setNotice(""); };
  const prefs = data?.preferences;
  const endpoint = endpoints.find((d) => d.cableHint && d.id === prefs?.recordingId && d.isCapture);
  const validEndpoint = Boolean(endpoint && endpoints.some((d) => d.cableHint && d.id === prefs?.playbackId && !d.isCapture));
  const state = data?.peer?.state && !["new", "waiting_for_phone"].includes(data.peer.state) ? data.peer.state : data?.headline || "idle";
  const live = data?.peer?.state === "connected";
  const reason = notice || data?.problem || (data?.audio?.issue ? l(data.audio.issue) : "");
  const begin = () => {
    navigate(validEndpoint ? "connect" : "setup");
    if (validEndpoint && data?.cloudConfigured) void action("create_pairing");
  };
  const save = (preferences: Preferences, done?: () => void) => { void action("save_preferences", { preferences }, done); };
  const healthCheck = () => { void action<Health>("cloud_health", undefined, setHealth); };

  return <div className="app-shell">
    <aside className="rail">
      <div className="logo"><img src="/brand.svg" width="37" height="37" alt="" /><div><b>PocketMic</b><small>{t("Wireless microphone", "ميكروفون لاسلكي")}</small></div></div>
      <nav aria-label="PocketMic">{items.map(([key, Icon]) =>
        <button type="button" onClick={() => navigate(key)} aria-current={view === key ? "page" : undefined} key={key}><Icon size={18} />{l(key)}</button>)}</nav>
      <div className="rail-foot"><Shield size={15} /> <span>{t("Desktop audio processing", "معالجة الصوت محليًا")}</span></div>
    </aside>
    <div className="workspace">
      <div className="top"><span>{l(view)}</span><span className={live ? "pill ok" : "pill"}><i />{l(state)}</span></div>
      <main>
        {reason && <div className="notice" role="status"><CircleAlert size={17} /><span>{reason}</span>{notice &&
          <button onClick={() => setNotice("")} aria-label={t("Dismiss message", "إغلاق الرسالة")}>×</button>}</div>}
        {view === "overview" && <Overview data={data} t={t} l={l} endpoint={endpoint} valid={validEndpoint}
          busy={busy} begin={begin} navigate={navigate} action={action} />}
        {view === "connect" && <>
          <section className="panel settings-panel">
            <h2>{t("Phomic for iPhone", "Phomic لهاتف iPhone")}</h2>
            <p>{t("Use the existing Phomic App Store app. Bluetooth and local Wi-Fi audio are unencrypted. USB uses Apple's local usbmux service. These modes work offline.", "استخدم تطبيق Phomic من App Store. صوت Bluetooth وWi-Fi المحلي غير مشفر. يستخدم USB خدمة Apple المحلية. تعمل هذه الأوضاع دون الإنترنت.")}</p>
            <div className="actions">{(["wifi", "bluetooth", "usb"] as const).map((mode) => <Button key={mode} disabled={busy || !validEndpoint} onClick={() => void action<string>("start_phomic", { mode }, setPhomicCode)}>{mode === "wifi" ? "Phomic Wi-Fi" : mode === "usb" ? "Phomic USB" : "Phomic Bluetooth LE"}</Button>)}</div>
            {data?.phomic && <>
              <p role="status">{data.phomic.mode} · {data.phomic.state}{data.phomic.phone ? ` · ${data.phomic.phone}` : ""} · {data.phomic.received} {t("frames received", "إطار مستلم")}</p>
              {data.phomic.mode === "usb" && <p>{t("Install Apple's free Apple Devices app on Windows and open it once. Connect a data-capable USB cable, unlock and trust this PC on your iPhone, then open USB in Phomic. PocketMic retries automatically. USB audio has no Phomic protocol encryption.", "ثبّت Apple Devices المجاني من Apple على Windows وافتحه مرة. وصّل كابل USB يدعم البيانات، وافتح قفل الآيفون ووثّق هذا الكمبيوتر، ثم افتح USB داخل Phomic. يعيد PocketMic المحاولة تلقائيًا. لا يضيف بروتوكول Phomic تشفيرًا لصوت USB.")}</p>}
              {data.phomic.error && <p role="alert">{data.phomic.error}</p>}
              {phomicCode && data.phomic.mode !== "usb" && <p>{t("Enter this pairing code in Phomic", "أدخل رمز الاقتران في Phomic")} <bdi>{phomicCode}</bdi></p>}
              <Button disabled={busy} onClick={() => void action("disconnect")}>{t("Stop Phomic", "إيقاف Phomic")}</Button>
            </>}
          </section>
          {!data?.phomic && <Connect data={data} t={t} state={l(state)} busy={busy} begin={begin} action={action} notice={setNotice} />}
        </>}
        {view === "studio" && <Studio data={data} busy={busy} t={t} l={l} save={save} />}
        {view === "settings" && prefs && <Settings prefs={prefs} busy={busy} t={t} save={save} />}
        {(view === "setup" || view === "devices") && <Setup data={data} view={view} endpoints={endpoints} valid={validEndpoint}
          busy={busy} t={t} action={action} begin={begin} check={healthCheck} health={health}
          refresh={() => { void refresh().catch((e) => setNotice(String(e))); }} />}
        {view === "diagnostics" && <Diagnostics data={data} health={health} busy={busy} t={t} check={healthCheck}
          exportReport={() => void action<string>("export_diagnostics", undefined, setNotice)} />}
      </main>
      <footer className="desktop-footer"><span><Shield size={15} />{data?.phomic ? t("Phomic audio · no protocol encryption", "صوت Phomic · دون تشفير البروتوكول") : t("Encrypted WebRTC audio", "صوت WebRTC مشفّر")}</span>
        <Button mode="stop" onClick={() => void action("emergency_stop")}><Square size={14} />{t("Emergency stop", "إيقاف طارئ")}</Button></footer>
    </div>
  </div>;
}
