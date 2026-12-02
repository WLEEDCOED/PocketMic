use anyhow::{bail, Context, Result};
use pocketmic_audio::playout::Packet;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;
use webrtc::{
    api::{
        interceptor_registry::register_default_interceptors, media_engine::MediaEngine, APIBuilder,
    },
    ice_transport::{ice_candidate::RTCIceCandidateInit, ice_server::RTCIceServer},
    interceptor::registry::Registry,
    peer_connection::{
        configuration::RTCConfiguration, peer_connection_state::RTCPeerConnectionState,
        policy::ice_transport_policy::RTCIceTransportPolicy,
        sdp::session_description::RTCSessionDescription, RTCPeerConnection,
    },
    rtp_transceiver::rtp_codec::{RTCRtpCodecCapability, RTCRtpCodecParameters, RTPCodecType},
};

use crate::{
    cloud::{Cloud, IceResult, Session},
    phoenix::Channel,
};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerStatus {
    pub state: String,
    pub ice_state: String,
    pub route: Option<String>,
    pub rtt_ms: Option<f64>,
    pub turn_available: bool,
}

impl Default for PeerStatus {
    fn default() -> Self {
        Self {
            state: "waiting_for_phone".into(),
            ice_state: "new".into(),
            route: None,
            rtt_ms: None,
            turn_available: false,
        }
    }
}

#[derive(Deserialize)]
struct Incoming {
    generation: u32,
    from: String,
    kind: String,
    #[serde(default)]
    data: Value,
}

pub async fn audio_receiver(
    config: RTCConfiguration,
    packets: mpsc::Sender<Packet>,
    track_stop: CancellationToken,
) -> Result<RTCPeerConnection> {
    let mut media = MediaEngine::default();
    media.register_codec(
        RTCRtpCodecParameters {
            capability: RTCRtpCodecCapability {
                mime_type: "audio/opus".into(),
                clock_rate: 48000,
                channels: 2,
                sdp_fmtp_line: "minptime=10;useinbandfec=1".into(),
                ..Default::default()
            },
            payload_type: 111,
            ..Default::default()
        },
        RTPCodecType::Audio,
    )?;
    let registry = register_default_interceptors(Registry::new(), &mut media)?;
    let api = APIBuilder::new()
        .with_media_engine(media)
        .with_interceptor_registry(registry)
        .build();
    let peer = api.new_peer_connection(config).await?;
    let track_started = Arc::new(AtomicBool::new(false));
    peer.on_track(Box::new(move |track, _, _| {
        let packets = packets.clone();
        let cancelled = track_stop.clone();
        let started = track_started.clone();
        Box::pin(async move {
            if !track.codec().capability.mime_type.eq_ignore_ascii_case("audio/opus")
                || started.swap(true, Ordering::AcqRel) { return; }
            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = cancelled.cancelled() => break,
                        result = track.read_rtp() => {
                            let Ok((rtp, _)) = result else { break };
                            let _ = packets.try_send(Packet { seq: rtp.header.sequence_number, timestamp: rtp.header.timestamp,
                                payload: rtp.payload.to_vec(), pcm: None, arrival: Instant::now() });
                        }
                    }
                }
            });
        })
    }));
    Ok(peer)
}
pub async fn receive(
    cloud: &Cloud,
    session: &Session,
    packets: mpsc::Sender<Packet>,
    status: watch::Sender<PeerStatus>,
    cancel: CancellationToken,
) -> Result<()> {
    let setup = async {
        let ice: IceResult = cloud
            .post(
                "api/ice/credentials",
                json!({ "id": session.id, "generation": session.generation }),
            )
            .await?;
        let channel = Channel::open(
            cloud,
            session.topic.as_deref().context("Private topic missing")?,
        )
        .await?;
        Ok::<_, anyhow::Error>((ice, channel))
    };
    let (ice, mut channel) = tokio::select! {
        _ = cancel.cancelled() => return Ok(()),
        result = tokio::time::timeout(Duration::from_secs(25), setup) => result.context("Signaling setup timed out")??,
    };
    let track_cancel = cancel.child_token();
    let peer = audio_receiver(
        RTCConfiguration {
            ice_servers: ice
                .ice_servers
                .into_iter()
                .map(|server| RTCIceServer {
                    urls: server.urls,
                    username: server.username.unwrap_or_default(),
                    credential: server.credential.unwrap_or_default(),
                })
                .collect(),
            ice_transport_policy: if session.relay_only {
                RTCIceTransportPolicy::Relay
            } else {
                RTCIceTransportPolicy::All
            },
            ..Default::default()
        },
        packets,
        track_cancel.clone(),
    )
    .await?;
    let (outgoing, incoming) = mpsc::channel(64);
    peer.on_ice_candidate(Box::new(move |candidate| {
        let outgoing = outgoing.clone();
        Box::pin(async move {
            if let Some(candidate) = candidate.and_then(|candidate| candidate.to_json().ok()) {
                let _ = outgoing.try_send(candidate);
            }
        })
    }));

    let flow = signal_loop(
        &peer,
        &mut channel,
        cloud,
        session.generation,
        incoming,
        status,
        ice.turn_available,
    );
    let result = tokio::select! {
        _ = cancel.cancelled() => Ok(()),
        result = flow => result,
    };
    track_cancel.cancel();
    let _ = tokio::time::timeout(Duration::from_secs(2), peer.close()).await;
    let _ = tokio::time::timeout(Duration::from_secs(1), channel.close()).await;
    result
}

