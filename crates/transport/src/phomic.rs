//! Phomic interoperability. Wire formats follow Nordohm/Phomic (MIT).
//! These transports do not provide application-layer encryption.
mod adpcm;
#[cfg(windows)]
mod bluetooth;
mod network;

use anyhow::{bail, Result};
use pocketmic_audio::{playout::Packet, FRAME};
use serde::Serialize;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Instant,
};
use tokio::sync::mpsc;

pub fn pairing_identity() -> (String, String) {
    use rand::Rng;
    (
        format!("{:08X}", rand::random::<u32>()),
        format!("{:04}", rand::thread_rng().gen_range(0..10000)),
    )
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub mode: String,
    pub state: String,
    pub phone: Option<String>,
    pub muted: bool,
    pub received: u64,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct Receiver {
    pub status: Arc<Mutex<Status>>,
    pub stop: Arc<AtomicBool>,
    pub silent: Arc<AtomicBool>,
    packets: mpsc::Sender<Packet>,
    pub name: String,
    pub pc_id: String,
    pub code: String,
}

impl Receiver {
    pub fn start(
        mode: &str,
        name: String,
        pc_id: String,
        code: String,
        packets: mpsc::Sender<Packet>,
    ) -> Result<Self> {
        if !matches!(mode, "wifi" | "usb" | "bluetooth") {
            bail!("Unknown Phomic transport");
        }
        if pc_id.len() != 8
            || !pc_id.bytes().all(|c| c.is_ascii_hexdigit())
            || code.len() != 4
            || !code.bytes().all(|c| c.is_ascii_digit())
        {
            bail!("Invalid local pairing identity");
        }
        let receiver = Self {
            status: Arc::new(Mutex::new(Status {
                mode: mode.into(),
                state: "starting".into(),
                ..Status::default()
            })),
            stop: Arc::new(AtomicBool::new(false)),
            silent: Arc::new(AtomicBool::new(true)),
            packets,
            name,
            pc_id,
            code,
        };
        let worker = receiver.clone();
        std::thread::Builder::new()
            .name(format!("phomic-{mode}"))
            .spawn(move || {
                let mode = worker.status.lock().unwrap().mode.clone();
                let result = match mode.as_str() {
                    "wifi" => network::wifi(&worker),
                    "usb" => network::usb(&worker),
                    #[cfg(windows)]
                    "bluetooth" => bluetooth::run(&worker),
                    _ => Err(anyhow::anyhow!("Bluetooth requires Windows")),
                };
                let mut state = worker.status.lock().unwrap();
                worker.stop.store(true, Ordering::Release);
                worker.silent.store(true, Ordering::Release);
                state.state = "stopped".into();
                if let Err(error) = result {
                    state.error = Some(format!("{error:#}"));
                }
            })?;
        Ok(receiver)
    }
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    fn state(&self, value: &str) {
        let mut s = self.status.lock().unwrap();
        s.state = value.into();
        self.silent
            .store(value != "connected" || s.muted, Ordering::Release);
        if value != "connected" {
            s.phone = None;
        }
    }
    fn emit(&self, packet: Packet) {
        if !self.status.lock().unwrap().muted
            && !self.stopped()
            && self.packets.try_send(packet).is_ok()
        {
            self.status.lock().unwrap().received += 1;
        }
    }
    fn mute(&self, muted: bool) {
        self.status.lock().unwrap().muted = muted;
        self.silent.store(muted, Ordering::Release);
    }
}

fn pcm_packet(data: &[u8], session: u32) -> Result<Packet> {
    if data.len() != 972
        || &data[..4] != b"PHMC"
        || u32::from_le_bytes(data[4..8].try_into()?) != session
    {
        bail!("Invalid Phomic PCM frame");
    }
    let sequence = u32::from_le_bytes(data[8..12].try_into()?);
    let mut pcm = Box::new([0.0; FRAME]);
    for (out, sample) in pcm.iter_mut().zip(data[12..].as_chunks::<2>().0) {
        *out = i16::from_le_bytes(*sample) as f32 / 32768.0;
    }
    Ok(Packet {
        seq: sequence as u16,
        timestamp: sequence.wrapping_mul(FRAME as u32),
        payload: Vec::new(),
        pcm: Some(pcm),
        arrival: Instant::now(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pcm_framing_rejects_foreign_sessions_and_preserves_wrap() {
        let mut data = vec![0; 972];
        data[..4].copy_from_slice(b"PHMC");
        data[4..8].copy_from_slice(&7u32.to_le_bytes());
        data[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        data[12..14].copy_from_slice(&i16::MIN.to_le_bytes());
        let packet = pcm_packet(&data, 7).unwrap();
        assert_eq!(packet.seq, u16::MAX);
        assert_eq!(packet.pcm.unwrap()[0], -1.0);
        assert!(pcm_packet(&data, 8).is_err());
        assert!(pcm_packet(&data[..971], 7).is_err());
    }
}
