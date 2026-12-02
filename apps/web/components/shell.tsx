"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { createContext, useContext, useEffect, useState } from "react";
import { Languages } from "lucide-react";

type Locale = "en" | "ar";
const Language = createContext<Locale>("en");
export const useLanguage = () => useContext(Language);

const links = [
  ["/guide", "Setup guide", "دليل الإعداد"],
  ["/download", "Download", "التنزيل"],
  ["/connect", "Connect", "اتصال"],
] as const;
const foot = [
  ["/troubleshooting", "Troubleshooting", "استكشاف الأخطاء"],
  ["/privacy", "Privacy", "الخصوصية"],
  ["/security", "Security", "الأمان"],
  ["/releases", "Releases", "الإصدارات"],
] as const;

export function Shell({ children }: { children: React.ReactNode }) {
  const [language, set] = useState<Locale>("en");
  const pathname = usePathname();
  const mobile = pathname === "/connect";
  useEffect(() => {
    const update = () => {
      const saved = localStorage.getItem("pocketmic-language");
      set(saved === "ar" || (!saved && navigator.language.startsWith("ar")) ? "ar" : "en");
    };
    const timer = setTimeout(update, 0);
    return () => clearTimeout(timer);
  }, []);
  useEffect(() => {
    document.documentElement.lang = language;
    document.documentElement.dir = language === "ar" ? "rtl" : "ltr";
  }, [language]);
  const label = (en: string, ar: string) => language === "ar" ? ar : en;
  return <Language.Provider value={language}>
    <header className="site-header"><div className="header-inner">
      <Link href="/" className="brand" aria-label="PocketMic"><Brand /><b>PocketMic</b></Link>
      {!mobile && <nav aria-label={label("Main", "الرئيسية")}>{links.map(([path, en, ar]) =>
        <Link key={path} href={path} aria-current={pathname === path ? "page" : undefined}>{label(en, ar)}</Link>)}</nav>}
      <button className="language" onClick={() => {
        const next = language === "en" ? "ar" : "en";
        localStorage.setItem("pocketmic-language", next);
        set(next);
      }}><Languages size={17} />{label("العربية", "English")}</button>
    </div></header>
    {children}
    {!mobile && <footer className="website-footer"><div className="footer-inner">
      <Link href="/" className="brand"><Brand /><b>PocketMic</b></Link>
      <nav aria-label={label("Resources", "الموارد")}>
        {foot.map(([path, en, ar]) => <Link key={path} href={path}>{label(en, ar)}</Link>)}
        {process.env.NEXT_PUBLIC_REPOSITORY_URL && <a href={process.env.NEXT_PUBLIC_REPOSITORY_URL}>GitHub</a>}
      </nav>
    </div></footer>}
  </Language.Provider>;
}

export function Brand() {
  return <svg viewBox="0 0 64 64" fill="none" aria-hidden="true" className="brand-mark">
    <rect width="64" height="64" rx="15" fill="#102920"/>
    <rect x="20.5" y="10" width="25" height="44" rx="7" stroke="#63e5ac" strokeWidth="2.6"/>
    <rect x="29.5" y="20" width="7" height="14" rx="3.5" fill="#63e5ac"/>
    <path d="M26 30v2a7 7 0 0014 0v-2m-7 9v5m-4 0h8M16 25a11 11 0 000 12m-5-15a16 16 0 000 18m39-15a11 11 0 010 12m5-15a16 16 0 010 18" stroke="#63e5ac" strokeWidth="2" strokeLinecap="round"/>
  </svg>;
}
