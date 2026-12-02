#[cfg(not(windows))]
fn main() {
    eprintln!("The latency probe requires Windows WASAPI.");
}

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    windows::run()
}

#[cfg(windows)]
mod windows {
    use anyhow::{bail, Context, Result};
    use cpal::{
        traits::{DeviceTrait, HostTrait, StreamTrait},
        Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig, StreamInstant,
    };
    use std::{
        sync::{
            atomic::{AtomicBool, Ordering},
            mpsc::{sync_channel, SyncSender},
            Arc,
        },
        thread,
        time::Duration,
    };

    type Events = (bool, StreamInstant);

    pub fn run() -> Result<()> {
        let endpoints = pocketmic_audio::windows::endpoints()?;
        let recordings: Vec<_> = endpoints.iter().filter(|e| e.is_capture).collect();
        let args: Vec<_> = std::env::args().skip(1).collect();
        if args.as_slice() == ["--list"] {
            for endpoint in &recordings {
                let role = if endpoint.cable_hint {
                    "cable"
                } else {
                    "reference"
                };
                println!("{role}: {}", endpoint.name);
            }
            return Ok(());
        }
        let (reference_name, cable_name, seconds) = match args.as_slice() {
            [reference, cable] => (reference, cable, 15),
            [reference, cable, seconds] => (reference, cable, seconds.parse::<u64>()?),
            _ => {
                bail!("Use --list or supply both exact recording names and optional sample seconds")
            }
        };
        if !(5..=60).contains(&seconds) {
            bail!("Sample duration must be between 5 and 60 seconds");
        }

        let id = |name: &str, is_cable| -> Result<&str> {
            let mut matching = recordings
                .iter()
                .filter(|e| e.name == name && e.cable_hint == is_cable);
            let first = matching.next().context("Recording endpoint unavailable")?;
            if matching.next().is_some() {
                bail!("More than one recording endpoint has that name");
            }
            Ok(&first.id)
        };
        let pick = |name, is_cable| -> Result<Device> {
            let id = id(name, is_cable)?;
            cpal::host_from_id(cpal::HostId::Wasapi)?
                .input_devices()?
                .find(|d| d.id().is_ok_and(|selected| selected.to_string() == id))
                .context("Recording endpoint changed before the test began")
        };
        let (tx, rx) = sync_channel(32);
        let armed = Arc::new(AtomicBool::new(false));
        let failed = Arc::new(AtomicBool::new(false));
        let reference = stream(
            pick(reference_name, false)?,
            false,
            tx.clone(),
            armed.clone(),
            failed.clone(),
        )?;
        let cable = stream(
            pick(cable_name, true)?,
            true,
            tx,
            armed.clone(),
            failed.clone(),
        )?;
        reference.play()?;
        cable.play()?;
        thread::sleep(Duration::from_secs(1));

        println!("Ready. Clap near both microphones at least three times, two seconds apart. Sampling for {seconds} seconds.");
        armed.store(true, Ordering::Release);
        thread::sleep(Duration::from_secs(seconds));
        armed.store(false, Ordering::Release);
        if failed.load(Ordering::Acquire) {
            bail!("Windows reported an audio stream error");
        }
        drop(reference);
        drop(cable);

        let mut cable_times = Vec::new();
        let mut reference_times = Vec::new();
        for (is_cable, time) in rx.try_iter() {
            if is_cable {
                cable_times.push(time);
            } else {
                reference_times.push(time);
            }
        }
        let reference_count = reference_times.len();
        let cable_count = cable_times.len();
        let mut samples = pair_onsets(reference_times, cable_times);
        if samples.len() < 3 {
            bail!(
                "Only {} matching onsets out of {reference_count} reference and {cable_count} cable onsets. Keep the phone live and place both microphones close together.",
                samples.len()
            );
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "WASAPI reference-to-cable onset delay: {} samples, median {:.1} ms, range {:.1}–{:.1} ms",
            samples.len(), samples[samples.len() / 2], samples[0], samples[samples.len() - 1],
        );
        Ok(())
    }

    fn pair_onsets(references: Vec<StreamInstant>, cables: Vec<StreamInstant>) -> Vec<f64> {
        let mut cables = cables.into_iter().peekable();
        let mut matched = Vec::new();
        for reference in references {
            while let Some(cable) = cables.peek() {
                let Some(elapsed) = cable.duration_since(&reference) else {
                    cables.next();
                    continue;
                };
                if elapsed <= Duration::from_secs(1) {
                    matched.push(elapsed.as_secs_f64() * 1000.0);
                    cables.next();
                }
                break;
            }
        }
        matched
    }

    fn stream(
        device: Device,
        is_cable: bool,
        events: SyncSender<Events>,
        armed: Arc<AtomicBool>,
        failed: Arc<AtomicBool>,
    ) -> Result<Stream> {
        let supported = device.default_input_config()?;
        let config = supported.config();
        match supported.sample_format() {
            SampleFormat::F32 => capture::<f32>(&device, &config, is_cable, events, armed, failed),
            SampleFormat::I16 => capture::<i16>(&device, &config, is_cable, events, armed, failed),
            SampleFormat::I32 => capture::<i32>(&device, &config, is_cable, events, armed, failed),
            SampleFormat::U16 => capture::<u16>(&device, &config, is_cable, events, armed, failed),
            _ => bail!("Unsupported recording sample format"),
        }
    }

    fn capture<T: SizedSample>(
        device: &Device,
        config: &StreamConfig,
        is_cable: bool,
        events: SyncSender<Events>,
        armed: Arc<AtomicBool>,
        failed: Arc<AtomicBool>,
    ) -> Result<Stream>
    where
        f32: FromSample<T>,
    {
        let channels = usize::from(config.channels);
        let hz = config.sample_rate as usize;
        let mut cooldown = 0_usize;
        Ok(device.build_input_stream(
            config,
            move |data: &[T], info| {
                if !armed.load(Ordering::Acquire) {
                    return;
                }
                for (index, frame) in data.chunks_exact(channels).enumerate() {
                    if cooldown > 0 {
                        cooldown -= 1;
                        continue;
                    }
                    if !frame
                        .iter()
                        .any(|sample| f32::from_sample(*sample).abs() >= 0.06)
                    {
                        continue;
                    }
                    let offset = Duration::from_nanos(index as u64 * 1_000_000_000 / hz as u64);
                    if let Some(time) = info.timestamp().capture.add(offset) {
                        let _ = events.try_send((is_cable, time));
                    }
                    cooldown = hz / 2;
                }
            },
            move |_| {
                failed.store(true, Ordering::Release);
            },
            None,
        )?)
    }
}
