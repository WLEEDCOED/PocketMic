"use client";

import Link from "next/link";
import { ArrowDownToLine, ArrowUpRight, AudioLines, Cable, LockKeyhole, Mic2, Monitor, QrCode, Radio, ShieldCheck, SlidersHorizontal, Smartphone } from "lucide-react";
import { useLanguage } from "./shell";
const steps = [
  [Monitor, "Install on Windows", "Install PocketMic and set up VB-CABLE in the desktop wizard.", "التثبيت على Windows", "ثبّت PocketMic وأعدّ VB-CABLE عبر معالج سطح المكتب."],
  [QrCode, "Scan and approve", "Scan the desktop QR code with your phone, then approve the request on your PC.", "المسح والموافقة", "امسح رمز QR من هاتفك، ثم وافق على الطلب من الكمبيوتر."],
  [Mic2, "Choose your microphone", "Start the microphone on your phone and select CABLE Output in your Windows app.", "اختيار الميكروفون", "شغّل الميكروفون على هاتفك واختر CABLE Output في تطبيق Windows."],
] as const;
const features = [
  [Radio, "WebRTC over Wi-Fi or mobile data", "Direct connections are preferred. A configured TURN relay can help on restrictive networks.", "WebRTC عبر Wi-Fi أو بيانات الجوال", "يُفضّل الاتصال المباشر. يمكن لخادم TURN المهيأ المساعدة مع الشبكات المقيّدة."],
  [SlidersHorizontal, "Audio controls on your PC", "Adjust gain, noise suppression, EQ, compression and more in Audio Studio.", "التحكم بالصوت على كمبيوترك", "اضبط الكسب وتقليل الضوضاء والمعادل والضغط في استوديو الصوت."],
  [ShieldCheck, "Pairing you approve", "Each new phone requires desktop approval and a separate tap before microphone capture begins.", "اقتران بموافقتك", "يتطلب كل هاتف جديد موافقة من الكمبيوتر ونقرة منفصلة قبل التقاط الصوت."],
] as const;

export function Landing() {
  const ar = useLanguage() === "ar";
  const t = (en: string, arabic: string) => ar ? arabic : en;
  return <main className="landing">
    <section className="hero layout">
      <div className="hero-copy">
        <span className="eyebrow"><AudioLines size={16} />{t("WIRELESS AUDIO FOR WINDOWS", "صوت لاسلكي لنظام Windows")}</span>
        <h1>{t("Your phone.", "هاتفك.")}<br /><em>{t("Your microphone.", "ميكروفونك.")}</em></h1>
        <p>{t("Use your iPhone or Android phone as a wireless microphone for Windows. Scan a code, approve the connection, and choose the virtual microphone in your app.", "استخدم هاتف iPhone أو Android كميكروفون لاسلكي لنظام Windows. امسح الرمز ووافق على الاتصال ثم اختر الميكروفون الافتراضي في تطبيقك.")}</p>
        <div className="actions"><Link className="button primary" href="/download"><ArrowDownToLine size={18} />{t("Download for Windows", "تنزيل لنظام Windows")}</Link>
          <Link className="button secondary" href="/guide">{t("Setup guide", "دليل الإعداد")}<ArrowUpRight size={16} /></Link></div>
        <div className="hero-platforms"><span>Windows 10 / 11 x64</span><span>iPhone Safari</span><span>Android Chrome</span></div>
      </div>
      <div className="signal-art" role="img" aria-label={t("A phone sends audio to a Windows computer", "هاتف يرسل الصوت إلى كمبيوتر Windows")}>
        <div className="art-orbit orbit-one" /><div className="art-orbit orbit-two" /><div className="art-orbit orbit-three" />
        <div className="art-phone"><Smartphone size={94} strokeWidth={1} /><Mic2 size={32} className="art-mic" /></div>
        <svg className="art-wave" viewBox="0 0 220 86" aria-hidden="true">
          <path d="M0 43h18l6-10 8 22 9-31 9 45 10-58 10 64 10-69 10 79 11-75 11 65 12-54 11 43 10-32 8 21 8-10h49" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
        <div className="art-monitor"><Monitor size={112} strokeWidth={1} /><AudioLines size={37} className="art-output" /></div>
        <span className="art-caption"><LockKeyhole size={14} />{t("Encrypted WebRTC audio", "صوت WebRTC مشفّر")}</span>
      </div>
    </section>
    <section className="layout section" aria-labelledby="works">
      <div className="section-title"><h2 id="works">{t("How it works", "طريقة العمل")}</h2><Link href="/guide">{t("Full setup guide", "دليل الإعداد الكامل")} <ArrowUpRight size={15} /></Link></div>
      <div className="cards">{steps.map(([Icon, en, enDescription, arabic, arDescription]) => <article className="feature" key={en}><Icon /><h3>{t(en, arabic)}</h3><p>{t(enDescription, arDescription)}</p></article>)}</div>
    </section>
    <section className="layout section" aria-labelledby="audio">
      <div className="section-title"><h2 id="audio">{t("Built for voice", "مصمم للصوت")}</h2></div>
      <div className="cards">{features.map(([Icon, en, enDescription, arabic, arDescription]) => <article className="feature" key={en}><Icon /><h3>{t(en, arabic)}</h3><p>{t(enDescription, arDescription)}</p></article>)}</div>
    </section>
    <section className="layout section faq" aria-labelledby="faq">
      <div className="section-title"><h2 id="faq">{t("Frequently asked questions", "الأسئلة الشائعة")}</h2></div>
      <details><summary>{t("Do both devices need the same Wi-Fi?", "هل يجب أن يكون الجهازان على شبكة Wi-Fi نفسها؟")}</summary><p>{t("No. Connections can work across networks and on mobile data. Some networks require a configured TURN relay.", "لا. يمكن الاتصال عبر شبكات مختلفة أو بيانات الجوال. تتطلب بعض الشبكات خادم TURN مهيأ.")}</p></details>
      <details><summary>{t("What do I select in Discord or OBS?", "ماذا أختار في Discord أو OBS؟")}</summary><p>{t("Choose the VB-CABLE recording endpoint, usually CABLE Output, as your microphone source.", "اختر نقطة تسجيل VB-CABLE، وعادةً تُسمى CABLE Output، كمصدر للميكروفون.")}</p></details>
      <details><summary>{t("Is audio saved in the cloud?", "هل يُحفظ الصوت في السحابة؟")}</summary><p>{t("The web service handles pairing and signaling. WebRTC encrypts media in transit, including traffic carried by a TURN relay. PocketMic does not create recordings.", "تتولى خدمة الويب الاقتران والإشارات. يشفّر WebRTC الوسائط أثناء النقل، بما في ذلك عبر TURN. لا ينشئ PocketMic تسجيلات.")}</p></details>
    </section>
    <div className="layout section last-call"><Cable /><p>{t("Set up your Windows virtual microphone", "إعداد ميكروفون Windows الافتراضي")}</p><Link className="button secondary" href="/guide">{t("Get started", "ابدأ الإعداد")}</Link></div>
  </main>;
}
