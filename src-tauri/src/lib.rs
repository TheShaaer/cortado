mod config;
mod engine;
mod platform;
mod state;

use config::{AppConfig, SafePoint};
use platform::{create_platform_adapter, CursorPos, RunningProcess, SafeSpotInspection};
use state::{AppState, EnginePhase, EngineSnapshot};
use std::thread;
use std::time::Duration;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

const TRAY_ID: &str = "cortado-tray";

fn tray_icon_for_phase(phase: EnginePhase) -> Image<'static> {
    let bytes: &[u8] = match phase {
        EnginePhase::Armed | EnginePhase::Acting => {
            include_bytes!("../icons/tray-armed.png")
        }
        EnginePhase::Paused
        | EnginePhase::Locked
        | EnginePhase::OutsideWorkHours
        | EnginePhase::SessionLimitReached => {
            include_bytes!("../icons/tray-paused.png")
        }
        EnginePhase::Dormant => include_bytes!("../icons/tray-dormant.png"),
    };
    Image::from_bytes(bytes).expect("embedded tray PNG must be valid")
}

fn update_tray_for_phase(app: &AppHandle, phase: EnginePhase) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_icon(Some(tray_icon_for_phase(phase)));
        let tooltip = match phase {
            EnginePhase::Dormant => "Cortado — Dormant (waiting for trigger app)",
            EnginePhase::Armed => "Cortado — Armed & monitoring idle time",
            EnginePhase::Acting => "Cortado — Performing safe activity pulse",
            EnginePhase::Paused => "Cortado — Paused manually",
            EnginePhase::OutsideWorkHours => "Cortado — Outside work hours",
            EnginePhase::Locked => "Cortado — Paused (screen locked)",
            EnginePhase::SessionLimitReached => "Cortado — Safety session cap reached",
        };
        let _ = tray.set_tooltip(Some(tooltip));
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.inner.lock().unwrap().config.clone()
}

#[tauri::command]
fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    let clean = config.sanitized();
    clean.save()?;

    // Sync Windows autostart registry cleanly
    let autostart = app.autolaunch();
    if clean.start_with_windows {
        let _ = autostart.enable();
    } else {
        let _ = autostart.disable();
    }

    let snapshot = {
        let mut guard = state.inner.lock().unwrap();
        guard.config = clean.clone();
        guard.next_action_at_secs = clean.compute_next_trigger_secs(0);
        guard.push_log("info", "Settings saved.");
        guard.snapshot()
    };

    let _ = app.emit("engine-state", snapshot);
    Ok(clean)
}

#[tauri::command]
fn get_engine_snapshot(state: State<'_, AppState>) -> EngineSnapshot {
    state.inner.lock().unwrap().snapshot()
}

#[tauri::command]
fn list_running_processes() -> Vec<RunningProcess> {
    let adapter = create_platform_adapter();
    adapter.list_running_processes()
}

#[tauri::command]
fn toggle_pause(app: AppHandle, state: State<'_, AppState>) -> EngineSnapshot {
    let (snapshot, phase) = {
        let mut guard = state.inner.lock().unwrap();
        guard.manual_paused = !guard.manual_paused;
        if guard.manual_paused {
            guard.phase = EnginePhase::Paused;
            guard.push_log("info", "Manually paused.");
        } else {
            guard.push_log("info", "Resumed monitoring.");
        }
        (guard.snapshot(), guard.phase)
    };
    update_tray_for_phase(&app, phase);
    let _ = app.emit("engine-state", &snapshot);
    snapshot
}

#[tauri::command]
fn trigger_test_nudge(state: State<'_, AppState>) {
    state.request_manual_nudge();
}

#[tauri::command]
fn clear_activity_log(app: AppHandle, state: State<'_, AppState>) -> EngineSnapshot {
    let snapshot = {
        let mut guard = state.inner.lock().unwrap();
        guard.activity_log.clear();
        guard.push_log("info", "Activity log cleared.");
        guard.snapshot()
    };
    let _ = app.emit("engine-state", &snapshot);
    snapshot
}

#[tauri::command]
fn get_cursor_position() -> Option<CursorPos> {
    create_platform_adapter().get_cursor_pos()
}

#[tauri::command]
fn inspect_point_safety(x: i32, y: i32) -> SafeSpotInspection {
    create_platform_adapter().inspect_point_safety(x, y)
}

