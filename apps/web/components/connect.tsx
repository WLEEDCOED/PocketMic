"use client";

import { AudioLines, ChevronLeft, CircleAlert, LockKeyhole, Mic2, MicOff, Monitor, Unplug, Wifi } from "lucide-react";
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { pairingCode, pairingToken } from "@pocketmic/protocol";
import { initialStatus, Phone, type PhoneStatus } from "../lib/phone";
import { useLanguage } from "./shell";

const labels = {
  idle: ["Connect your phone", "اتصل بهاتفك"],
  pairing: ["Checking pairing code", "جارٍ التحقق من رمز الاقتران"],
  pending: ["Waiting for approval", "بانتظار الموافقة"],
  ready: ["Ready to use the microphone", "الميكروفون جاهز للاستخدام"],
  asking: ["Allow microphone access", "اسمح بالوصول إلى الميكروفون"],
  connecting: ["Connecting audio", "جارٍ توصيل الصوت"],
  live: ["Microphone is live", "الميكروفون نشط"],
  recovering: ["Reconnecting", "جارٍ إعادة الاتصال"],
  ended: ["Session ended", "انتهت الجلسة"],
} as const;

const errors: Record<string, [string, string]> = {
  invalid_pairing: ["This code is invalid, expired, or has already been used.", "الرمز غير صالح أو انتهت صلاحيته أو سبق استخدامه."],
  permission_denied: ["Microphone access was denied. Allow it in your browser’s site permissions, then start again.", "تم رفض الوصول إلى الميكروفون. اسمح به في أذونات الموقع ثم حاول من جديد."],
  microphone_unavailable: ["The browser could not access a microphone. Close apps using it and try again.", "تعذّر الوصول إلى الميكروفون. أغلق التطبيقات التي تستخدمه وحاول مجددًا."],
  capture_ended: ["The browser stopped microphone capture. Tap Start microphone to resume.", "أوقف المتصفح التقاط الصوت. اضغط تشغيل الميكروفون للمتابعة."],
  unsupported: ["Open this page in iPhone Safari or Android Chrome.", "افتح الصفحة في Safari على iPhone أو Chrome على Android."],
  insecure: ["Use the HTTPS pairing link from PocketMic Desktop.", "استخدم رابط الاقتران الآمن من PocketMic Desktop."],
  rejected: ["The desktop rejected this pairing request.", "رفض الكمبيوتر طلب الاقتران."],
  revoked: ["The session was disconnected.", "تم فصل الجلسة."],
  expired: ["This session expired. Generate a new code on the desktop.", "انتهت الجلسة. أنشئ رمزًا جديدًا من الكمبيوتر."],
  desktop_unavailable: ["Check that PocketMic is open on the desktop and both devices can reach the internet.", "تأكد من تشغيل PocketMic على الكمبيوتر واتصال الجهازين بالإنترنت."],
  session_unavailable: ["Create a new pairing session on the desktop.", "أنشئ جلسة اقتران جديدة على الكمبيوتر."],
  rate_limited: ["Too many requests. Wait a few minutes and try again.", "طلبات كثيرة. انتظر بضع دقائق وحاول مجددًا."],
  auth_failed: ["The pairing service could not sign in this browser.", "تعذّر تسجيل دخول هذا المتصفح إلى خدمة الاقتران."],
  service_unavailable: ["The pairing service is unavailable.", "خدمة الاقتران غير متاحة."],
  webrtc_failed: ["Audio could not connect. Try again or ask the operator whether TURN relay is available.", "تعذر اتصال الصوت. حاول مجددًا أو اسأل المشغّل عن توفر خادم TURN."],
  relay_unavailable: ["A TURN relay is required for this session and is unavailable.", "تتطلب هذه الجلسة خادم TURN وهو غير متاح."],
  signaling: ["The private signaling channel could not connect.", "تعذّر الاتصال بقناة الإشارات الخاصة."],
};

