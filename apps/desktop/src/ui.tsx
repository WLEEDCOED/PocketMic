import { AudioLines } from "lucide-react";
import type { ReactNode } from "react";
import type { Snapshot } from "./model";

export type Translate = (en: string, ar: string) => string;
export type Action = <T,>(command: string, payload?: Record<string, unknown>, apply?: (data: T) => void) => Promise<void>;
export function Button({ children, mode = "", onClick, disabled }: { children: ReactNode; mode?: string; onClick: () => void; disabled?: boolean }) {
  return <button type="button" className={"button " + mode} onClick={onClick} disabled={disabled}>{children}</button>;
}
export function format(n: number | null | undefined, unit = "", digits = 0) { return n == null ? "—" : n.toFixed(digits) + unit; }
export function metric(label: string, value: string) {
  return <div className="metric" key={label}><span>{label}</span><b dir="ltr">{value}</b></div>;
}
export function Header({ title, children }: { title: string; children: ReactNode }) {
  return <header className="section-header"><h1>{title}</h1><p>{children}</p></header>;
}
export function Waveform({ data, t }: { data?: Snapshot; t: Translate }) {
  const live = data?.peer?.state === "connected";
  return <section className="panel waveform">
    <div className="panel-heading"><div><AudioLines size={17} /><h2>{t("Live waveform", "موجة الصوت الحية")}</h2></div>
      <span className={live ? "pill ok" : "pill"}>{live ? (data?.preferences.audio.mute ? t("Muted", "مكتوم") : t("Live", "مباشر")) : t("No audio", "لا يوجد صوت")}</span></div>
    <div className="scope">
      <svg viewBox="0 0 600 120" preserveAspectRatio="none" aria-label={t("Audio waveform", "موجة الصوت")} role="img">
        <path d="M0 30H600M0 60H600M0 90H600M100 0V120M200 0V120M300 0V120M400 0V120M500 0V120" stroke="#20333d" strokeWidth="1" />
        <polyline points={data?.levels?.waveform.map((value, index) => (index * 600 / 47) + "," + (60 - value * 58)).join(" ") || "0,60 600,60"}
          stroke="#65e6ac" strokeWidth="2" vectorEffect="non-scaling-stroke" fill="none" />
      </svg>
    </div>
    <div className="meters">
      <label>{t("RMS", "متوسط")} <progress max="100" value={100 + (data?.levels?.rmsDb ?? -100)} /><bdi>{format(data?.levels?.rmsDb, " dBFS", 1)}</bdi></label>
      <label>{t("Peak", "الذروة")} <progress max="100" value={100 + (data?.levels?.peakDb ?? -100)} /><bdi>{format(data?.levels?.peakDb, " dBFS", 1)}</bdi></label>
    </div>
  </section>;
}
