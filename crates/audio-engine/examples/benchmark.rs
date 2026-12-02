use anyhow::Result;
use pocketmic_audio::{
    dsp::{Meter, Processor, Profile, Settings},
    playout::{Packet, Playout},
    FRAME, RATE,
};
use std::time::{Duration, Instant};

fn main() -> Result<()> {
    let mut encoder = opus::Encoder::new(RATE, opus::Channels::Mono, opus::Application::Voip)?;
    let mut packets = Vec::with_capacity(1500);
    for block in 0..1500 {
        let pcm: [f32; FRAME * 2] = std::array::from_fn(|sample| {
            let position = (block * FRAME * 2 + sample) as f32;
            (position * std::f32::consts::TAU * 440.0 / RATE as f32).sin() * 0.2
        });
        let mut payload = [0; 1500];
        let size = encoder.encode_float(&pcm, &mut payload)?;
        packets.push(payload[..size].to_vec());
    }

    for (label, settings) in [
        ("Natural", Settings::default()),
        (
            "Meetings with RNNoise",
            Settings {
                denoise: true,
                agc: true,
                compressor: true,
                ..Settings::default()
            },
        ),
    ] {
        let mut playout = Playout::new()?;
        let mut processor = Processor::default();
        let meter = Meter::default();
        let mut decode = Vec::with_capacity(3000);
        let mut dsp = Vec::with_capacity(3000);
        let start = Instant::now();
        for frame in 0..3000 {
            let arrival = start + Duration::from_millis(frame * 10);
            if frame % 2 == 0 {
                playout.jitter.push(Packet {
                    seq: (frame / 2) as u16,
                    timestamp: frame as u32 * FRAME as u32,
                    payload: packets[(frame / 2) as usize].clone(),
                    pcm: None,
                    arrival,
                });
            }
            let clock = Instant::now();
            let mut pcm = playout.frame(arrival, Profile::Balanced);
            if frame > 14 {
                decode.push(clock.elapsed().as_nanos());
            }
            let clock = Instant::now();
            processor.process(&mut pcm, settings, &meter);
            if frame > 14 {
                dsp.push(clock.elapsed().as_nanos());
            }
            std::hint::black_box(pcm);
        }
        let summarize = |times: &mut Vec<u128>| {
            times.sort_unstable();
            (
                times[times.len() / 2] as f64 / 1000.0,
                times[times.len() * 95 / 100] as f64 / 1000.0,
            )
        };
        println!(
            "{label}: decode μs (p50, p95) {:?}; DSP μs (p50, p95) {:?}; lost {}",
            summarize(&mut decode),
            summarize(&mut dsp),
            playout.stats().lost
        );
    }
    Ok(())
}
