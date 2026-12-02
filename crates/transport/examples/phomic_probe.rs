//! Inspect real transport availability. No microphone recording or cloud access.
use anyhow::{Context, Result};
use pocketmic_transport::phomic::{pairing_identity, Receiver};
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

fn main() -> Result<()> {
    let mode = std::env::args()
        .nth(1)
        .context("Pass bluetooth, wifi, or usb")?;
    let (id, code) = pairing_identity();
    let (tx, mut rx) = tokio::sync::mpsc::channel(12);
    let receiver = Receiver::start(
        &mode,
        "PocketMic protocol test".into(),
        id,
        code.clone(),
        tx,
    )?;
    println!(
        "Phomic {mode} pairing code {code}. No protocol encryption. Observing for 60 seconds."
    );
    let until = Instant::now() + Duration::from_secs(60);
    let mut previous = String::new();
    while Instant::now() < until {
        let status = receiver.status.lock().unwrap().clone();
        if previous != status.state {
            println!("{}", serde_json::to_string(&status)?);
            previous = status.state.clone();
        }
        if status.state == "stopped" {
            break;
        }
        while rx.try_recv().is_ok() {}
        std::thread::sleep(Duration::from_millis(50));
    }
    receiver.stop.store(true, Ordering::Release);
    std::thread::sleep(Duration::from_millis(300));
    Ok(())
}
