# PocketMic 0.1.0 RC1

Use your iPhone as a Windows microphone over USB with the existing Phomic App Store app, or pair an iPhone/Android browser over WebRTC. PocketMic keeps audio processing in Rust and routes it through VB-CABLE.

**This is an unsigned release candidate, not a production-readiness claim.**

## Downloads

- **Windows setup:** `PocketMic_0.1.0_x64-setup.exe` — recommended installer.
- **Windows MSI:** `PocketMic_0.1.0_x64_en-US.msi`.
- **Standalone:** `PocketMic.exe`.
- **Verify:** `SHA256SUMS.txt`.
- **Required upstream notice:** `PHOMIC-LICENSE.txt`.

Packages target Windows x64. Install WebView2, VB-CABLE, and, for USB, Apple's free Apple Devices app separately. Windows may show an unfamiliar-app warning because these binaries are unsigned.

## Start with USB

1. Install VB-CABLE from [VB-Audio](https://vb-audio.com/Cable/) and run PocketMic's 440 Hz cable test using **CABLE Input → CABLE Output**.
2. Install/open [Apple Devices](https://apps.microsoft.com/detail/9NP83LWLPZ9K), attach the unlocked iPhone with a data cable, and trust your own PC when prompted.
3. Open the **USB** tab in [Phomic on iPhone](https://apps.apple.com/sa/app/phomic/id6835323092).
4. Select **Connect device → Phomic USB** in PocketMic. Choose **CABLE Output** as your Windows application's microphone.

![Verified virtual-cable setup](https://raw.githubusercontent.com/WLEEDCOED/PocketMic/main/docs/screenshots/cable-setup.jpg)

## What is included

- Rust USB/usbmux receiver with service retry, explicit waiting states, validated discovery/tunnel replies, bounded parsing and refused-port recovery.
- Existing WebRTC pairing and microphone mode, preserved with its production public configuration.
- Local RNNoise and DSP controls, presets, mute, diagnostics, tray actions, and English/Arabic interfaces.
- Experimental Phomic Wi-Fi and BLE v2 implementations. Wi-Fi has automated socket tests; Bluetooth advertising currently aborts on the test host. Neither has completed real iPhone streaming acceptance.
- Complete Phomic MIT attribution in source, installer resources, and release assets.

## Verification and limitations

The real Phomic iPhone client completed USB handshake and delivered audio frames. The owner confirmed working speech, mute, and unmute. The 440 Hz virtual-cable test and earlier reference-tone checks in Sound Recorder, OBS and Discord are recorded separately. Independent USB output capture, physical unplug/replug, audio quality and end-to-end latency are still pending.

A connected USB resource sample including WebView2 measured 0.246% total host CPU, 173.5 MiB summed working set and 198.8 MiB private committed memory over 25.46 seconds on the test PC. This is not a latency measurement or a promise for other devices.

**Security:** Phomic protocols add no application-layer encryption. BLE and Wi-Fi are plaintext; USB relies on Apple's local service and the trusted cable/device relationship. Browser WebRTC media is encrypted. The public Phomic source was reviewed, but no equivalence between that source and the App Store binary is claimed. [Security review](https://github.com/WLEEDCOED/PocketMic/blob/main/docs/PHOMIC-SECURITY.md)

No paid service or TURN relay is enabled. Offline USB needs no PocketMic account or hosted service. Hosted browser mode uses the existing Vercel Hobby and Supabase Free setup, with direct connections and TURN disabled.

## العربية

هذا أول إصدار تجريبي من PocketMic: استقبل ميكروفون الآيفون عبر **Phomic USB**، ثم اختر **CABLE Output** كميكروفون في تطبيق Windows. ثبّت **Apple Devices** الرسمي وافتحه، واستخدم كابل بيانات مع آيفون مفتوح القفل. يدعم البرنامج أيضًا المتصفح عبر WebRTC وواجهة عربية.

تحقق اتصال USB واستقبال الإطارات من آيفون فعلي، وأكد المالك عمل الكلام والكتم وإلغائه. ما زالت قياسات التأخير والتحقق المستقل من خرج الصوت واختبارات إعادة التوصيل ضمن القبول. الملفات غير موقعة رقميًا، وبروتوكولات Phomic لا تضيف تشفيرًا. [الشرح العربي المصور](https://github.com/WLEEDCOED/PocketMic/blob/main/docs/README.ar.md)

[Full setup and screenshots](https://github.com/WLEEDCOED/PocketMic#readme) · [Known issues and evidence](https://github.com/WLEEDCOED/PocketMic/blob/main/TASKS.md)
