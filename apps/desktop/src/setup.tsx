import { AudioLines, Cable, ChevronRight, CircleCheck, Gauge, Radio, Unplug } from "lucide-react";
import { useState } from "react";
import type { Endpoint, Health, Snapshot, Test } from "./model";
import { Button, format, Header, metric, type Action, type Translate } from "./ui";

type Common = { data?: Snapshot; busy: boolean; health?: Health; t: Translate; check: () => void };
export function Setup({ data, view, endpoints, valid, busy, t, action, begin, check, health, refresh }: Common & {
  view: "setup" | "devices"; endpoints: Endpoint[]; valid: boolean; action: Action; begin: () => void; refresh: () => void;
}) {
  const [selectedOutput, setOutput] = useState<string>();
  const [selectedInput, setInput] = useState<string>();
  const [test, setTest] = useState<Test>();
  const cables = endpoints.filter((d) => d.cableHint);
  const selected = (capture: boolean, preferred?: string | null) => {
    if (preferred === "") return "";
    return cables.find((d) => d.isCapture === capture && d.id === preferred)?.id
      ?? cables.find((d) => d.isCapture === capture)?.id ?? "";
  };
  const output = selected(false, selectedOutput ?? data?.preferences.playbackId);
  const input = selected(true, selectedInput ?? data?.preferences.recordingId);
  const pairing = data?.pairing;
  const options = (capture: boolean) => <>
    <option value="">{t("Choose endpoint", "اختر نقطة الصوت")}</option>
    {cables.filter((d) => d.isCapture === capture).map((d) => <option key={d.id} value={d.id}>{d.name}</option>)}
  </>;
  return <>
    <Header title={view === "setup" ? t("Virtual microphone setup", "إعداد الميكروفون الافتراضي") : t("Devices", "الأجهزة")}>
      {view === "setup" ? t("Verify that Windows can record a signal from your virtual audio cable.", "تحقق من أن Windows يسجل الإشارة من الكابل الافتراضي.") :
        t("Review the paired phone and Windows virtual audio endpoints.", "راجع الهاتف المقترن ونقاط الصوت الافتراضية في Windows.")}
    </Header>
    {view === "devices" && <section className="panel settings-panel"><h2>{t("Phone", "الهاتف")}</h2>
      <p><bdi>{pairing?.session.phoneName || t("No phone paired", "لا يوجد هاتف مقترن")}</bdi></p>
      {pairing && <Button disabled={busy} onClick={() => void action("disconnect")}><Unplug size={16} />{t("Revoke session", "إلغاء الجلسة")}</Button>}
    </section>}
    <section className="panel settings-panel">
      <div className="panel-heading"><div><Cable size={18} /><h2>{t("Virtual audio cable", "كابل الصوت الافتراضي")}</h2></div>
        <span className={valid ? "pill ok" : "pill"}>{valid ? t("Verified", "تم التحقق") : t("Setup required", "يلزم الإعداد")}</span></div>
      <p>{t("Install VB-CABLE from VB-Audio. The driver may require administrator permission and a reboot. Choose the playback and recording sides of the same cable.", "ثبّت VB-CABLE من VB-Audio. قد يلزم إذن المسؤول وإعادة التشغيل. اختر جانبي التشغيل والتسجيل للكابل نفسه.")}</p>
      {(!cables.some((d) => d.isCapture) || !cables.some((d) => !d.isCapture)) && <p role="status">
        {t("Windows has not detected both VB-CABLE endpoints. Reboot after installing the driver, then refresh endpoints.", "لم يكتشف Windows نقطتي VB-CABLE. أعد التشغيل بعد تثبيت برنامج التشغيل ثم حدّث نقاط الصوت.")}
      </p>}
      <div className="actions"><Button onClick={() => void action("open_help")}>{t("Open VB-Audio download", "فتح تنزيل VB-Audio")}</Button>
        <Button onClick={refresh}>{t("Refresh endpoints", "تحديث نقاط الصوت")}</Button></div>
      <div className="field-grid">
        <label>{t("Playback endpoint", "نقطة التشغيل")}<select value={output} onChange={(e) => { setOutput(e.target.value); setTest(undefined); }}>{options(false)}</select></label>
        <label>{t("Recording endpoint", "نقطة التسجيل")}<select value={input} onChange={(e) => { setInput(e.target.value); setTest(undefined); }}>{options(true)}</select></label>
      </div>
      <Button mode="primary" disabled={!output || !input || busy || Boolean(pairing)} onClick={() => {
        setTest(undefined); void action<Test>("test_cable", { playbackId: output, recordingId: input }, setTest);
      }}><AudioLines size={17} />{t("Run 440 Hz cable test", "اختبار الكابل بتردد 440 هرتز")}</Button>
      {test && <p className="test-ok"><CircleCheck size={17} />{t("Signal detected at the recording endpoint.", "تم اكتشاف الإشارة في نقطة التسجيل.")}
        <bdi>{format(test.peakDb, " dBFS", 1)}</bdi></p>}
      {valid && <p>{t("Select the verified recording endpoint in Windows Sound Recorder, Discord, or OBS.", "اختر نقطة التسجيل التي تم التحقق منها في مسجل صوت Windows أو Discord أو OBS.")}</p>}
    </section>
    {view === "setup" && <section className="panel settings-panel"><h2>{t("Pair and test in Windows", "الاقتران والاختبار في Windows")}</h2>
      <p>{t("Check the cloud, scan a code, and record a short sample in Sound Recorder.", "تحقق من السحابة وامسح الرمز ثم سجل عينة قصيرة في مسجل الصوت.")}</p>
      <div className="actions"><Button disabled={busy || !data?.cloudConfigured} onClick={check}>{t("Check cloud", "فحص السحابة")}</Button>
        <Button mode="primary" disabled={!valid || !data?.cloudConfigured || busy} onClick={begin}>{t("Connect device", "توصيل جهاز")} <ChevronRight size={16} /></Button></div>
      {health && <p>{health.ready ? t("Pairing database is ready.", "قاعدة بيانات الاقتران جاهزة.")
        : health.configured ? t("The pairing database is unavailable.", "قاعدة بيانات الاقتران غير متاحة.")
          : t("Cloud configuration incomplete.", "إعداد السحابة غير مكتمل.")}</p>}
    </section>}
  </>;
}
export function Diagnostics({ data, health, busy, t, check, exportReport }: Common & { exportReport: () => void }) {
  const n = data?.audio?.network;
  return <>
    <Header title={t("Diagnostics", "التشخيصات")}>{t("Inspect the active connection and export measurements.", "افحص الاتصال النشط وصدّر القياسات.")}</Header>
    <section className="panel settings-panel">
      <div className="panel-heading"><div><Radio size={18} /><h2>{t("Cloud and WebRTC", "السحابة وWebRTC")}</h2></div></div>
      <div className="metric-grid">
        {metric(t("Pairing database", "قاعدة بيانات الاقتران"), health ? health.ready ? t("Ready", "جاهزة") : t("Unavailable", "غير متاحة") : "—")}
        {metric(t("TURN provider", "مزوّد TURN"), health ? health.turnConfigured ? t("Configured", "مهيأ") : t("Disabled", "معطّل") : "—")}
        {metric(t("ICE state", "حالة ICE"), data?.peer?.iceState || "—")}
        {metric(t("RTP received", "حزم RTP المستلمة"), format(n?.received))}
      </div>
      <Button disabled={busy || !data?.cloudConfigured} onClick={check}>{t("Check cloud", "فحص السحابة")}</Button>
    </section>
    <section className="panel settings-panel">
      <div className="panel-heading"><div><Gauge size={18} /><h2>{t("Audio pipeline", "مسار الصوت")}</h2></div></div>
      <div className="metric-grid">
        {metric(t("Jitter target", "مخزن التذبذب المستهدف"), format(n?.bufferMs, " ms"))}
        {metric(t("Decode time", "وقت فك الترميز"), format(n?.decodeUs, " μs"))}
        {metric(t("DSP time", "وقت المعالجة"), format(n?.dspUs, " μs"))}
        {metric(t("Buffer overruns", "تجاوز المخزن"), format(n?.overruns))}
        {metric(t("Clipped samples", "عينات متجاوزة للحد"), format(data?.levels?.clips))}
      </div>
      <Button disabled={busy} onClick={exportReport}>{t("Export sanitized report", "تصدير تقرير منقّح")}</Button>
    </section>
  </>;
}
