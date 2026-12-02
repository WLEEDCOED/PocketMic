"use client";

import { ArrowDownToLine, ArrowUpRight } from "lucide-react";
import Link from "next/link";
import { useLanguage } from "./shell";

import { content, type ResourceKey } from '../lib/content';

export function Resource({ resource }: { resource: ResourceKey }) {
  const ar = useLanguage() === "ar";
  const i = ar ? 1 : 0;
  const page = content[resource];
  const download = process.env.NEXT_PUBLIC_DOWNLOAD_URL;
  const checksum = process.env.NEXT_PUBLIC_CHECKSUM_URL;
  const repo = process.env.NEXT_PUBLIC_REPOSITORY_URL;
  return <main className="article">
    <h1>{page.title[i]}</h1><p>{page.intro[i]}</p>
    {resource === "download" && (download ?
      <div className="actions"><a className="button primary" href={download}><ArrowDownToLine size={17} />{ar ? "تنزيل مثبّت Windows" : "Download Windows installer"}</a>
        {checksum && <a className="button secondary" href={checksum}>SHA-256</a>}</div>
      : <p role="status">{ar ? "لم يُنشر مثبّت لهذه البيئة بعد." : "A Windows installer has yet to be published for this environment."}</p>)}
    {page.sections.map(([heading, body]) => <section key={heading[0]}><h2>{heading[i]}</h2><p>{body[i]}</p></section>)}
    <div className="actions">
      {["download", "guide", "troubleshooting"].includes(resource) &&
        <a className="button secondary" href="https://vb-audio.com/Cable/" target="_blank" rel="noreferrer">VB-Audio VB-CABLE <ArrowUpRight size={16} /></a>}
      {resource === "guide" && <Link className="button primary" href="/connect">{ar ? "فتح صفحة الاتصال" : "Open phone connection"}</Link>}
      {resource === "download" && <Link className="button secondary" href="/guide">{ar ? "دليل الإعداد" : "Setup guide"}</Link>}
      {resource === "releases" && repo && <a className="button secondary" href={repo + "/releases"}>GitHub <ArrowUpRight size={16} /></a>}
    </div>
  </main>;
}
