use crate::audio::{self, AudioSnapshot, AudioStatus};
use anyhow::{bail, Context, Result};
use pocketmic_audio::{
    dsp::{Levels, Settings},
    windows::{self, CableTest},
};
use pocketmic_transport::{
    cloud::{Cloud, Session, SessionResult, State},
    peer::{self, PeerStatus},
};
use qrcode::{render::svg, QrCode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub language: String,
    pub computer_name: String,
    pub minimize_to_tray: bool,
    pub start_minimized: bool,
    pub startup: bool,
    pub hotkey: String,
    pub relay_only: bool,
    pub playback_id: Option<String>,
    pub recording_id: Option<String>,
    pub audio: Settings,
}

fn user_prefers_arabic() -> bool {
    let mut name = [0_u16; 85];
    // The buffer is writable and holds LOCALE_NAME_MAX_LENGTH UTF-16 code units.
    let length = unsafe {
        windows_sys::Win32::Globalization::GetUserDefaultLocaleName(
            name.as_mut_ptr(),
            name.len() as i32,
        )
    };
    length > 2 && name[0..2] == [b'a' as u16, b'r' as u16]
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: if user_prefers_arabic() {
                "ar".into()
            } else {
                "en".into()
            },
            computer_name: "Windows PC".into(),
            minimize_to_tray: true,
            start_minimized: false,
            startup: false,
            hotkey: "Ctrl+Shift+M".into(),
            relay_only: false,
            playback_id: None,
            recording_id: None,
            audio: Settings::default(),
        }
    }
}

