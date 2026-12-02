# Windows virtual audio driver

## Initial release

1. Download the standard **VB-CABLE for Windows** ZIP from VB-Audio and extract it. [Official VB-CABLE download](https://vb-audio.com/Cable/)
2. Right-click `VBCABLE_Setup_x64.exe`, choose **Run as administrator**, then choose **Install Driver**. Reboot Windows.
3. In PocketMic, open **Virtual microphone setup** and click **Refresh endpoints**. Choose **CABLE Input** for playback and **CABLE Output** for recording. The wizard identifies eligible endpoints using VB-Audio driver information where available.
4. Run **440 Hz cable test**. Continue when PocketMic detects the reference tone on the recording side. Select **CABLE Output** as the microphone in Sound Recorder, Discord, or OBS. Select your physical speakers or headphones for Discord playback so the sound stays out of the cable loop.

## PocketMic Virtual Microphone

The planned driver would expose a Windows recording endpoint and an authenticated local PCM bridge to the Rust process. Evaluate endpoint registration, format negotiation, ring-buffer ownership, stream lifetimes, and safe cleanup using the Windows Driver Kit and Microsoft’s SysVAD sample. Driver development, signing, certification and servicing are separate projects. [Microsoft SysVAD sample](https://github.com/microsoft/Windows-driver-samples/tree/main/audio/sysvad)
