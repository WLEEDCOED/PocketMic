pub mod dsp;
pub mod playout;
#[cfg(windows)]
pub mod windows;

pub const RATE: u32 = 48_000;
pub const FRAME: usize = 480;

/// Fixed reference signal for the virtual endpoint setup test.
pub fn reference_tone(frame: usize, rate: u32) -> f32 {
    let time = frame as f32 / rate as f32;
    let fade = (time / 0.025).min((2.0 - time) / 0.025).clamp(0.0, 1.0);
    (std::f32::consts::TAU * 440.0 * time).sin() * 0.15 * fade
}

#[cfg(test)]
mod tests {
    #[test]
    fn reference_tone_has_fades_and_known_amplitude() {
        assert_eq!(super::reference_tone(0, 48_000), 0.0);
        assert_eq!(super::reference_tone(96_000, 48_000), 0.0);
        assert!((super::reference_tone(24_027, 48_000) - 0.15).abs() < 0.002);
    }
}