#[tauri::command]
async fn capture_safe_spot_delayed(delay_secs: u64) -> Result<SafeSpotInspection, String> {
    let wait = delay_secs.clamp(1, 10);
    thread::sleep(Duration::from_secs(wait));
    let adapter = create_platform_adapter();
    let pos = adapter
        .get_cursor_pos()
        .ok_or_else(|| "Could not read cursor position.".to_string())?;
    Ok(adapter.inspect_point_safety(pos.x, pos.y))
}

#[tauri::command]
fn save_safe_spot(
    app: AppHandle,
    state: State<'_, AppState>,
    spot: SafePoint,
) -> Result<AppConfig, String> {
    let (clean, snapshot) = {
        let mut guard = state.inner.lock().unwrap();
        guard.config.safe_point = Some(spot.clone());
        let clean = guard.config.clone().sanitized();
        clean.save()?;
        guard.config = clean.clone();
        guard.push_log(
            "info",
            format!("Pinned safe spot saved at ({}, {}).", spot.x, spot.y),
        );
        (clean, guard.snapshot())
    };
    let _ = app.emit("engine-state", snapshot);
    Ok(clean)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_config = AppConfig::load();
    let start_minimized = initial_config.start_minimized_to_tray;
    let app_state = AppState::new(initial_config);

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Focus existing window instead of opening duplicate background instances
            show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(app_state.clone())
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            get_engine_snapshot,
            list_running_processes,
            toggle_pause,
            trigger_test_nudge,
            clear_activity_log,
            get_cursor_position,
            inspect_point_safety,
            capture_safe_spot_delayed,
            save_safe_spot,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            // Build persistent System Tray menu
            let open_item = MenuItem::with_id(app, "open", "Open Cortado", true, None::<&str>)?;
            let pause_item = MenuItem::with_id(
                app,
                "toggle_pause",
                "Pause / Resume (Ctrl+Alt+P)",
                true,
                None::<&str>,
            )?;
            let test_item = MenuItem::with_id(app, "test_nudge", "Run Safe Nudge Now", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Cortado", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &pause_item, &test_item, &sep, &quit_item])?;

            let tray_state = app_state.clone();
            let _tray = TrayIconBuilder::with_id(TRAY_ID)
                .icon(tray_icon_for_phase(EnginePhase::Dormant))
                .tooltip("Cortado — Dormant (waiting for trigger app)")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "toggle_pause" => {
                        let (snap, phase) = {
                            let mut guard = tray_state.inner.lock().unwrap();
                            guard.manual_paused = !guard.manual_paused;
                            let paused = guard.manual_paused;
                            guard.push_log(
                                "info",
                                if paused {
                                    "Paused from system tray."
                                } else {
                                    "Resumed from system tray."
                                },
                            );
                            (guard.snapshot(), guard.phase)
                        };
                        update_tray_for_phase(app, phase);
                        let _ = app.emit("engine-state", snap);
                    }
                    "test_nudge" => tray_state.request_manual_nudge(),
                    "quit" => {
                        tray_state.request_shutdown();
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;

            // Register global emergency Pause/Resume shortcut: Ctrl+Alt+P
            let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyP);
            let shortcut_state = app_state.clone();
            let _ = app.global_shortcut().on_shortcut(shortcut, move |app, _sc, event| {
                if event.state() == ShortcutState::Pressed {
                    let (snap, phase) = {
                        let mut guard = shortcut_state.inner.lock().unwrap();
                        guard.manual_paused = !guard.manual_paused;
                        let paused = guard.manual_paused;
                        guard.push_log(
                            "info",
                            if paused {
                                "Paused via global hotkey (Ctrl+Alt+P)."
                            } else {
                                "Resumed via global hotkey (Ctrl+Alt+P)."
                            },
                        );
                        (guard.snapshot(), guard.phase)
                    };
                    update_tray_for_phase(app, phase);
                    let _ = app.emit("engine-state", snap);
                }
            });

            if start_minimized {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }

            // Spawn the dedicated native OS watcher thread (never throttled by WebView2)
            engine::spawn_engine_thread(handle, app_state.clone(), |app_h, phase| {
                update_tray_for_phase(app_h, phase);
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            // Keep running cleanly in the System Tray when the user clicks the window's X button
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        });

    builder
        .run(tauri::generate_context!())
        .expect("error while running Cortado");
}