fn valid_offer(text: &str) -> bool {
    let mut media = text.lines().filter(|line| line.starts_with("m="));
    text.starts_with("v=0")
        && text.len() <= 32_768
        && media
            .next()
            .is_some_and(|line| line.starts_with("m=audio "))
        && media.next().is_none()
        && text
            .lines()
            .any(|line| line.to_ascii_lowercase().contains(" opus/48000"))
}

#[allow(clippy::too_many_arguments)]
async fn signal_loop(
    peer: &RTCPeerConnection,
    channel: &mut Channel,
    cloud: &Cloud,
    generation: u32,
    mut local_ice: mpsc::Receiver<RTCIceCandidateInit>,
    status: watch::Sender<PeerStatus>,
    turn_available: bool,
) -> Result<()> {
    let make = |kind: &str, data: Value| json!({ "generation": generation, "from": "desktop", "kind": kind, "data": data });
    let mut websocket = tokio::time::interval(Duration::from_secs(20));
    let mut report = tokio::time::interval(Duration::from_secs(2));
    websocket.tick().await;
    let mut offer = None::<String>;
    let mut early = Vec::new();
    let mut remote_candidates = HashSet::new();
    let mut candidates = Vec::new();
    let mut disconnected = None;
    let mut negotiating = None;
    let mut route = None;
    let mut rtt_ms = None;
    loop {
        tokio::select! {
            _ = websocket.tick() => channel.heartbeat(cloud).await?,
            _ = report.tick() => {
                let state = peer.connection_state();
                if matches!(state, RTCPeerConnectionState::Failed | RTCPeerConnectionState::Closed) {
                    bail!("WebRTC connection failed");
                }
                if state == RTCPeerConnectionState::Disconnected {
                    if disconnected.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(12) {
                        bail!("WebRTC connection timed out");
                    }
                } else { disconnected = None; }
                if state == RTCPeerConnectionState::Connected {
                    let stats = serde_json::to_value(peer.get_stats().await).unwrap_or(Value::Null);
                    let measured = selected_pair(&stats);
                    route = measured.0;
                    rtt_ms = measured.1;
                } else if negotiating.is_some_and(|start: Instant| start.elapsed() > Duration::from_secs(30)) {
                    bail!("WebRTC negotiation timed out");
                }
                status.send_replace(PeerStatus {
                    state: if offer.is_none() { "waiting_for_phone".into() } else { state.to_string() },
                    ice_state: peer.ice_connection_state().to_string(), route: route.clone(), rtt_ms, turn_available,
                });
            }
            Some(local) = local_ice.recv() => {
                if candidates.len() < 48 {
                    let data = serde_json::to_value(local)?;
                    candidates.push(data.clone());
                    channel.broadcast(make("ice", data)).await?;
                }
            }
            result = channel.receive() => {
                let Some(message) = result? else { continue };
                let Ok(signal) = serde_json::from_value::<Incoming>(message) else { continue };
                if signal.from != "phone" || signal.generation != generation { continue; }
                match signal.kind.as_str() {
                    "stop" => return Ok(()),
                    "offer" => {
                        let Some(sdp) = signal.data.as_str().filter(|sdp| valid_offer(sdp)) else { continue };
                        if let Some(previous) = &offer {
                            if previous != sdp { continue; }
                        } else {
                            negotiating = Some(Instant::now());
                            peer.set_remote_description(RTCSessionDescription::offer(sdp.to_owned())?).await?;
                            for candidate in early.drain(..) {
                                let _ = peer.add_ice_candidate(candidate).await;
                            }
                            peer.set_local_description(peer.create_answer(None).await?).await?;
                            offer = Some(sdp.to_owned());
                        }
                        if let Some(answer) = peer.local_description().await {
                            channel.broadcast(make("answer", json!(answer.sdp))).await?;
                            for data in &candidates { channel.broadcast(make("ice", data.clone())).await?; }
                        }
                    }
                    "ice" => {
                        let Ok(candidate) = serde_json::from_value::<RTCIceCandidateInit>(signal.data) else { continue };
                        if candidate.candidate.len() > 1024 || !candidate.candidate.starts_with("candidate:")
                            || remote_candidates.len() >= 48 || !remote_candidates.insert(candidate.candidate.clone()) {
                            continue;
                        }
                        if offer.is_some() { let _ = peer.add_ice_candidate(candidate).await; }
                        else { early.push(candidate); }
                    }
                    _ => {}
                }
            }
        }
    }
}

fn selected_pair(stats: &Value) -> (Option<String>, Option<f64>) {
    let Some(reports) = stats.as_object() else {
        return (None, None);
    };
    let Some(pair) = reports.values().find(|entry| {
        let kind = entry["type"].as_str();
        matches!(kind, Some("candidate-pair" | "candidate_pair"))
            && entry["nominated"].as_bool() == Some(true)
            && entry["state"].as_str() == Some("succeeded")
    }) else {
        return (None, None);
    };
    let candidate_type = |key: &str| {
        pair[key]
            .as_str()
            .and_then(|id| reports.get(id))
            .and_then(|entry| entry["candidateType"].as_str())
    };
    let route = candidate_type("localCandidateId")
        .zip(candidate_type("remoteCandidateId"))
        .map(|(local, remote)| {
            if local == "relay" || remote == "relay" {
                "relayed"
            } else {
                "direct"
            }
            .to_owned()
        });
    (
        route,
        pair["currentRoundTripTime"]
            .as_f64()
            .map(|seconds| seconds * 1000.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_video_or_non_opus_offers() {
        let opus = "v=0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\na=rtpmap:111 opus/48000/2\r\n";
        assert!(valid_offer(opus));
        assert!(!valid_offer(&format!(
            "{opus}m=video 9 UDP/TLS/RTP/SAVPF 100\r\n"
        )));
        assert!(!valid_offer("v=0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 0\r\n"));
    }
}