impl Preferences {
    pub fn sanitize(mut self) -> Result<Self> {
        let name = self.computer_name.trim();
        if name.is_empty() || name.chars().count() > 36 || name.chars().any(|c| c.is_control()) {
            bail!("Computer name must contain 1 to 36 visible characters");
        }
        if !matches!(self.language.as_str(), "en" | "ar") {
            bail!("Invalid language");
        }
        self.computer_name = name.into();
        self.audio = self.audio.sanitize();
        Ok(self)
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Pairing {
    session: Session,
    code: Option<String>,
    link: Option<String>,
    qr_svg: Option<String>,
}

struct Pipeline {
    stop: Arc<AtomicBool>,
    audio: Arc<AudioStatus>,
    peer: watch::Receiver<PeerStatus>,
    started: Instant,
}

struct Local {
    phomic: Option<pocketmic_transport::phomic::Receiver>,
    pairing: Option<Pairing>,
    cancel: Option<CancellationToken>,
    pipe: Option<Pipeline>,
    test_tone: Option<Arc<AtomicBool>>,
    preferences: Preferences,
    headline: &'static str,
    problem: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub phomic: Option<pocketmic_transport::phomic::Status>,
    pub preferences: Preferences,
    pairing: Option<Pairing>,
    headline: &'static str,
    problem: Option<String>,
    pub peer: Option<PeerStatus>,
    pub audio: Option<AudioSnapshot>,
    levels: Option<Levels>,
    active_seconds: Option<u64>,
    pub cloud_configured: bool,
}

struct Inner {
    path: PathBuf,
    app: tauri::AppHandle,
    state: Mutex<Local>,
    settings: watch::Sender<Settings>,
    operations: tokio::sync::Mutex<()>,
    cloud: Option<Cloud>,
}

#[derive(Clone)]
pub struct Shared(Arc<Inner>);

impl Shared {
    pub fn new(path: PathBuf, app: tauri::AppHandle) -> Self {
        let preferences = fs::read(path.join("preferences.json"))
            .ok()
            .and_then(|data| serde_json::from_slice::<Preferences>(&data).ok())
            .and_then(|prefs| prefs.sanitize().ok())
            .unwrap_or_default();
        let (settings, _) = watch::channel(preferences.audio);
        let cloud = match (
            option_env!("POCKETMIC_APP_URL"),
            option_env!("POCKETMIC_SUPABASE_URL"),
            option_env!("POCKETMIC_SUPABASE_PUBLISHABLE_KEY"),
        ) {
            (Some(app), Some(url), Some(key)) => Cloud::new(app, url, key).ok(),
            _ => None,
        };
        Self(Arc::new(Inner {
            path,
            app,
            state: Mutex::new(Local {
                phomic: None,
                pairing: None,
                cancel: None,
                pipe: None,
                test_tone: None,
                preferences,
                headline: "idle",
                problem: None,
            }),
            settings,
            operations: tokio::sync::Mutex::new(()),
            cloud,
        }))
    }

    pub fn cloud(&self) -> std::result::Result<&Cloud, String> {
        self.0
            .cloud
            .as_ref()
            .ok_or_else(|| "Set the PocketMic cloud build configuration".into())
    }

    pub fn snapshot(&self) -> Snapshot {
        let state = self.0.state.lock().unwrap();
        let pipe = state.pipe.as_ref();
        let mut peer = pipe.map(|pipe| pipe.peer.borrow().clone());
        let phomic = state
            .phomic
            .as_ref()
            .map(|r| r.status.lock().unwrap().clone());
        if let Some(status) = &phomic {
            peer = Some(PeerStatus {
                state: status.state.clone(),
                ice_state: "offline".into(),
                route: Some(format!("Phomic {} · unencrypted", status.mode)),
                rtt_ms: None,
                turn_available: false,
            });
        }
        let active_seconds = pipe
            .filter(|_| peer.as_ref().is_some_and(|p| p.state == "connected"))
            .map(|pipe| pipe.started.elapsed().as_secs());
        Snapshot {
            phomic,
            preferences: state.preferences.clone(),
            pairing: state.pairing.clone(),
            headline: state.headline,
            problem: state.problem.clone(),
            peer,
            cloud_configured: self.0.cloud.is_some(),
            audio: pipe.map(|pipe| pipe.audio.snapshot.lock().unwrap().clone()),
            levels: pipe.map(|pipe| pipe.audio.meter.snapshot()),
            active_seconds,
        }
    }

    fn persist(&self, settings: &Preferences) -> Result<()> {
        fs::create_dir_all(&self.0.path)?;
        let temp = self.0.path.join("preferences.tmp");
        fs::write(&temp, serde_json::to_vec_pretty(settings)?)?;
        fs::rename(&temp, self.0.path.join("preferences.json"))?;
        self.0.settings.send_replace(settings.audio);
        Ok(())
    }

    pub fn save(&self, mut preferences: Preferences) -> Result<()> {
        let mut state = self.0.state.lock().unwrap();
        preferences.playback_id = state.preferences.playback_id.clone();
        preferences.recording_id = state.preferences.recording_id.clone();
        preferences.audio.mute = state.preferences.audio.mute;
        self.persist(&preferences)?;
        state.preferences = preferences;
        Ok(())
    }

    pub fn toggle_mute(&self) -> Result<()> {
        let mut local = self.0.state.lock().unwrap();
        let mut prefs = local.preferences.clone();
        prefs.audio.mute = !prefs.audio.mute;
        self.persist(&prefs)?;
        local.preferences = prefs;
        Ok(())
    }

    pub fn apply_shortcut(
        &self,
        app: &tauri::AppHandle,
        previous: Option<Shortcut>,
        next: Shortcut,
    ) -> bool {
        let plugin = app.global_shortcut();
        if plugin.register(next).is_err() {
            return false;
        }
        if let Some(previous) = previous {
            if plugin.unregister(previous).is_err() {
                let _ = plugin.unregister(next);
                return false;
            }
        }
        true
    }

    pub async fn test(&self, output: String, input: String) -> Result<CableTest> {
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut local = self.0.state.lock().unwrap();
            if local.pairing.is_some() || local.phomic.is_some() || local.test_tone.is_some() {
                bail!("Disconnect before testing the virtual microphone");
            }
            local.test_tone = Some(stop.clone());
        }
        let (playback, recording) = (output.clone(), input.clone());
        let worker_stop = stop.clone();
        let result = tokio::task::spawn_blocking(move || {
            windows::test_cable(&playback, &recording, worker_stop)
        })
        .await;
        let mut local = self.0.state.lock().unwrap();
        local.test_tone = None;
        let measured = result??;
        if stop.load(Ordering::Acquire) {
            bail!("Virtual microphone test cancelled");
        }
        let mut prefs = local.preferences.clone();
        prefs.playback_id = Some(output);
        prefs.recording_id = Some(input);
        self.persist(&prefs)?;
        local.preferences = prefs;
        Ok(measured)
    }

    pub fn stop_local(&self) {
        let mut local = self.0.state.lock().unwrap();
        if let Some(receiver) = local.phomic.take() {
            receiver.stop.store(true, Ordering::Release);
        }
        if let Some(cancel) = local.cancel.take() {
            cancel.cancel();
        }
        if let Some(pipe) = local.pipe.take() {
            pipe.stop.store(true, Ordering::Release);
        }
        if let Some(test_tone) = local.test_tone.as_ref() {
            test_tone.store(true, Ordering::Release);
        }
        local.headline = "idle";
    }

    pub async fn start_phomic(&self, mode: String) -> Result<String> {
        if self.0.state.lock().unwrap().test_tone.is_some() {
            bail!("Wait for the virtual microphone test");
        }
        let previous = self.0.state.lock().unwrap().phomic.clone();
        // Local mode startup remains available when the cloud cannot be reached.
        self.stop_local();
        let _operation = self.0.operations.lock().await;
        self.0.state.lock().unwrap().pairing = None;
        let cancel = CancellationToken::new();
        self.0.state.lock().unwrap().cancel = Some(cancel.clone());
        if let Some(previous) = previous {
            tokio::task::spawn_blocking(move || {
                let until = Instant::now() + Duration::from_secs(3);
                while previous.status.lock().unwrap().state != "stopped" && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(30));
                }
            })
            .await?;
        }
        if cancel.is_cancelled() {
            bail!("Phomic startup cancelled");
        }
        let prefs = self.snapshot().preferences;
        let endpoint = prefs
            .playback_id
            .context("Verify VB-CABLE in Setup first")?;
        let present = windows::endpoints()?;
        if !present
            .iter()
            .any(|e| e.cable_hint && !e.is_capture && e.id == endpoint)
        {
            bail!("Verified VB-CABLE output is unavailable");
        }
        let (generated_id, code) = pocketmic_transport::phomic::pairing_identity();
        let identity_path = self.0.path.join("phomic-id.txt");
        let id = fs::read_to_string(&identity_path)
            .ok()
            .filter(|id| id.len() == 8 && id.bytes().all(|c| c.is_ascii_hexdigit()))
            .unwrap_or(generated_id);
        fs::create_dir_all(&self.0.path)?;
        fs::write(identity_path, &id)?;
        let (tx, rx) = mpsc::channel(12);
        let audio = Arc::new(AudioStatus::default());
        let receiver = pocketmic_transport::phomic::Receiver::start(
            &mode,
            prefs.computer_name,
            id,
            code.clone(),
            tx,
        )?;
        let stop = receiver.stop.clone();
        if let Err(error) = audio::start(
            endpoint,
            rx,
            self.0.settings.subscribe(),
            stop.clone(),
            Some(receiver.silent.clone()),
            audio.clone(),
        ) {
            stop.store(true, Ordering::Release);
            return Err(error.into());
        }
        let (_, peer_watch) = watch::channel(PeerStatus::default());
        let mut local = self.0.state.lock().unwrap();
        local.phomic = Some(receiver);
        local.pipe = Some(Pipeline {
            stop,
            audio,
            peer: peer_watch,
            started: Instant::now(),
        });
        local.problem = None;
        Ok(code)
    }

    pub async fn create(&self) -> Result<()> {
        let _operation = self.0.operations.lock().await;
        let cloud = self
            .0
            .cloud
            .as_ref()
            .context("Set the PocketMic cloud build configuration")?;
        let preferences = self.snapshot().preferences;
        let present = windows::endpoints()?;
        if !present.iter().any(|e| {
            e.cable_hint && !e.is_capture && Some(&e.id) == preferences.playback_id.as_ref()
        }) || !present.iter().any(|e| {
            e.cable_hint && e.is_capture && Some(&e.id) == preferences.recording_id.as_ref()
        }) {
            bail!("Verify both virtual microphone endpoints in Setup first");
        }
        if self.0.state.lock().unwrap().test_tone.is_some() {
            bail!("Wait for the virtual microphone test");
        }
        self.stop_local();
        let cancel = CancellationToken::new();
        {
            let mut local = self.0.state.lock().unwrap();
            local.cancel = Some(cancel.clone());
            local.headline = "creating";
            local.problem = None;
        }
        let request = cloud.post::<SessionResult>(
            "api/pairing/create",
            json!({ "name": preferences.computer_name, "relayOnly": preferences.relay_only }),
        );
        let result = tokio::select! {
            _ = cancel.cancelled() => return Ok(()),
            response = request => response,
        };
        let received = match result {
            Ok(value) => value,
            Err(error) => {
                let mut local = self.0.state.lock().unwrap();
                local.headline = "idle";
                local.problem = Some(error.to_string());
                local.cancel = None;
                return Err(error);
            }
        };
        let link = cloud.pairing_link(received.qr.as_deref().context("Pairing token missing")?)?;
        let qr = QrCode::new(link.as_bytes())?
            .render::<svg::Color>()
            .min_dimensions(240, 240)
            .dark_color(svg::Color("#0C1612"))
            .light_color(svg::Color("#FFFFFF"))
            .build();
        let id = received.session.id.clone();
        {
            let mut local = self.0.state.lock().unwrap();
            if cancel.is_cancelled() {
                return Ok(());
            }
            local.pairing = Some(Pairing {
                session: received.session,
                code: received.code,
                link: Some(link),
                qr_svg: Some(qr),
            });
            local.headline = "waiting";
        }
        let shared = self.clone();
        tauri::async_runtime::spawn(async move { shared.supervise(id, cancel).await });
        Ok(())
    }

    pub async fn decide(&self, approve: bool) -> Result<()> {
        let _operation = self.0.operations.lock().await;
        let id = self
            .snapshot()
            .pairing
            .context("Pairing session missing")?
            .session
            .id;
        let cloud = self.0.cloud.as_ref().context("Cloud not configured")?;
        let route = if approve {
            "api/pairing/approve"
        } else {
            "api/pairing/reject"
        };
        let result: SessionResult = cloud.post(route, json!({ "id": id })).await?;
        self.update_session(result.session);
        Ok(())
    }

    pub async fn disconnect(&self) -> Result<()> {
        self.stop_local();
        let _operation = self.0.operations.lock().await;
        let pairing = self.0.state.lock().unwrap().pairing.take();
        if let Some(pairing) = pairing {
            if let Some(cloud) = &self.0.cloud {
                cloud
                    .post::<SessionResult>(
                        "api/session/revoke",
                        json!({ "id": pairing.session.id }),
                    )
                    .await?;
            }
        }
        Ok(())
    }

    fn update_session(&self, session: Session) {
        let mut local = self.0.state.lock().unwrap();
        let Some(pairing) = local
            .pairing
            .as_mut()
            .filter(|p| p.session.id == session.id)
        else {
            return;
        };
        if session.generation < pairing.session.generation
            || matches!(
                (pairing.session.state.clone(), session.state.clone()),
                (State::Pending, State::Waiting)
                    | (
                        State::Approved | State::Rejected | State::Revoked | State::Expired,
                        State::Pending | State::Waiting
                    )
            )
        {
            return;
        }
        if session.state != State::Waiting {
            pairing.code = None;
            pairing.link = None;
            pairing.qr_svg = None;
        }
        pairing.session = session;
        local.headline = match pairing.session.state {
            State::Waiting => "waiting",
            State::Pending => "pending",
            State::Approved => "approved",
            State::Revoked => "revoked",
            State::Rejected => "rejected",
            State::Expired => "expired",
        };
    }

    async fn supervise(&self, id: String, cancel: CancellationToken) {
        let Some(cloud) = self.0.cloud.as_ref() else {
            return;
        };
        let mut last_success = Instant::now();
        let mut active: Option<(u32, CancellationToken, tokio::task::JoinHandle<()>)> = None;
        let mut delay = Duration::from_millis(250);
        let mut was_live = false;
        let mut live_since = None;
        loop {
            let result = tokio::select! {
                _ = cancel.cancelled() => break,
                response = async {
                    tokio::time::sleep(delay).await;
                    cloud.post::<SessionResult>("api/session/heartbeat", json!({"id": id})).await
                } => response,
            };
            let Ok(result) = result else {
                if last_success.elapsed() > Duration::from_secs(16) {
                    let mut local = self.0.state.lock().unwrap();
                    local.problem = Some("The session lease could not be renewed".into());
                    local.headline = "ended";
                    break;
                }
                delay = Duration::from_secs(2);
                continue;
            };
            last_success = Instant::now();
            self.update_session(result.session);
            let snapshot = self.snapshot();
            let Some(pairing) = snapshot.pairing.filter(|p| p.session.id == id) else {
                break;
            };
            let session = pairing.session;
            if matches!(
                session.state,
                State::Revoked | State::Rejected | State::Expired
            ) {
                break;
            }
            delay = Duration::from_millis(if session.state == State::Approved {
                5500
            } else {
                2300
            });
            if session.state != State::Approved {
                continue;
            }
            if active
                .as_ref()
                .is_none_or(|(generation, _, _)| *generation != session.generation)
            {
                if let Some((_, token, task)) = active.take() {
                    token.cancel();
                    let _ = task.await;
                }
                if cancel.is_cancelled() {
                    break;
                }
                let Some(endpoint) = snapshot.preferences.playback_id else {
                    break;
                };
                let token = cancel.child_token();
                let worker_token = token.clone();
                let generation = session.generation;
                let shared = self.clone();
                active = Some((
                    generation,
                    token,
                    tokio::spawn(
                        async move { shared.pipeline(session, endpoint, worker_token).await },
                    ),
                ));
            }
            let live = snapshot.peer.is_some_and(|p| p.state == "connected");
            if live != was_live {
                was_live = live;
                let arabic = snapshot.preferences.language == "ar";
                let text = match (live, arabic) {
                    (true, false) => "Phone microphone connected",
                    (false, false) => "Phone microphone disconnected",
                    (true, true) => "تم توصيل ميكروفون الهاتف",
                    (false, true) => "تم فصل ميكروفون الهاتف",
                };
                let _ = self
                    .0
                    .app
                    .notification()
                    .builder()
                    .title("PocketMic")
                    .body(text)
                    .show();
                live_since = live.then(Instant::now);
            }
            if let Some(since) = live_since {
                if let Some(pipe) = self.0.state.lock().unwrap().pipe.as_mut() {
                    pipe.started = since;
                }
            }
        }
        if let Some((_, token, task)) = active {
            token.cancel();
            let _ = task.await;
        }
        if !cancel.is_cancelled() && was_live {
            let text = if self.snapshot().preferences.language == "ar" {
                "تم فصل ميكروفون الهاتف"
            } else {
                "Phone microphone disconnected"
            };
            let _ = self
                .0
                .app
                .notification()
                .builder()
                .title("PocketMic")
                .body(text)
                .show();
        }
    }

    async fn pipeline(&self, session: Session, endpoint: String, cancel: CancellationToken) {
        let Some(cloud) = self.0.cloud.as_ref() else {
            return;
        };
        let (tx, rx) = mpsc::channel(96);
        let (peer_state, peer_watch) = watch::channel(PeerStatus::default());
        let audio = Arc::new(AudioStatus::default());
        let stop = Arc::new(AtomicBool::new(false));
        let worker = match audio::start(
            endpoint,
            rx,
            self.0.settings.subscribe(),
            stop.clone(),
            None,
            audio.clone(),
        ) {
            Ok(worker) => worker,
            Err(_) => {
                self.0.state.lock().unwrap().problem =
                    Some("Could not start the audio thread".into());
                return;
            }
        };
        {
            let mut local = self.0.state.lock().unwrap();
            if cancel.is_cancelled() {
                stop.store(true, Ordering::Release);
                return;
            }
            local.pipe = Some(Pipeline {
                stop: stop.clone(),
                audio,
                peer: peer_watch,
                started: Instant::now(),
            });
            local.problem = None;
        }
        let result = peer::receive(cloud, &session, tx, peer_state, cancel.clone()).await;
        stop.store(true, Ordering::Release);
        let _ = tokio::task::spawn_blocking(move || worker.join()).await;
        let mut state = self.0.state.lock().unwrap();
        if state
            .pipe
            .as_ref()
            .is_some_and(|pipe| Arc::ptr_eq(&pipe.stop, &stop))
        {
            state.pipe = None;
        }
        if !cancel.is_cancelled() {
            if let Err(error) = result {
                tracing::warn!("WebRTC session ended");
                state.problem = Some(error.to_string());
            }
        }
    }

    pub fn export(&self) -> Result<PathBuf> {
        let s = self.snapshot();
        let path = self.0.path.join("pocketmic-diagnostics.json");
        fs::create_dir_all(&self.0.path)?;
        fs::write(
            &path,
            serde_json::to_vec_pretty(&json!({
                "version": env!("CARGO_PKG_VERSION"), "configured": s.cloud_configured,
                "status": s.headline, "peer": s.peer, "audio": s.audio,
                "endpointVerified": s.preferences.playback_id.is_some() && s.preferences.recording_id.is_some()
            }))?,
        )?;
        Ok(path)
    }
}
