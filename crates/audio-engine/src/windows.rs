use anyhow::{bail, Context, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
};
use rtrb::{Consumer, Producer, RingBuffer};
use serde::Serialize;
use std::{
    f32::consts::TAU,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use crate::{reference_tone, RATE};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub is_capture: bool,
    pub cable_hint: bool,
}

fn describes_vb_cable(description: &cpal::DeviceDescription) -> bool {
    let vendor = description.driver().unwrap_or_else(|| description.name());
    let vendor = vendor.to_ascii_lowercase();
    vendor.contains("vb-audio") && vendor.contains("cable")
}

pub fn endpoints() -> Result<Vec<Endpoint>> {
    let host = cpal::host_from_id(cpal::HostId::Wasapi)?;
    let mut devices = Vec::new();
    for (is_capture, list) in [
        (false, host.output_devices()?),
        (true, host.input_devices()?),
    ] {
        for device in list {
            let (Ok(id), Ok(description)) = (device.id(), device.description()) else {
                continue;
            };
            let name = description.name().to_owned();
            let cable_hint = describes_vb_cable(&description);
            devices.push(Endpoint {
                id: id.to_string(),
                name,
                is_capture,
                cable_hint,
            });
        }
    }
    Ok(devices)
}

fn device(id: &str, is_capture: bool) -> Result<Device> {
    let host = cpal::host_from_id(cpal::HostId::Wasapi)?;
    let list = if is_capture {
        host.input_devices()?
    } else {
        host.output_devices()?
    };
    let endpoint = list
        .into_iter()
        .find(|entry| {
            entry
                .id()
                .is_ok_and(|candidate| candidate.to_string() == id)
        })
        .context("The selected Windows audio endpoint is unavailable")?;
    if !describes_vb_cable(&endpoint.description()?) {
        bail!("Select a VB-CABLE Windows audio endpoint");
    }
    Ok(endpoint)
}

fn render<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: &StreamConfig,
    mut generate: impl FnMut() -> f32 + Send + 'static,
    failed: Arc<AtomicBool>,
) -> Result<Stream> {
    let channels = config.channels as usize;
    Ok(device.build_output_stream(
        config,
        move |output: &mut [T], _| {
            for frame in output.chunks_exact_mut(channels) {
                frame.fill(T::from_sample(generate()));
            }
        },
        move |_| {
            failed.store(true, Ordering::Release);
        },
        None,
    )?)
}

fn output_stream(
    device: &Device,
    config: &StreamConfig,
    format: SampleFormat,
    generate: impl FnMut() -> f32 + Send + 'static,
    failed: Arc<AtomicBool>,
) -> Result<Stream> {
    match format {
        SampleFormat::F32 => render::<f32>(device, config, generate, failed),
        SampleFormat::I16 => render::<i16>(device, config, generate, failed),
        SampleFormat::U16 => render::<u16>(device, config, generate, failed),
        SampleFormat::I32 => render::<i32>(device, config, generate, failed),
        _ => bail!("Unsupported WASAPI playback sample format"),
    }
}

#[derive(Default)]
pub struct Counters {
    pub failed: Arc<AtomicBool>,
    pub underruns: AtomicU64,
    pub overruns: AtomicU64,
}

struct Resampler {
    queue: Consumer<f32>,
    phase: f64,
    rate: f64,
    correction: f64,
    left: f32,
    right: f32,
    level: f32,
    primed: bool,
}

impl Resampler {
    fn new(queue: Consumer<f32>, output_rate: u32) -> Self {
        Self {
            queue,
            phase: 0.0,
            rate: RATE as f64 / output_rate as f64,
            correction: 0.0,
            left: 0.0,
            right: 0.0,
            level: 0.0,
            primed: false,
        }
    }

    fn sample(&mut self, counters: &Counters) -> f32 {
        let filled = self.queue.slots();
        if !self.primed {
            if filled < 1440 {
                return 0.0;
            }
            self.primed = true;
        }
        if filled > 3840 {
            while self.queue.slots() > 1920 {
                let _ = self.queue.pop();
            }
            self.level = 0.0;
            counters.overruns.fetch_add(1, Ordering::Relaxed);
        }
        let adjustment = ((filled as f64 - 1440.0) / 250_000.0).clamp(-0.005, 0.005);
        self.correction += (adjustment - self.correction) * 0.0002;
        self.phase += self.rate * (1.0 + self.correction);
        while self.phase >= 1.0 {
            self.phase -= 1.0;
            self.left = self.right;
            match self.queue.pop() {
                Ok(sample) => self.right = sample,
                Err(_) => {
                    counters.underruns.fetch_add(1, Ordering::Relaxed);
                    self.right = 0.0;
                    self.primed = false;
                    self.level = 0.0;
                    return self.left * 0.5;
                }
            }
        }
        self.level = (self.level + 0.005).min(1.0);
        (self.left + (self.right - self.left) * self.phase as f32) * self.level
    }
}

pub struct Output {
    _stream: Stream,
    pub queue: Producer<f32>,
    pub counters: Arc<Counters>,
    pub sample_rate: u32,
}

impl Output {
    pub fn open(id: &str, stop: Arc<AtomicBool>) -> Result<Self> {
        let endpoint = device(id, false)?;
        let supported = endpoint.default_output_config()?;
        let sample_rate = supported.sample_rate();
        let (queue, consumer) = RingBuffer::new(5760);
        let counters = Arc::new(Counters::default());
        let callback_counters = counters.clone();
        let failed = counters.failed.clone();
        let mut resampler = Resampler::new(consumer, sample_rate);
        let stream = output_stream(
            &endpoint,
            &supported.config(),
            supported.sample_format(),
            move || {
                if stop.load(Ordering::Acquire) {
                    return 0.0;
                }
                resampler.sample(&callback_counters)
            },
            failed,
        )?;
        stream.play()?;
        Ok(Self {
            _stream: stream,
            queue,
            counters,
            sample_rate,
        })
    }

