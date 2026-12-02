#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod state;

use state::{Preferences, Shared};
use tauri::menu::MenuBuilder;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_opener::OpenerExt;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
};
use windows_core::Interface;

type Command<T> = Result<T, String>;

fn message(error: anyhow::Error) -> String {
    error.to_string()
}

#[tauri::command]
fn snapshot(state: tauri::State<'_, Shared>) -> state::Snapshot {
    state.snapshot()
}

#[tauri::command]
fn endpoints() -> Command<Vec<pocketmic_audio::windows::Endpoint>> {
    pocketmic_audio::windows::endpoints().map_err(message)
}

#[tauri::command]
async fn test_cable(
    state: tauri::State<'_, Shared>,
    playback_id: String,
    recording_id: String,
) -> Command<pocketmic_audio::windows::CableTest> {
    state.test(playback_id, recording_id).await.map_err(message)
}

#[tauri::command]
async fn create_pairing(state: tauri::State<'_, Shared>) -> Command<()> {
    state.create().await.map_err(message)
}

#[tauri::command]
async fn start_phomic(state: tauri::State<'_, Shared>, mode: String) -> Command<String> {
    state.start_phomic(mode).await.map_err(message)
}

#[tauri::command]
async fn decide(state: tauri::State<'_, Shared>, approve: bool) -> Command<()> {
    state.decide(approve).await.map_err(message)
}

#[tauri::command]
async fn disconnect(state: tauri::State<'_, Shared>) -> Command<()> {
    state.disconnect().await.map_err(message)
}

#[tauri::command]
async fn cloud_health(
    state: tauri::State<'_, Shared>,
) -> Command<pocketmic_transport::cloud::Health> {
    state.cloud()?.health().await.map_err(message)
}

#[tauri::command]
fn save_preferences(
    app: tauri::AppHandle,
    state: tauri::State<'_, Shared>,
    preferences: Preferences,
) -> Command<()> {
    use tauri_plugin_global_shortcut::Shortcut;
    let old = state.snapshot().preferences;
    let mut preferences = preferences.sanitize().map_err(message)?;
    // Endpoint changes are only persisted by the tone test.
    preferences.playback_id = old.playback_id.clone();
    preferences.recording_id = old.recording_id.clone();
    let old_shortcut = old.hotkey.parse::<Shortcut>().ok();
    let next = preferences
        .hotkey
        .parse::<Shortcut>()
        .map_err(|_| "Enter a shortcut such as Ctrl+Shift+M")?;
    if old_shortcut != Some(next) && !state.apply_shortcut(&app, old_shortcut, next) {
        return Err("This global shortcut is unavailable".into());
    }
    let startup = app.autolaunch();
    let startup_changed = old.startup != preferences.startup;
    let restore_hotkey = || {
        if old_shortcut != Some(next) {
            let _ = app.global_shortcut().unregister(next);
            if let Some(old) = old_shortcut {
                let _ = app.global_shortcut().register(old);
            }
        }
    };
    if startup_changed {
        let result = if preferences.startup {
            startup.enable()
        } else {
            startup.disable()
        };
        if result.is_err() {
            restore_hotkey();
            return Err("Windows startup settings were unavailable".into());
        }
    }
    if let Err(error) = state.save(preferences) {
        restore_hotkey();
        if startup_changed {
            let _ = if old.startup {
                startup.enable()
            } else {
                startup.disable()
            };
        }
        return Err(message(error));
    }
    Ok(())
}

#[tauri::command]
fn toggle_mute(state: tauri::State<'_, Shared>) -> Command<()> {
    state.toggle_mute().map_err(message)
}

#[tauri::command]
fn open_help(app: tauri::AppHandle) -> Command<()> {
    app.opener()
        .open_url("https://vb-audio.com/Cable/", None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_diagnostics(state: tauri::State<'_, Shared>, app: tauri::AppHandle) -> Command<String> {
    let path = state.export().map_err(message)?;
    let path = path.to_string_lossy().into_owned();
    let _ = app.opener().reveal_item_in_dir(&path);
    Ok(path)
}

#[tauri::command]
fn emergency_stop(app: tauri::AppHandle, state: tauri::State<'_, Shared>) {
    state.stop_local();
    let state = state.inner().clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = state.disconnect().await {
            let _ = app.emit("pocketmic:notice", error.to_string());
        }
    });
}

