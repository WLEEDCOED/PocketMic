use crate::{dsp::Profile, FRAME};
use anyhow::Result;
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

pub struct Packet {
    pub seq: u16,
    pub timestamp: u32,
    pub payload: Vec<u8>,
    pub pcm: Option<Box<[f32; FRAME]>>,
    pub arrival: Instant,
}

#[derive(Debug, Default, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    pub received: u64,
    pub lost: u64,
    pub jitter_ms: f64,
    pub buffer_ms: u64,
    pub bitrate: u64,
    pub decode_us: u64,
    pub dsp_us: u64,
    pub underruns: u64,
    pub overruns: u64,
}

pub struct Jitter {
    packets: BTreeMap<i64, Packet>,
    highest: Option<i64>,
    next: Option<i64>,
    anchor: Option<Instant>,
    previous: Option<(Instant, u32)>,
    recent_bytes: u64,
    bitrate_window: Instant,
    stats: Network,
    max_conceal: Option<u16>,
}

impl Default for Jitter {
    fn default() -> Self {
        Self {
            packets: BTreeMap::new(),
            highest: None,
            next: None,
            anchor: None,
            previous: None,
            recent_bytes: 0,
            bitrate_window: Instant::now(),
            stats: Network::default(),
            max_conceal: None,
        }
    }
}

enum Step {
    Wait,
    Packet(Packet),
    Lost(usize),
}

impl Jitter {
    pub fn limit_concealment(&mut self, frames: u16) {
        self.max_conceal = Some(frames);
    }
    fn extend(&self, seq: u16) -> i64 {
        self.highest.map_or(seq as i64, |highest| {
            highest + (seq.wrapping_sub(highest as u16) as i16 as i64)
        })
    }

    pub fn push(&mut self, packet: Packet) {
        let seq = self.extend(packet.seq);
        if packet.payload.len() > 4096
            || self.packets.contains_key(&seq)
            || self.next.is_some_and(|next| seq < next || seq - next > 256)
        {
            return;
        }
        let is_newest = self.highest.is_none_or(|highest| highest < seq);
        if is_newest {
            if let Some((arrival, timestamp)) = self.previous {
                let arrival_ms = packet
                    .arrival
                    .saturating_duration_since(arrival)
                    .as_secs_f64()
                    * 1000.0;
                let sender_ms = packet.timestamp.wrapping_sub(timestamp) as i32 as f64 / 48.0;
                let delta = (arrival_ms - sender_ms).abs().min(1_000.0);
                self.stats.jitter_ms += (delta - self.stats.jitter_ms) / 16.0;
            }
            self.highest = Some(seq);
            self.previous = Some((packet.arrival, packet.timestamp));
        }
        self.stats.received += 1;
        self.recent_bytes += packet.payload.len() as u64;
        self.anchor.get_or_insert(packet.arrival);
        self.packets.insert(seq, packet);
        if self.packets.len() > 64 {
            self.packets.pop_last();
        }
    }

    fn step(
        &mut self,
        now: Instant,
        profile: Profile,
        timestamp: Option<u32>,
        last_size: usize,
    ) -> Step {
        let (minimum, maximum) = profile.window_ms();
        let wait_ms = (minimum + (self.stats.jitter_ms * 2.0) as u64).min(maximum);
        self.stats.buffer_ms = wait_ms;
        let span = now.saturating_duration_since(self.bitrate_window);
        if span >= Duration::from_secs(1) {
            self.stats.bitrate = (self.recent_bytes as f64 * 8.0 / span.as_secs_f64()) as u64;
            self.recent_bytes = 0;
            self.bitrate_window = now;
        }
        // Resynchronize after an outage. Avoid replaying stale audio.
        if self.previous.is_some_and(|(last, _)| {
            now.saturating_duration_since(last) > Duration::from_millis(400)
        }) {
            self.packets.clear();
            self.anchor = None;
            self.next = None;
            self.highest = None;
            self.previous = None;
            return Step::Wait;
        }
        let anchor = match self.anchor {
            Some(anchor) => anchor,
            None => return Step::Wait,
        };
        if now.saturating_duration_since(anchor) < Duration::from_millis(wait_ms) {
            return Step::Wait;
        }
        let Some(mut seq) = self
            .next
            .or_else(|| self.packets.first_key_value().map(|(seq, _)| *seq))
        else {
            return Step::Wait;
        };
        // With no later packet, an empty queue is not evidence of lost sequence numbers.
        // Refill the jitter window without discarding the next packet when it arrives.
        if self.packets.is_empty() {
            self.anchor = None;
            return Step::Wait;
        }
        if let (Some(limit), Some((&first, _))) = (self.max_conceal, self.packets.first_key_value())
        {
            if first - seq > i64::from(limit) {
                self.stats.lost += (first - seq - i64::from(limit)) as u64;
                seq = first - i64::from(limit);
            }
        }
        self.next = Some(seq + 1);
        if let Some(packet) = self.packets.remove(&seq) {
            return Step::Packet(packet);
        }
        self.stats.lost += 1;
        let inferred = self
            .packets
            .get(&(seq + 1))
            .zip(timestamp)
            .map(|(p, ts)| p.timestamp.wrapping_sub(ts) as usize);
        Step::Lost(
            inferred
                .filter(|&size| (120..=2880).contains(&size) && size % 120 == 0)
                .unwrap_or(last_size),
        )
    }
}