    pub fn push(&mut self, samples: &[f32]) {
        if self.queue.slots() < samples.len() {
            self.counters.overruns.fetch_add(1, Ordering::Relaxed);
            return;
        }
        for sample in samples {
            let _ = self.queue.push(*sample);
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CableTest {
    pub peak_db: f32,
    pub signal_share: f64,
    pub playback_hz: u32,
    pub recording_hz: u32,
}

fn capture<T: SizedSample>(
    device: &Device,
    config: &StreamConfig,
    result: Arc<AtomicU64>,
    peak: Arc<AtomicU64>,
    failed: Arc<AtomicBool>,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let rate = config.sample_rate;
    let channels = config.channels as usize;
    let length = rate as usize / 5;
    let coefficient = 2.0 * (TAU as f64 * 440.0 / rate as f64).cos();
    let (mut prev, mut prev2, mut power) = (0.0, 0.0, 0.0);
    let mut position = 0;
    Ok(device.build_input_stream(
        config,
        move |samples: &[T], _| {
            for frame in samples.chunks_exact(channels) {
                let x = f32::from_sample(frame[0]) as f64;
                if x.abs().to_bits() > peak.load(Ordering::Relaxed) {
                    peak.store(x.abs().to_bits(), Ordering::Relaxed);
                }
                let next = x + coefficient * prev - prev2;
                prev2 = prev;
                prev = next;
                power += x * x;
                position += 1;
                if position == length {
                    if power / length as f64 > 0.000_05 {
                        let matched = (prev * prev + prev2 * prev2 - coefficient * prev * prev2)
                            * 2.0
                            / (length as f64 * power);
                        if matched > f64::from_bits(result.load(Ordering::Relaxed)) {
                            result.store(matched.to_bits(), Ordering::Relaxed);
                        }
                    }
                    (prev, prev2, power, position) = (0.0, 0.0, 0.0, 0);
                }
            }
        },
        move |_| {
            failed.store(true, Ordering::Release);
        },
        None,
    )?)
}

pub fn test_cable(playback_id: &str, capture_id: &str, stop: Arc<AtomicBool>) -> Result<CableTest> {
    let playback = device(playback_id, false)?;
    let record = device(capture_id, true)?;
    let playback_config = playback.default_output_config()?;
    let record_config = record.default_input_config()?;
    let rate = playback_config.sample_rate();
    let matched = Arc::new(AtomicU64::new(0));
    let peak = Arc::new(AtomicU64::new(0));
    let error = Arc::new(AtomicBool::new(false));
    let config = record_config.config();
    let input = match record_config.sample_format() {
        SampleFormat::F32 => capture::<f32>(
            &record,
            &config,
            matched.clone(),
            peak.clone(),
            error.clone(),
        ),
        SampleFormat::I16 => capture::<i16>(
            &record,
            &config,
            matched.clone(),
            peak.clone(),
            error.clone(),
        ),
        SampleFormat::U16 => capture::<u16>(
            &record,
            &config,
            matched.clone(),
            peak.clone(),
            error.clone(),
        ),
        SampleFormat::I32 => capture::<i32>(
            &record,
            &config,
            matched.clone(),
            peak.clone(),
            error.clone(),
        ),
        _ => bail!("Unsupported WASAPI recording sample format"),
    }?;
    let mut position = 0;
    let stop_output = stop.clone();
    let output = output_stream(
        &playback,
        &playback_config.config(),
        playback_config.sample_format(),
        move || {
            let sample = if stop_output.load(Ordering::Acquire) {
                0.0
            } else {
                reference_tone(position, rate)
            };
            position += 1;
            sample
        },
        error.clone(),
    )?;
    input.play()?;
    thread::sleep(Duration::from_millis(100));
    output.play()?;
    let end = Instant::now() + Duration::from_millis(2450);
    while Instant::now() < end && !stop.load(Ordering::Acquire) && !error.load(Ordering::Acquire) {
        thread::sleep(Duration::from_millis(30));
    }
    if stop.load(Ordering::Acquire) {
        bail!("Virtual microphone test cancelled");
    }
    if error.load(Ordering::Acquire) {
        bail!("Windows reported an audio stream error");
    }
    let signal_share = f64::from_bits(matched.load(Ordering::Relaxed));
    if signal_share < 0.65 {
        bail!("The recording endpoint did not receive the 440 Hz test signal");
    }
    Ok(CableTest {
        peak_db: 20.0
            * (f64::from_bits(peak.load(Ordering::Relaxed))
                .max(0.00001)
                .log10() as f32),
        signal_share,
        playback_hz: rate,
        recording_hz: record_config.sample_rate(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priming_and_resampling_keep_a_constant_signal() {
        let (mut producer, consumer) = RingBuffer::new(5760);
        let mut resampler = Resampler::new(consumer, 44_100);
        let counters = Counters::default();
        assert_eq!(resampler.sample(&counters), 0.0);
        for _ in 0..2400 {
            producer.push(0.25).unwrap();
        }
        for _ in 0..300 {
            resampler.sample(&counters);
        }
        assert!((resampler.sample(&counters) - 0.25).abs() < 0.001);
        assert_eq!(counters.underruns.load(Ordering::Relaxed), 0);
    }
}
