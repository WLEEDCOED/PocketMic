import { useState } from "react";
import { natural, presets, type Dsp, type Preferences, type Snapshot, type Toggle } from "./model";
import { Button, format, Header, Waveform, type Translate } from "./ui";

const toggles: Toggle[] = ["denoise", "gate", "agc", "compressor", "limiter", "highPass", "eq"];
const profiles = ["ultra_low", "balanced", "high_quality", "unstable"] as const;
type Save = (preferences: Preferences, done?: () => void) => void;

export function Studio({ data, busy, t, l, save }: {
  data?: Snapshot; busy: boolean; t: Translate; l: (key: string) => string; save: Save;
}) {
  const [preset, setPreset] = useState("custom");
  const prefs = data?.preferences;
  const dsp = prefs?.audio;
  const update = (values: Partial<Dsp>) => {
    if (!prefs) return;
    save({ ...prefs, audio: { ...prefs.audio, ...values } }, () => setPreset("custom"));
  };
  const applyPreset = (name: string) => {
    if (!prefs || name === "custom") { setPreset("custom"); return; }
    save({ ...prefs, audio: { ...natural, ...presets[name], mute: prefs.audio.mute } }, () => setPreset(name));
  };
  return <>
    <Header title={t("Audio Studio", "استوديو الصوت")}>{t("Adjust the signal before it reaches the virtual microphone.", "اضبط الإشارة قبل وصولها إلى الميكروفون الافتراضي.")}</Header>
    <Waveform data={data} t={t} />
    {dsp && <section className="panel settings-panel">
      <div className="field-grid">
        <label>{t("Preset", "الإعداد المسبق")}<select value={preset} disabled={busy} onChange={(e) => applyPreset(e.target.value)}>
          {[...Object.keys(presets), "custom"].map((key) => <option value={key} key={key}>{l(key === "studio" ? "studioPreset" : key)}</option>)}</select></label>
        <label>{t("Connection profile", "وضع الاتصال")}<select value={dsp.profile} disabled={busy} onChange={(e) => update({ profile: e.target.value as Dsp["profile"] })}>
          {profiles.map((key) => <option key={key} value={key}>{l(key)}</option>)}</select></label>
      </div>
      <div className="field-grid">
        <Gain label={t("Input gain", "كسب الإدخال")} value={dsp.inputDb} max={24} save={(v) => update({ inputDb: v })} />
        <Gain label={t("Output gain", "كسب الإخراج")} value={dsp.outputDb} max={24} save={(v) => update({ outputDb: v })} />
      </div>
      <div className="switch-grid">{toggles.map((key) =>
        <label key={key}><input type="checkbox" disabled={busy} checked={dsp[key]} onChange={(e) => update({ [key]: e.target.checked })} />{l(key)}</label>)}</div>
      {dsp.eq && <div className="field-grid eq">{[t("Low", "منخفض"), t("Mid", "متوسط"), t("High", "مرتفع")].map((label, index) =>
        <Gain key={label} label={label} value={dsp.eqDb[index]} max={12} save={(v) => {
          const bands: Dsp["eqDb"] = [...dsp.eqDb]; bands[index] = v; update({ eqDb: bands });
        }} />)}</div>}
      <Button disabled={busy} onClick={() => applyPreset("natural")}>{t("Reset processing", "إعادة ضبط المعالجة")}</Button>
    </section>}
  </>;
}

export function Settings({ prefs, busy, t, save }: { prefs: Preferences; busy: boolean; t: Translate; save: Save }) {
  const [draft, setDraft] = useState<Preferences>();
  const editor = draft ?? prefs;
  return <>
    <Header title={t("Settings", "الإعدادات")}>{t("Set the desktop name, startup behavior, and network preferences.", "اضبط اسم الكمبيوتر وسلوك بدء التشغيل وخيارات الشبكة.")}</Header>
    <section className="panel settings-panel">
      <div className="field-grid">
        <label>{t("Computer name", "اسم الكمبيوتر")}<input value={editor.computerName} maxLength={36} onChange={(e) => setDraft({ ...editor, computerName: e.target.value })} /></label>
        <label>{t("Language", "اللغة")}<select value={editor.language} onChange={(e) => setDraft({ ...editor, language: e.target.value as Preferences["language"] })}>
          <option value="en">English</option><option value="ar">العربية</option></select></label>
        <label>{t("Global mute shortcut", "اختصار الكتم العام")}<input dir="ltr" value={editor.hotkey} onChange={(e) => setDraft({ ...editor, hotkey: e.target.value })} /></label>
      </div>
      <div className="switch-grid">
        {([["minimizeToTray", "Hide in tray on close", "الإخفاء في علبة النظام عند الإغلاق"], ["startMinimized", "Start minimized", "بدء التشغيل في علبة النظام"],
          ["startup", "Launch with Windows", "التشغيل مع Windows"], ["relayOnly", "Relay-only diagnostics", "تشخيص الاتصال عبر الوسيط فقط"]] as const).map(([key, en, ar]) =>
          <label key={key}><input type="checkbox" checked={editor[key]} onChange={(e) => setDraft({ ...editor, [key]: e.target.checked })} />{t(en, ar)}</label>)}
      </div>
      <div className="actions"><Button mode="primary" disabled={!draft || busy} onClick={() => save({ ...editor, audio: prefs.audio }, () => setDraft(undefined))}>{t("Save settings", "حفظ الإعدادات")}</Button>
        <Button disabled={!draft || busy} onClick={() => setDraft(undefined)}>{t("Discard changes", "تجاهل التغييرات")}</Button></div>
    </section>
    <section className="panel settings-panel"><h2>{t("About PocketMic", "حول PocketMic")}</h2><p>PocketMic 0.1.0 · Windows x64</p>
      <p>{t("Audio is processed locally. Disconnect to revoke the current session.", "يُعالج الصوت محليًا. اقطع الاتصال لإلغاء الجلسة الحالية.")}</p></section>
  </>;
}

function Gain({ label, value, max, save }: { label: string; value: number; max: number; save: (value: number) => void }) {
  const [draft, setDraft] = useState<number>();
  const current = draft ?? value;
  const commit = () => { if (draft !== undefined) { save(draft); setDraft(undefined); } };
  return <label className="gain"><span>{label}<output dir="ltr">{format(current, " dB", 1)}</output></span>
    <input type="range" min={-max} max={max} step="0.5" value={current} onChange={(e) => setDraft(e.target.valueAsNumber)}
      onPointerUp={commit} onKeyUp={commit} onBlur={commit} /></label>;
}
