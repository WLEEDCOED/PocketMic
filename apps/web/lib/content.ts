export type ResourceKey = "download" | "guide" | "troubleshooting" | "privacy" | "security" | "releases";
type Pair = [string, string];
export const content: Record<ResourceKey, { title: Pair; intro: Pair; sections: [Pair, Pair][] }> = {
  download: {
    title: ["Download PocketMic", "تنزيل PocketMic"],
    intro: ["PocketMic Desktop is built for Windows 10 and Windows 11 x64. Mobile users connect through Safari or Chrome.",
      "يعمل PocketMic Desktop على Windows 10 وWindows 11 بمعمارية x64. يتصل مستخدمو الهواتف عبر Safari أو Chrome."],
    sections: [
      [["Requirements", "المتطلبات"], ["Microsoft Edge WebView2 Runtime and a compatible virtual audio cable. Install VB-CABLE separately from the official publisher.", "يلزم Microsoft Edge WebView2 Runtime وكابل صوت افتراضي متوافق. ثبّت VB-CABLE بشكل منفصل من الناشر الرسمي."]],
      [["Installer signature", "توقيع المثبّت"], ["Check the published SHA-256 checksum. Windows SmartScreen may warn about an unsigned installer. Follow your organization’s installation policy.", "تحقق من بصمة SHA-256 المنشورة. قد يظهر تحذير Windows SmartScreen للمثبّت غير الموقّع. اتبع سياسة التثبيت في مؤسستك."]],
    ],
  },
  guide: {
    title: ["Set up PocketMic", "إعداد PocketMic"],
    intro: ["Install the desktop app, verify the virtual audio path, and pair your phone.", "ثبّت تطبيق سطح المكتب وتحقق من مسار الصوت الافتراضي ثم أقرن هاتفك."],
    sections: [
      [["Install the virtual cable", "تثبيت الكابل الافتراضي"], ["Download VB-CABLE from VB-Audio and follow its instructions. The driver installer may require administrator access and a reboot. In PocketMic Setup, refresh endpoints, select the playback and recording sides of the same cable, and play the test tone.", "نزّل VB-CABLE من VB-Audio واتبع تعليماته. قد يتطلب المثبّت صلاحيات المسؤول وإعادة التشغيل. حدّث نقاط الصوت في معالج PocketMic واختر جانبي الكابل وشغّل نغمة الاختبار."]],
      [["Pair your phone", "اقتران الهاتف"], ["Open Connect Device on the PC. Scan the QR code or enter the manual code on the Connect page. Check the displayed phone name, approve from the desktop, then tap Start microphone and grant browser permission.", "افتح توصيل جهاز على الكمبيوتر. امسح رمز QR أو أدخل الرمز اليدوي في صفحة الاتصال. تحقق من اسم الهاتف ووافق من الكمبيوتر ثم اضغط تشغيل الميكروفون وامنح إذن المتصفح."]],
      [["Use it in a Windows app", "الاستخدام في تطبيق Windows"], ["In Discord, open Voice & Video and set Input Device to CABLE Output. In OBS, add Audio Input Capture and choose the same endpoint. You can also select it in Windows Sound settings and test it with Sound Recorder.", "في Discord افتح الصوت والفيديو واضبط جهاز الإدخال على CABLE Output. في OBS أضف التقاط إدخال الصوت واختر النقطة نفسها. يمكنك اختيارها أيضًا في إعدادات صوت Windows واختبارها بمسجل الصوت."]],
    ],
  },
  troubleshooting: {
    title: ["Troubleshooting", "استكشاف الأخطاء"],
    intro: ["Start with the stage where the connection stopped.", "ابدأ بالمرحلة التي توقف فيها الاتصال."],
    sections: [
      [["No virtual microphone", "الميكروفون الافتراضي مفقود"], ["Refresh audio endpoints after installing VB-CABLE. Check both sides of the cable in Windows Sound settings and run the tone test in PocketMic.", "حدّث نقاط الصوت بعد تثبيت VB-CABLE. تحقق من جانبي الكابل في إعدادات صوت Windows وشغّل اختبار النغمة في PocketMic."]],
      [["Pairing code expired", "انتهاء رمز الاقتران"], ["Generate a new code and approve the phone promptly. Check Cloud availability in desktop Diagnostics if creation fails.", "أنشئ رمزًا جديدًا ووافق على الهاتف بسرعة. تحقق من توفر الخدمة السحابية في تشخيصات سطح المكتب عند تعذّر الإنشاء."]],
      [["Phone microphone unavailable", "ميكروفون الهاتف غير متاح"], ["Open the HTTPS link in Safari or Chrome. Review site microphone permissions and keep the page visible with the screen unlocked. If capture stops, tap Start microphone again.", "افتح رابط HTTPS في Safari أو Chrome. راجع أذونات الميكروفون وأبق الصفحة ظاهرة والشاشة مفتوحة. إذا توقف الالتقاط فاضغط تشغيل الميكروفون مجددًا."]],
      [["Audio fails across networks", "تعذر الصوت عبر الشبكات"], ["Some networks require TURN. Ask the operator whether relay is configured. Compare a same-network test with a mobile-data test, and include sanitized diagnostics when reporting an issue.", "تتطلب بعض الشبكات TURN. تحقق من إعداد الخادم مع المشغّل. قارن اختبارًا على الشبكة نفسها بآخر عبر بيانات الجوال وأرفق التشخيصات المنقّحة عند الإبلاغ."]],
    ],
  },
  privacy: {
    title: ["Privacy", "الخصوصية"],
    intro: ["PocketMic uses anonymous identities and short-lived pairing sessions to connect your devices.", "يستخدم PocketMic هويات مجهولة وجلسات اقتران قصيرة لربط أجهزتك."],
    sections: [
      [["Microphone audio", "صوت الميكروفون"], ["Audio travels over encrypted WebRTC. With TURN enabled, a relay can carry encrypted media. Vercel API routes and Supabase signaling carry pairing and connection metadata. PocketMic does not create recordings, use voice AI APIs, or include analytics.", "ينتقل الصوت عبر WebRTC المشفّر. عند تفعيل TURN يمكن للخادم تمرير الوسائط المشفّرة. تنقل Vercel وSupabase بيانات الاقتران والاتصال. لا ينشئ PocketMic تسجيلات أو يستخدم خدمات ذكاء اصطناعي للصوت أو يضم تحليلات."]],
      [["Metadata and retention", "البيانات الوصفية والاحتفاظ"], ["The service stores anonymous IDs, device labels, session status and timestamps. Pairing credentials are stored as keyed hashes. Infrastructure providers process connection information, including network addresses. The deployed operator is responsible for provider log and cleanup settings.", "تخزن الخدمة المعرّفات المجهولة وأسماء الأجهزة وحالة الجلسة وأوقاتها. تُحفظ بيانات الاقتران كبصمات بمفتاح. يعالج المزوّدون معلومات الاتصال بما فيها عناوين الشبكة. يتحكم مشغّل الخدمة في إعدادات السجلات والتنظيف."]],
      [["Disconnect and clear local data", "قطع الاتصال ومسح البيانات المحلية"], ["Disconnect on either device to revoke the session. Remove the PocketMic entry in Windows Credential Manager and delete the PocketMic configuration folder to clear desktop data. Clear the site data to reset the browser’s language preference.", "اقطع الاتصال من أي جهاز لإلغاء الجلسة. احذف إدخال PocketMic من إدارة بيانات اعتماد Windows ومجلد إعدادات PocketMic لمسح البيانات المحلية. امسح بيانات الموقع لإعادة ضبط لغة المتصفح."]],
    ],
  },
  security: {
    title: ["Security", "الأمان"],
    intro: ["PocketMic combines desktop approval, private signaling, and encrypted media.", "يجمع PocketMic بين موافقة الكمبيوتر والإشارات الخاصة والوسائط المشفّرة."],
    sections: [
      [["Pairing and identity", "الاقتران والهوية"], ["QR credentials expire, are single-use and travel in the URL fragment. Manual codes are rate limited. Supabase anonymous authentication and explicit desktop approval control access to a private Realtime topic.", "تنتهي صلاحية رموز QR وتُستخدم مرة واحدة وتنتقل في جزء الرابط. تخضع الرموز اليدوية لحدود المحاولات. تتحكم مصادقة Supabase المجهولة وموافقة الكمبيوتر في الوصول إلى قناة الإشارات الخاصة."]],
      [["Trust model", "نموذج الثقة"], ["The desktop trusts the configured PocketMic website, Supabase project and signaling service for peer authentication. WebRTC protects the media in transit. Sessions are checked regularly and the desktop stops local audio immediately on Emergency stop.", "يثق الكمبيوتر بموقع PocketMic ومشروع Supabase وخدمة الإشارات المهيأة لمصادقة الطرف الآخر. يحمي WebRTC الوسائط أثناء النقل. تُفحص الجلسات دوريًا ويوقف إيقاف الطوارئ الصوت محليًا فورًا."]],
    ],
  },
  releases: {
    title: ["Releases", "الإصدارات"],
    intro: ["PocketMic 0.1.0 is the initial source release. Availability of Windows downloads depends on the deployment operator.", "PocketMic 0.1.0 هو الإصدار الأولي للمصدر. يحدد مشغّل الخدمة توفر تنزيل Windows."],
    sections: [[["Compatibility", "التوافق"], ["Use a desktop build configured for this web environment. Review the changelog, checksums and validation results for your release.", "استخدم تطبيق سطح المكتب المهيأ لبيئة الويب هذه. راجع سجل التغييرات والبصمات ونتائج التحقق للإصدار."]]],
  },
};
