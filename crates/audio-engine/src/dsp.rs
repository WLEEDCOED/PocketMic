use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::FRAME;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    UltraLow,
    #[default]
    Balanced,
    HighQuality,
    Unstable,
}

impl Profile {
    pub fn window_ms(self) -> (u64, u64) {
        match self {
            Self::UltraLow => (20, 50),
            Self::Balanced => (35, 100),
            Self::HighQuality => (50, 130),
            Self::Unstable => (70, 180),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub input_db: f32,
    pub output_db: f32,
    pub mute: bool,
    pub denoise: bool,
    pub gate: bool,
    pub agc: bool,
    pub compressor: bool,
    pub limiter: bool,
    pub high_pass: bool,
    pub eq: bool,
    pub eq_db: [f32; 3],
    pub profile: Profile,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            input_db: 0.0,
            output_db: 0.0,
            mute: false,
            denoise: false,
            gate: false,
            agc: false,
            compressor: false,
            limiter: true,
            high_pass: true,
            eq: false,
            eq_db: [0.0; 3],
            profile: Profile::Balanced,
        }
    }
}

impl Settings {
    pub fn sanitize(mut self) -> Self {
        let bounded = |db: f32, range: f32| {
            if db.is_finite() {
                db.clamp(-range, range)
            } else {
                0.0
            }
        };
        self.input_db = bounded(self.input_db, 24.0);
        self.output_db = bounded(self.output_db, 24.0);
        self.eq_db = self.eq_db.map(|db| bounded(db, 12.0));
        self
    }
}