pub struct Playout {
    pub jitter: Jitter,
    decoder: opus::Decoder,
    decoded: [f32; 5760],
    cursor: usize,
    end: usize,
    next_timestamp: Option<u32>,
    last_size: usize,
}

impl Playout {
    pub fn new() -> Result<Self> {
        Ok(Self {
            jitter: Jitter::default(),
            decoder: opus::Decoder::new(48_000, opus::Channels::Mono)?,
            decoded: [0.0; 5760],
            cursor: 0,
            end: 0,
            next_timestamp: None,
            last_size: 960,
        })
    }

    pub fn frame(&mut self, now: Instant, profile: Profile) -> [f32; FRAME] {
        let started = Instant::now();
        let mut frame = [0.0; FRAME];
        let mut offset = 0;
        while offset < FRAME {
            if self.cursor == self.end {
                self.cursor = 0;
                let result =
                    match self
                        .jitter
                        .step(now, profile, self.next_timestamp, self.last_size)
                    {
                        Step::Wait => {
                            self.end = 0;
                            if self.jitter.next.is_none() && self.next_timestamp.take().is_some() {
                                let _ = self.decoder.reset_state();
                            }
                            break;
                        }
                        Step::Packet(packet) => {
                            let result = if let Some(pcm) = packet.pcm {
                                self.decoded[..FRAME].copy_from_slice(pcm.as_ref());
                                Ok(FRAME)
                            } else {
                                self.decoder
                                    .decode_float(&packet.payload, &mut self.decoded, false)
                            };
                            if let Ok(size) = result.as_ref() {
                                self.last_size = *size;
                                self.next_timestamp =
                                    Some(packet.timestamp.wrapping_add(*size as u32));
                            }
                            result
                        }
                        Step::Lost(size) => {
                            self.next_timestamp =
                                self.next_timestamp.map(|ts| ts.wrapping_add(size as u32));
                            self.decoder
                                .decode_float(&[], &mut self.decoded[..size], false)
                        }
                    };
                self.end = result.unwrap_or(0);
                if self.end == 0 {
                    break;
                }
            }
            let size = (FRAME - offset).min(self.end - self.cursor);
            frame[offset..offset + size]
                .copy_from_slice(&self.decoded[self.cursor..self.cursor + size]);
            self.cursor += size;
            offset += size;
        }
        self.jitter.stats.decode_us = started.elapsed().as_micros() as u64;
        frame
    }

    pub fn stats(&self) -> Network {
        self.jitter.stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reorders_wrapped_sequences() {
        let start = Instant::now();
        let mut jitter = Jitter::default();
        for (seq, timestamp) in [(65535, 960), (0, 1920), (65534, 0)] {
            jitter.push(Packet {
                seq,
                timestamp,
                payload: vec![1],
                pcm: None,
                arrival: start,
            });
        }
        let later = start + Duration::from_millis(50);
        for seq in [65534, 65535, 0] {
            assert!(
                matches!(jitter.step(later, Profile::Balanced, None, 960), Step::Packet(p) if p.seq == seq)
            );
        }
    }

    #[test]
    fn refills_an_empty_queue_without_discarding_late_audio() {
        let mut jitter = Jitter::default();
        let start = Instant::now();
        let mut packet = Packet {
            seq: 10,
            timestamp: 0,
            payload: vec![1],
            pcm: None,
            arrival: start,
        };
        jitter.push(packet);
        let initial_playout = start + Duration::from_millis(60);
        assert!(
            matches!(jitter.step(initial_playout, Profile::Balanced, None, 960), Step::Packet(p) if p.seq == 10)
        );
        assert!(matches!(
            jitter.step(initial_playout, Profile::Balanced, Some(960), 960),
            Step::Wait
        ));
        packet = Packet {
            seq: 11,
            timestamp: 960,
            payload: vec![1],
            pcm: None,
            arrival: initial_playout,
        };
        jitter.push(packet);
        assert!(matches!(
            jitter.step(initial_playout, Profile::Balanced, Some(960), 960),
            Step::Wait
        ));
        assert!(
            matches!(jitter.step(initial_playout + Duration::from_millis(60), Profile::Balanced, Some(960), 960), Step::Packet(p) if p.seq == 11)
        );
        assert_eq!(jitter.stats.lost, 0);
    }

    #[test]
    fn decodes_real_opus_and_conceals_loss() -> Result<()> {
        let mut encoder =
            opus::Encoder::new(48_000, opus::Channels::Mono, opus::Application::Voip)?;
        let mut encoded = [0; 1_500];
        let input = (0..960)
            .map(|i| (i as f32 * 0.0576).sin() * 0.2)
            .collect::<Vec<_>>();
        let len = encoder.encode_float(&input, &mut encoded)?;
        let mut playout = Playout::new()?;
        let start = Instant::now();
        for seq in [10, 12] {
            playout.jitter.push(Packet {
                seq,
                timestamp: (seq as u32 - 10) * 960,
                payload: encoded[..len].to_vec(),
                pcm: None,
                arrival: start,
            });
        }
        let later = start + Duration::from_millis(60);
        playout.frame(later, Profile::Balanced);
        let frame = playout.frame(later, Profile::Balanced);
        assert!(frame.iter().any(|s| s.abs() > 0.05));
        assert!(playout
            .frame(later, Profile::Balanced)
            .iter()
            .all(|s| s.is_finite()));
        assert_eq!(playout.stats().lost, 1);
        Ok(())
    }
}
