use pocketmic_audio::{
    dsp::{Meter, Processor, Settings},
    playout::{Network, Packet, Playout},
    windows::Output,
    FRAME,
};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, watch};

#[derive(Default)]
pub struct AudioStatus {
    pub meter: Meter,
    pub snapshot: Mutex<AudioSnapshot>,
}

#[derive(Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSnapshot {
    pub network: Network,
    pub sample_rate: Option<u32>,
    pub issue: Option<&'static str>,
}

pub fn start(
    endpoint: String,
    mut packets: mpsc::Receiver<Packet>,
    settings: watch::Receiver<Settings>,
    stop: Arc<AtomicBool>,
    input_silent: Option<Arc<AtomicBool>>,
    status: Arc<AudioStatus>,
) -> std::io::Result<thread::JoinHandle<()>> {
    thread::Builder::new()
        .name("pocketmic-playout".into())
        .spawn(move || {
            // Join the Windows Multimedia Class Scheduler for the playout worker.
            use windows_sys::Win32::System::Threading::{
                AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW,
            };
            let mut index = 0;
            let task_name = [65, 117, 100, 105, 111, 0]; // Audio
                                                         // The static task name is null terminated. The handle belongs to this thread.
            let mmcss = unsafe { AvSetMmThreadCharacteristicsW(task_name.as_ptr(), &mut index) };
            struct Scheduler(windows_sys::Win32::Foundation::HANDLE);
            impl Drop for Scheduler {
                fn drop(&mut self) {
                    if !self.0.is_null() {
                        // Restore scheduling on the same worker that registered.
                        unsafe {
                            AvRevertMmThreadCharacteristics(self.0);
                        }
                    }
                }
            }
            let _scheduler = Scheduler(mmcss);
            let result = Playout::new();
            let Ok(mut playout) = result else {
                status.snapshot.lock().unwrap().issue = Some("decoder_unavailable");
                return;
            };
            if input_silent.is_some() {
                playout.jitter.limit_concealment(5);
            }
            let mut dsp = Processor::default();
            let mut audio: Option<Output> = None;
            let mut next = Instant::now();
            let mut retry = next;
            let mut publish = next;
            let mut started = false;
            while !stop.load(Ordering::Acquire) {
                let now = Instant::now();
                if now < next {
                    thread::park_timeout(next - now);
                    continue;
                }
                if now.duration_since(next) >= Duration::from_millis(30) {
                    next = now;
                }
                next += Duration::from_millis(10);

                for _ in 0..96 {
                    let Ok(packet) = packets.try_recv() else {
                        break;
                    };
                    started = true;
                    playout.jitter.push(packet);
                }
                if !started {
                    continue;
                }
                let mut settings = *settings.borrow();
                settings.mute |= input_silent
                    .as_ref()
                    .is_some_and(|silent| silent.load(Ordering::Acquire));
                let mut frame = playout.frame(now, settings.profile);
                let t = Instant::now();
                dsp.process(&mut frame, settings, &status.meter);
                let dsp_us = t.elapsed().as_micros() as u64;
                let failed = audio
                    .as_ref()
                    .is_some_and(|out| out.counters.failed.load(Ordering::Acquire));
                if failed {
                    audio = None;
                }
                if audio.is_none() && now >= retry {
                    audio = Output::open(&endpoint, stop.clone()).ok();
                    retry = now + Duration::from_secs(2);
                }
                if let Some(output) = audio.as_mut() {
                    output.push(&frame[..FRAME]);
                }
                if now >= publish {
                    publish = now + Duration::from_millis(200);
                    let mut network = playout.stats();
                    network.dsp_us = dsp_us;
                    if let Some(output) = &audio {
                        network.underruns = output.counters.underruns.load(Ordering::Relaxed);
                        network.overruns = output.counters.overruns.load(Ordering::Relaxed);
                    }
                    *status.snapshot.lock().unwrap() = AudioSnapshot {
                        network,
                        sample_rate: audio.as_ref().map(|out| out.sample_rate),
                        issue: audio.is_none().then_some("output_unavailable"),
                    };
                }
            }
        })
}
