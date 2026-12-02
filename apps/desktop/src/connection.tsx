import { Cable, Clipboard, Mic, MicOff, QrCode, Smartphone, Unplug } from "lucide-react";
import type { Endpoint, Snapshot, View } from "./model";
import { Button, format, Header, metric, Waveform, type Action, type Translate } from "./ui";

type Common = { data?: Snapshot; t: Translate; busy: boolean; begin: () => void; action: Action };
export function Overview({ data, t, l, endpoint, valid, busy, begin, action, navigate }: Common & {
  l: (key: string) => string; endpoint?: Endpoint; valid: boolean; navigate: (view: View) => void;
}) {
  const pairing = data?.pairing;
  const live = data?.peer?.state === "connected";
  const n = data?.audio?.network;
  return <>
    <Header title={t("Your microphone", "ميكروفونك")}>{t("Manage the phone feeding your Windows virtual microphone.", "أدر الهاتف المتصل بميكروفون Windows الافتراضي.")}</Header>
    <section className="panel connection">
      <div className="connection-icon">{live ? <Mic size={25} /> : <Smartphone size={25} />}</div>
      <div className="connection-copy"><h2><bdi>{pairing?.session.phoneName || t("Phone connection", "اتصال الهاتف")}</bdi></h2>
        <p>{endpoint?.name || t("Set up a virtual microphone to connect", "أعدّ ميكروفونًا افتراضيًا للاتصال")}</p></div>
      <Button mode="primary" onClick={() => pairing ? navigate("connect") : begin()} disabled={busy}><QrCode size={16} />
        {pairing || valid ? t("Connect device", "توصيل جهاز") : t("Set up microphone", "إعداد الميكروفون")}</Button>
    </section>
    <Waveform data={data} t={t} />
    <div className="panel metric-grid">
      {metric(t("Route", "المسار"), data?.peer?.route ? l(data.peer.route) : "—")}
      {metric(t("Network RTT", "زمن الشبكة"), format(data?.peer?.rttMs, " ms", 1))}
      {metric(t("RTP jitter", "تذبذب RTP"), format(n?.jitterMs, " ms", 1))}
      {metric(t("Lost RTP packets", "حزم RTP المفقودة"), format(n?.lost))}
      {metric(t("Audio bitrate", "معدل بت الصوت"), format(n ? n.bitrate / 1000 : undefined, " kbps", 1))}
      {metric(t("Output sample rate", "معدل عينات الإخراج"), format(data?.audio?.sampleRate, " Hz"))}
      {metric(t("Connected duration", "مدة الاتصال"), format(data?.activeSeconds, " s"))}
      {metric(t("Buffer underruns", "نقص المخزن"), format(n?.underruns))}
    </div>
    <div className="actions">
      <Button onClick={() => void action("toggle_mute")} disabled={busy}><MicOff size={16} />{data?.preferences.audio.mute ? t("Unmute", "إلغاء الكتم") : t("Mute", "كتم")}</Button>
      <Button onClick={() => navigate("setup")}><Cable size={16} />{t("Test virtual microphone", "اختبار الميكروفون الافتراضي")}</Button>
      <Button disabled={!pairing || busy} onClick={() => void action("disconnect")}><Unplug size={16} />{t("Disconnect", "قطع الاتصال")}</Button>
    </div>
  </>;
}

export function Connect({ data, t, state, busy, begin, action, notice }: Common & { state: string; notice: (text: string) => void }) {
  const pairing = data?.pairing;
  const pending = pairing?.session.state === "pending";
  const expires = pairing ? Math.max(0, Math.ceil((Date.parse(pairing.session.expiresAt) - Date.now()) / 1000)) : 0;
  const copy = async () => {
    if (!pairing?.link) return;
    try { await navigator.clipboard.writeText(pairing.link); notice(t("Pairing link copied.", "نُسخ رابط الاقتران.")); }
    catch { notice(t("Select the pairing link and press Ctrl+C.", "حدد رابط الاقتران واضغط Ctrl+C.")); }
  };
  return <>
    <Header title={t("Connect device", "توصيل جهاز")}>{t("Connect a phone with a QR code or an eight-character code.", "صِل الهاتف عبر رمز QR أو رمز مكون من ثمانية أحرف.")}</Header>
    {!data?.cloudConfigured && <p className="hint">{t("This build needs the PocketMic cloud configuration to create a pairing code.", "يتطلب هذا الإصدار إعداد خدمة PocketMic السحابية لإنشاء رمز الاقتران.")}</p>}
    <section className="panel pair-panel">
      {pairing?.qrSvg ? <div className="qr"><img alt={t("Pairing QR code", "رمز QR للاقتران")}
        src={"data:image/svg+xml;charset=utf-8," + encodeURIComponent(pairing.qrSvg)} /></div>
        : <div className="qr-empty">{pending ? <Smartphone size={43} /> : <QrCode size={43} />}</div>}
      <div className="pair-info">
        <h2>{pending ? t("Approve this phone?", "هل توافق على هذا الهاتف؟") : state}</h2>
        {pairing?.session.phoneName && <p><bdi>{pairing.session.phoneName}</bdi></p>}
        {pairing?.code && <>
          <p>{t("Scan the QR code or enter this code on the phone connection page.", "امسح رمز QR أو أدخل الرمز في صفحة اتصال الهاتف.")}</p>
          <output dir="ltr" className="pair-code">{pairing.code}</output>
          <p>{t("Expires in", "ينتهي خلال")} <bdi>{Math.floor(expires / 60)}:{String(expires % 60).padStart(2, "0")}</bdi></p>
        </>}
        {pairing?.session.state === "approved" && !data?.peer?.route &&
          <p>{t("Tap Start microphone on your phone and allow browser access.", "اضغط تشغيل الميكروفون على هاتفك وامنح المتصفح الإذن.")}</p>}
        {pending ? <div className="actions">
          <Button mode="primary" onClick={() => void action("decide", { approve: true })} disabled={busy}>{t("Approve", "موافقة")}</Button>
          <Button onClick={() => void action("decide", { approve: false })} disabled={busy}>{t("Reject", "رفض")}</Button>
        </div> : <div className="actions">
          <Button mode="primary" onClick={begin} disabled={busy || !data?.cloudConfigured}><QrCode size={16} />
            {pairing ? t("Generate new code", "إنشاء رمز جديد") : t("Generate pairing code", "إنشاء رمز اقتران")}</Button>
          {pairing?.link && <Button onClick={() => void copy()}><Clipboard size={16} />{t("Copy link", "نسخ الرابط")}</Button>}
        </div>}
        {pairing?.link && <input dir="ltr" aria-label={t("Pairing link", "رابط الاقتران")} value={pairing.link} readOnly onFocus={(e) => e.target.select()} />}
      </div>
    </section>
    {pairing && <Button disabled={busy} onClick={() => void action("disconnect")}><Unplug size={16} />{t("Disconnect and revoke", "قطع الاتصال والإلغاء")}</Button>}
  </>;
}