export function Connect() {
  const ar = useLanguage() === "ar";
  const t = (en: string, arabic: string) => ar ? arabic : en;
  const [status, setStatus] = useState<PhoneStatus>(initialStatus);
  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const [processing, setProcessing] = useState(false);
  const [wake, setWake] = useState(false);
  const phone = useRef<Phone | null>(null);
  const qr = useRef<string | null>(null);
  useEffect(() => {
    const client = new Phone(setStatus);
    phone.current = client;
    if (location.hash) {
      qr.current = new URLSearchParams(location.hash.slice(1)).get("qr");
      history.replaceState(history.state, "", location.pathname);
    }
    const timer = setTimeout(() => {
      if (qr.current && pairingToken.test(qr.current)) {
        const token = qr.current;
        qr.current = null;
        void client.pair(token, /iPhone/i.test(navigator.userAgent) ? "iPhone" : /Android/i.test(navigator.userAgent) ? "Android" : "Phone");
      }
    }, 0);
    const hide = () => client.stop();
    addEventListener("pagehide", hide);
    return () => { clearTimeout(timer); removeEventListener("pagehide", hide); client.dispose(); };
  }, []);
  const [heading, headingAr] = labels[status.state];
  const canPair = status.state === "idle" || status.state === "ended" || status.state === "pairing";
  const live = status.state === "live";
  const engaged = ["asking", "connecting", "live", "recovering"].includes(status.state);
  const severity = status.error && (errors[status.error] || ["Something interrupted the connection. Try again.", "انقطع الاتصال. حاول مجددًا."]);
  return <main className="phone-shell">
    <section className="connect-card">
      <div className={"mobile-mic" + (live ? " active" : "")}>{status.muted ? <MicOff size={33} /> : <Mic2 size={33} />}</div>
      <h1 aria-live="polite">{t(heading, headingAr)}</h1>
      <p>{canPair ? t("Enter the eight-character code shown in PocketMic Desktop.", "أدخل الرمز المكون من ثمانية أحرف الظاهر في PocketMic Desktop.")
        : status.state === "pending" ? t("Approve the request from PocketMic Desktop.", "وافق على الطلب من PocketMic Desktop.")
        : t("Your audio is sent to the selected Windows virtual microphone.", "يُرسل صوتك إلى ميكروفون Windows الافتراضي المحدد.")}</p>
      {!canPair && status.session && <div className="computer"><Monitor size={19} /><bdi>{status.session.desktopName}</bdi></div>}
      {severity && <div role="alert" className="error"><CircleAlert size={18} />{severity[ar ? 1 : 0]}</div>}
      {canPair && <form onSubmit={(event) => {
        event.preventDefault();
        if (pairingCode.test(code)) void phone.current?.pair(code, name.trim() || t("Phone", "هاتف"));
      }}>
        <label htmlFor="pair-code">{t("Pairing code", "رمز الاقتران")}</label>
        <input id="pair-code" value={code} onChange={(e) => setCode(e.target.value.toUpperCase().replace(/[^2-9A-HJ-NP-Z]/g, "").slice(0, 8))}
          autoComplete="off" autoCapitalize="characters" spellCheck={false} dir="ltr" placeholder="ABCD289J" required />
        <label htmlFor="phone-name">{t("Device name (optional)", "اسم الجهاز (اختياري)")}</label>
        <input id="phone-name" value={name} onChange={(e) => setName(e.target.value)} maxLength={36} placeholder={t("Phone", "هاتف")} />
        <button className="button primary" disabled={!pairingCode.test(code) || status.state === "pairing"}>{t("Send pairing request", "إرسال طلب الاقتران")}</button>
      </form>}
      {status.state === "ready" && <div className="phone-actions">
        <button className="button primary" onClick={() => { void phone.current?.start(processing, wake); }}><Mic2 size={19} />{t(status.error ? "Try microphone again" : "Start microphone", status.error ? "جرّب الميكروفون مجددًا" : "تشغيل الميكروفون")}</button>
        <details><summary>{t("Microphone options", "خيارات الميكروفون")}</summary>
          <label className="check"><input type="checkbox" checked={processing} onChange={(e) => setProcessing(e.target.checked)} />{t("Browser noise suppression and gain", "تقليل الضوضاء والكسب في المتصفح")}</label>
          {typeof navigator !== "undefined" && "wakeLock" in navigator && <label className="check"><input type="checkbox" checked={wake} onChange={(e) => setWake(e.target.checked)} />{t("Keep screen awake while streaming", "إبقاء الشاشة نشطة أثناء البث")}</label>}
        </details>
      </div>}
      {engaged && <div className="phone-actions">
        <label className="signal-meter"><AudioLines size={17} />{t("Microphone level", "مستوى الميكروفون")}
          <progress value={Math.min(1, status.level * 3)} max={1} />
        </label>
        {status.route && <div className="route"><Wifi size={17} />{status.route === "direct" ? t("Direct", "مباشر") : t("Relayed", "عبر خادم وسيط")}
          {status.rttMs !== undefined && <bdi>{Math.round(status.rttMs)} ms RTT</bdi>}</div>}
        <div className="phone-buttons"><button className="button secondary" disabled={!live} onClick={() => phone.current?.mute()}>
          <MicOff size={17} />{status.muted ? t("Unmute", "إلغاء الكتم") : t("Mute", "كتم")}</button>
          <button className="button danger" onClick={() => phone.current?.stop()}>{t("Stop microphone", "إيقاف الميكروفون")}</button></div>
      </div>}
      {!canPair && <button className="disconnect" onClick={() => { void phone.current?.disconnect(); }}><Unplug size={16} />{t("Disconnect", "قطع الاتصال")}</button>}
    </section>
    <aside className="connect-note"><LockKeyhole size={16} /><span>{t("Keep this tab open while streaming. Locking the screen or switching apps can stop capture.", "أبقِ علامة التبويب مفتوحة أثناء البث. قد يتوقف التقاط الصوت عند قفل الشاشة أو تبديل التطبيقات.")}</span></aside>
    <Link className="phone-help" href="/troubleshooting"><ChevronLeft size={16} />{t("Connection help", "المساعدة في الاتصال")}</Link>
  </main>;
}