fn set_webview_memory(window: &tauri::WebviewWindow, active: bool) {
    let level = if active {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    };
    let _ = window.with_webview(move |webview| {
        // Tauri runs this closure on the WebView's owning UI thread.
        if let Ok(core) = unsafe { webview.controller().CoreWebView2() } {
            if let Ok(memory) = core.cast::<ICoreWebView2_19>() {
                let _ = unsafe { memory.SetMemoryUsageTargetLevel(level) };
            }
        }
    });
}

fn show(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        set_webview_memory(&window, true);
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state() == ShortcutState::Pressed {
                        if let Err(error) = app.state::<Shared>().toggle_mute() {
                            let _ = app.emit("pocketmic:notice", error.to_string());
                        }
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            snapshot,
            endpoints,
            test_cable,
            create_pairing,
            start_phomic,
            decide,
            disconnect,
            cloud_health,
            save_preferences,
            toggle_mute,
            open_help,
            export_diagnostics,
            emergency_stop
        ])
        .setup(|app| {
            let state = Shared::new(app.path().app_config_dir()?, app.handle().clone());
            let prefs = state.snapshot().preferences;
            app.manage(state);
            if let Ok(shortcut) = prefs
                .hotkey
                .parse::<tauri_plugin_global_shortcut::Shortcut>()
            {
                if app.global_shortcut().register(shortcut).is_err() {
                    tracing::warn!("The saved mute shortcut could not be registered");
                }
            }
            let menu = MenuBuilder::new(app)
                .text("open", "Open PocketMic")
                .text("connect", "Connect device")
                .text("mute", "Mute or unmute")
                .text("disconnect", "Disconnect")
                .text("stop", "Emergency stop")
                .text("settings", "Settings")
                .separator()
                .text("quit", "Quit")
                .build()?;
            TrayIconBuilder::with_id("pocketmic")
                .icon(app.default_window_icon().expect("Bundled icon").clone())
                .tooltip("PocketMic")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show(tray.app_handle());
                    }
                })
                .on_menu_event(|app, event| {
                    let state = app.state::<Shared>();
                    match event.id().as_ref() {
                        "open" => show(app),
                        "connect" | "settings" => {
                            show(app);
                            let _ = app.emit("pocketmic:navigate", event.id().as_ref());
                        }
                        "mute" => {
                            let _ = state.toggle_mute();
                        }
                        "stop" => emergency_stop(app.clone(), state),
                        "disconnect" | "quit" => {
                            let quit = event.id().as_ref() == "quit";
                            state.stop_local();
                            let shared = state.inner().clone();
                            let app = app.clone();
                            tauri::async_runtime::spawn(async move {
                                let _ = tokio::time::timeout(
                                    std::time::Duration::from_secs(3),
                                    shared.disconnect(),
                                )
                                .await;
                                if quit {
                                    app.exit(0);
                                }
                            });
                        }
                        _ => {}
                    }
                })
                .build(app)?;
            if !prefs.start_minimized {
                show(app.handle());
            } else if let Some(window) = app.get_webview_window("main") {
                set_webview_memory(&window, false);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(active) = event {
                if let Some(view) = window.app_handle().get_webview_window(window.label()) {
                    set_webview_memory(&view, *active);
                }
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<Shared>();
                if state.snapshot().preferences.minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                    if let Some(view) = window.app_handle().get_webview_window(window.label()) {
                        set_webview_memory(&view, false);
                    }
                } else {
                    api.prevent_close();
                    state.stop_local();
                    let shared = state.inner().clone();
                    let app = window.app_handle().clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = tokio::time::timeout(
                            std::time::Duration::from_secs(3),
                            shared.disconnect(),
                        )
                        .await;
                        app.exit(0);
                    });
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("PocketMic startup failed");
    app.run(|handle, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            handle.state::<Shared>().stop_local();
        }
    });
}