fn gain(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

fn low_pass(hz: f32) -> f32 {
    1.0 - (-std::f32::consts::TAU * hz / 48_000.0).exp()
}

pub struct Processor {
    denoiser: Option<Box<nnnoiseless::DenoiseState<'static>>>,
    high_pass: f32,
    low: f32,
    mid: f32,
    envelope: f32,
    gate_gain: f32,
    agc_gain: f32,
    compressor_gain: f32,
    fade: f32,
}

impl Default for Processor {
    fn default() -> Self {
        Self {
            denoiser: None,
            high_pass: 0.0,
            low: 0.0,
            mid: 0.0,
            envelope: 0.0,
            gate_gain: 1.0,
            agc_gain: 1.0,
            compressor_gain: 1.0,
            fade: 0.0,
        }
    }
}

impl Processor {
    pub fn process(&mut self, frame: &mut [f32; FRAME], settings: Settings, meter: &Meter) {
        let input = gain(settings.input_db);
        if settings.denoise {
            let noise = self
                .denoiser
                .get_or_insert_with(nnnoiseless::DenoiseState::new);
            let pcm = frame.map(|s| s * 32768.0);
            noise.process_frame(frame, &pcm);
            frame.iter_mut().for_each(|s| *s /= 32768.0);
        } else {
            self.denoiser = None;
        }

        let hp = low_pass(80.0);
        let bass = low_pass(250.0);
        let mid = low_pass(2_500.0);
        let eq = settings.eq_db.map(gain);
        let output = gain(settings.output_db);
        let target_fade = if settings.mute { 0.0 } else { 1.0 };
        let mut clipped = 0_u32;

        for sample in frame.iter_mut() {
            let mut s = *sample * input;
            self.high_pass += hp * (s - self.high_pass);
            if settings.high_pass {
                s -= self.high_pass;
            }
            self.low += bass * (s - self.low);
            self.mid += mid * (s - self.mid);
            if settings.eq {
                s = self.low * eq[0] + (self.mid - self.low) * eq[1] + (s - self.mid) * eq[2];
            }
            let speed = if s.abs() > self.envelope {
                0.025
            } else {
                0.0005
            };
            self.envelope += speed * (s.abs() - self.envelope);
            let gate = if settings.gate && self.envelope < 0.012 {
                0.0
            } else {
                1.0
            };
            self.gate_gain += 0.002 * (gate - self.gate_gain);
            if settings.gate {
                s *= self.gate_gain;
            }
            let agc = (0.16 / self.envelope.max(0.02)).clamp(0.25, 3.0);
            self.agc_gain += 0.0002 * (agc - self.agc_gain);
            if settings.agc {
                s *= self.agc_gain;
            }
            let compressor = (0.24 / s.abs().max(0.24)).sqrt();
            let speed = if compressor < self.compressor_gain {
                0.06
            } else {
                0.001
            };
            self.compressor_gain += speed * (compressor - self.compressor_gain);
            if settings.compressor {
                s *= self.compressor_gain;
            }
            s *= output;
            if s.abs() > 1.0 {
                clipped += 1;
            }
            if settings.limiter {
                s = s.clamp(-0.95, 0.95);
            }
            self.fade += (target_fade - self.fade).clamp(-1.0 / 192.0, 1.0 / 192.0);
            *sample = s.clamp(-1.0, 1.0) * self.fade;
        }
        meter.update(frame, clipped);
    }
}

pub struct Meter {
    rms: AtomicU32,
    peak: AtomicU32,
    clips: AtomicU32,
    waveform: [AtomicU32; 48],
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            rms: AtomicU32::new(0),
            peak: AtomicU32::new(0),
            clips: AtomicU32::new(0),
            waveform: std::array::from_fn(|_| AtomicU32::new(0)),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Levels {
    pub rms_db: f32,
    pub peak_db: f32,
    pub clips: u32,
    pub waveform: Vec<f32>,
}

impl Meter {
    fn update(&self, frame: &[f32; FRAME], clips: u32) {
        let peak = frame.iter().map(|s| s.abs()).fold(0.0, f32::max);
        let rms = (frame.iter().map(|s| s * s).sum::<f32>() / FRAME as f32).sqrt();
        self.peak.store(peak.to_bits(), Ordering::Relaxed);
        self.rms.store(rms.to_bits(), Ordering::Relaxed);
        self.clips.fetch_add(clips, Ordering::Relaxed);
        for (samples, entry) in frame.as_chunks::<10>().0.iter().zip(&self.waveform) {
            let peak = samples
                .iter()
                .copied()
                .max_by(|a, b| a.abs().total_cmp(&b.abs()))
                .unwrap_or(0.0);
            entry.store(peak.to_bits(), Ordering::Relaxed);
        }
    }

    pub fn snapshot(&self) -> Levels {
        let read = |a: &AtomicU32| f32::from_bits(a.load(Ordering::Relaxed));
        let db = |a: &AtomicU32| 20.0 * read(a).max(0.00001).log10();
        Levels {
            rms_db: db(&self.rms),
            peak_db: db(&self.peak),
            clips: self.clips.load(Ordering::Relaxed),
            waveform: self.waveform.iter().map(read).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limiter_mute_and_clipping_meter() {
        let mut dsp = Processor::default();
        let meter = Meter::default();
        let mut frame = [0.8; FRAME];
        let settings = Settings {
            input_db: 12.0,
            high_pass: false,
            ..Settings::default()
        };
        dsp.process(&mut frame, settings, &meter);
        assert_eq!(meter.snapshot().clips, FRAME as u32);
        assert!(frame.iter().all(|s| *s <= 0.95));
        assert!((frame[479] - 0.95).abs() < 0.001);
        dsp.process(
            &mut frame,
            Settings {
                mute: true,
                ..settings
            },
            &meter,
        );
        assert_eq!(frame[479], 0.0);
    }

    #[test]
    fn gate_and_compressor_reduce_level() {
        for (sample, settings, max) in [
            (
                0.005,
                Settings {
                    gate: true,
                    high_pass: false,
                    ..Settings::default()
                },
                0.0001,
            ),
            (
                0.8,
                Settings {
                    compressor: true,
                    high_pass: false,
                    ..Settings::default()
                },
                0.6,
            ),
        ] {
            let mut dsp = Processor::default();
            for _ in 0..20 {
                let mut frame = [sample; FRAME];
                dsp.process(&mut frame, settings, &Meter::default());
                if frame[0].abs() <= max && frame[479].abs() <= max {
                    break;
                }
                assert!(dsp.gate_gain > 0.0);
            }
            let mut frame = [sample; FRAME];
            dsp.process(&mut frame, settings, &Meter::default());
            assert!(frame[479].abs() <= max);
        }
    }
}
