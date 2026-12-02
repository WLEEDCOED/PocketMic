use anyhow::{bail, Result};
use pocketmic_audio::{dsp::Profile, playout::Playout, RATE};
use pocketmic_transport::peer::audio_receiver;
use std::{
    io::{self, BufRead, Write},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use webrtc::peer_connection::{
    configuration::RTCConfiguration, sdp::session_description::RTCSessionDescription,
};

#[tokio::main]
async fn main() -> Result<()> {
    let (send, mut packets) = mpsc::channel(64);
    let cancel = CancellationToken::new();
    let peer = audio_receiver(RTCConfiguration::default(), send, cancel.clone()).await?;
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    let offer = serde_json::from_str::<String>(&line)?;
    peer.set_remote_description(RTCSessionDescription::offer(offer)?)
        .await?;
    let mut gathered = peer.gathering_complete_promise().await;
    peer.set_local_description(peer.create_answer(None).await?)
        .await?;
    tokio::time::timeout(Duration::from_secs(7), gathered.recv()).await?;
    let answer = peer
        .local_description()
        .await
        .ok_or_else(|| anyhow::anyhow!("Missing answer"))?;
    println!("{}", serde_json::to_string(&answer.sdp)?);
    io::stdout().flush()?;

    let mut playout = Playout::new()?;
    let mut clock = tokio::time::interval(Duration::from_millis(10));
    let mut measured = Vec::<f32>::with_capacity(48_000);
    let deadline = tokio::time::sleep(Duration::from_secs(9));
    tokio::pin!(deadline);
    while measured.len() < 24_000 {
        tokio::select! {
            _ = &mut deadline => bail!("Timed out gathering decoded media"),
            Some(packet) = packets.recv() => playout.jitter.push(packet),
            _ = clock.tick() => {
                let pcm = playout.frame(Instant::now(), Profile::Balanced);
                if !measured.is_empty() || pcm.iter().any(|sample| sample.abs() > 0.03) {
                    measured.extend(pcm);
                }
            }
        }
    }
    let coefficient = 2.0 * (std::f64::consts::TAU * 440.0 / f64::from(RATE)).cos();
    let (mut prev, mut prev2, mut power) = (0.0, 0.0, 0.0);
    for sample in &measured {
        let x = f64::from(*sample);
        let next = x + coefficient * prev - prev2;
        prev2 = prev;
        prev = next;
        power += x * x;
    }
    let frequency_share = (prev * prev + prev2 * prev2 - coefficient * prev * prev2) * 2.0
        / (measured.len() as f64 * power);
    println!(
        "{}",
        serde_json::json!({
            "packets": playout.stats().received,
            "frequencyShare": frequency_share,
            "samples": measured.len()
        })
    );
    cancel.cancel();
    peer.close().await?;
    Ok(())
}
