mod config;
mod engine;
mod platform;
mod state;
mod stats;

use config::{ActionMode, AppConfig, SafePoint};
use platform::{
    create_platform_adapter, CursorPos, DryRunResult, MonitorInfo, RunningProcess,
    SafeSpotInspection,
};
use state::{AppState, EnginePhase, EngineSnapshot};
use stats::AnalyticsReport;
use std::thread;
use std::time::{Duration, Instant};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

const TRAY_ID: &str = "cortado-tray";

fn tray_icon_for_phase(phase: EnginePhase, monochrome: bool) -> Image<'static> {
    if monochrome {
        return Image::from_bytes(include_bytes!("../icons/tray-mono.png"))
            .expect("embedded mono tray PNG must be valid");
    }
    let bytes: &[u8] = match phase {
        EnginePhase::Armed | EnginePhase::Acting | EnginePhase::PresentationOverride => {
            include_bytes!("../icons/tray-armed.png")
        }
        EnginePhase::Paused
        | EnginePhase::Locked
        | EnginePhase::OutsideWorkHours
        | EnginePhase::InBreak
        | EnginePhase::LowBattery
        | EnginePhase::SessionLimitReached => include_bytes!("../icons/tray-paused.png"),
        EnginePhase::Dormant => include_bytes!("../icons/tray-dormant.png"),
    };
    Image::from_bytes(bytes).expect("embedded tray PNG must be valid")
}

fn update_tray_for_phase(app: &AppHandle, phase: EnginePhase, monochrome: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_icon(Some(tray_icon_for_phase(phase, monochrome)));
        let tooltip = match phase {
            EnginePhase::Dormant => "Cortado — Dormant (waiting for trigger app)",
            EnginePhase::Armed => "Cortado — Armed & monitoring idle time",
            EnginePhase::Acting => "Cortado — Performing safe activity pulse",
            EnginePhase::Paused => "Cortado — Paused manually",
            EnginePhase::OutsideWorkHours => "Cortado — Outside work hours",
            EnginePhase::InBreak => "Cortado — Scheduled break active",
            EnginePhase::LowBattery => "Cortado — Paused (low battery)",
            EnginePhase::Locked => "Cortado — Paused (screen locked)",
            EnginePhase::PresentationOverride => "Cortado — Presentation keep-awake active",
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

    let autostart = app.autolaunch();
    if clean.start_with_windows {
        let _ = autostart.enable();
    } else {
        let _ = autostart.disable();
    }

    let (snapshot, phase, mono) = {
        let mut guard = state.inner.lock().unwrap();
        guard.config = clean.clone();
        guard.next_action_at_secs = clean.compute_next_trigger_secs(0);
        guard.push_log("info", "Settings saved.");
        (guard.snapshot(), guard.phase, clean.monochrome_tray_icon)
    };

    update_tray_for_phase(&app, phase, mono);
    let _ = app.emit("engine-state", snapshot);
    Ok(clean)
}

#[tauri::command]
fn export_config_json(state: State<'_, AppState>) -> Result<String, String> {
    let cfg = state.inner.lock().unwrap().config.clone();
    cfg.export_json()
}

#[tauri::command]
fn import_config_json(
    app: AppHandle,
    state: State<'_, AppState>,
    raw: String,
) -> Result<AppConfig, String> {
    let imported = AppConfig::import_json(&raw)?;
    imported.save()?;
    let snapshot = {
        let mut guard = state.inner.lock().unwrap();
        guard.config = imported.clone();
        guard.next_action_at_secs = imported.compute_next_trigger_secs(0);
        guard.push_log("info", "Imported configuration from JSON.");
        guard.snapshot()
    };
    let _ = app.emit("engine-state", snapshot);
    Ok(imported)
}

#[tauri::command]
fn get_engine_snapshot(state: State<'_, AppState>) -> EngineSnapshot {
    state.inner.lock().unwrap().snapshot()
}

#[tauri::command]
fn get_analytics_report(state: State<'_, AppState>, days: u32) -> AnalyticsReport {
    state.inner.lock().unwrap().stats.build_report(days)
}

#[tauri::command]
fn export_report_csv(state: State<'_, AppState>, days: u32) -> String {
    state.inner.lock().unwrap().stats.export_csv(days)
}

#[tauri::command]
fn export_report_markdown(state: State<'_, AppState>, days: u32) -> String {
    state.inner.lock().unwrap().stats.export_markdown(days)
}

#[tauri::command]
fn reset_analytics(app: AppHandle, state: State<'_, AppState>) -> EngineSnapshot {
    let snapshot = {
        let mut guard = state.inner.lock().unwrap();
        guard.stats.clear();
        guard.push_log("info", "Local analytics statistics reset.");
        guard.snapshot()
    };
    let _ = app.emit("engine-state", &snapshot);
    snapshot
}

#[tauri::command]
fn list_running_processes() -> Vec<RunningProcess> {
    let adapter = create_platform_adapter();
    adapter.list_running_processes(true)
}

#[tauri::command]
fn list_monitors() -> Vec<MonitorInfo> {
    create_platform_adapter().list_monitors()
}

#[tauri::command]
fn dry_run_safe_action(
    state: State<'_, AppState>,
    mode: Option<ActionMode>,
) -> DryRunResult {
    let cfg = state.inner.lock().unwrap().config.clone();
    let effective_mode = mode.unwrap_or(cfg.action_mode);
    create_platform_adapter().dry_run_action(
        &effective_mode,
        cfg.safe_point.as_ref(),
        cfg.preferred_monitor_index,
    )
}

#[tauri::command]
fn set_presentation_timer(
    app: AppHandle,
    state: State<'_, AppState>,
    minutes: u64,
) -> EngineSnapshot {
    let (snapshot, phase, mono) = {
        let mut guard = state.inner.lock().unwrap();
        if minutes == 0 {
            guard.presentation_until = None;
            guard.push_log("info", "Presentation keep-awake cancelled.");
        } else {
            let clamped = minutes.min(480);
            guard.presentation_until = Some(Instant::now() + Duration::from_secs(clamped * 60));
            guard.phase = EnginePhase::PresentationOverride;
            guard.push_log(
                "info",
                format!("Presentation keep-awake active for {clamped} minutes."),
            );
        }
        (
            guard.snapshot(),
            guard.phase,
            guard.config.monochrome_tray_icon,
        )
    };
    update_tray_for_phase(&app, phase, mono);
    let _ = app.emit("engine-state", &snapshot);
    snapshot
}

#[tauri::command]
fn toggle_pause(app: AppHandle, state: State<'_, AppState>) -> EngineSnapshot {
    let (snapshot, phase, mono) = {
        let mut guard = state.inner.lock().unwrap();
        guard.manual_paused = !guard.manual_paused;
        let paused = guard.manual_paused;
        if paused {
            guard.phase = EnginePhase::Paused;
            guard.push_log("info", "Manually paused.");
        } else {
            guard.push_log("info", "Resumed monitoring.");
        }
        (
            guard.snapshot(),
            guard.phase,
            guard.config.monochrome_tray_icon,
        )
    };
    update_tray_for_phase(&app, phase, mono);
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
    // QA-03: Never persist an interactive or unverified control as a pinned safe click spot
    let check = create_platform_adapter().inspect_point_safety(spot.x, spot.y);
    if !check.is_safe {
        return Err(format!(
            "Unsafe target at ({}, {}) — {} ({})",
            spot.x, spot.y, check.reason, check.control_type
        ));
    }

    let (clean, snapshot) = {
        let mut guard = state.inner.lock().unwrap();
        guard.config.safe_point = Some(spot.clone());
        let clean = guard.config.clone().sanitized();
        clean.save()?;
        guard.config = clean.clone();
        guard.push_log(
            "info",
            format!("Verified & pinned safe spot at ({}, {}).", spot.x, spot.y),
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
    let initial_mono = initial_config.monochrome_tray_icon;
    let app_state = AppState::new(initial_config);

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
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
            export_config_json,
            import_config_json,
            get_engine_snapshot,
            get_analytics_report,
            export_report_csv,
            export_report_markdown,
            reset_analytics,
            list_running_processes,
            list_monitors,
            dry_run_safe_action,
            set_presentation_timer,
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

            let open_item = MenuItem::with_id(app, "open", "Open Cortado", true, None::<&str>)?;
            let pause_item = MenuItem::with_id(
                app,
                "toggle_pause",
                "Pause / Resume (Ctrl+Alt+P)",
                true,
                None::<&str>,
            )?;
            let pres_item = MenuItem::with_id(
                app,
                "pres_60",
                "Keep Awake 60m (Presentation)",
                true,
                None::<&str>,
            )?;
            let test_item =
                MenuItem::with_id(app, "test_nudge", "Run Safe Nudge Now", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Cortado", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[&open_item, &pause_item, &pres_item, &test_item, &sep, &quit_item],
            )?;

            let tray_state = app_state.clone();
            let _tray = TrayIconBuilder::with_id(TRAY_ID)
                .icon(tray_icon_for_phase(EnginePhase::Dormant, initial_mono))
                .tooltip("Cortado — Dormant (waiting for trigger app)")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "toggle_pause" => {
                        let (snap, phase, mono) = {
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
                            (
                                guard.snapshot(),
                                guard.phase,
                                guard.config.monochrome_tray_icon,
                            )
                        };
                        update_tray_for_phase(app, phase, mono);
                        let _ = app.emit("engine-state", snap);
                    }
                    "pres_60" => {
                        let (snap, mono) = {
                            let mut guard = tray_state.inner.lock().unwrap();
                            guard.presentation_until = Some(Instant::now() + Duration::from_secs(3600));
                            guard.phase = EnginePhase::PresentationOverride;
                            guard.push_log("info", "Presentation keep-awake (60m) started from tray.");
                            (guard.snapshot(), guard.config.monochrome_tray_icon)
                        };
                        update_tray_for_phase(app, EnginePhase::PresentationOverride, mono);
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

            let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyP);
            let shortcut_state = app_state.clone();
            let _ = app.global_shortcut().on_shortcut(shortcut, move |app, _sc, event| {
                if event.state() == ShortcutState::Pressed {
                    let (snap, phase, mono) = {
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
                        (
                            guard.snapshot(),
                            guard.phase,
                            guard.config.monochrome_tray_icon,
                        )
                    };
                    update_tray_for_phase(app, phase, mono);
                    let _ = app.emit("engine-state", snap);
                }
            });

            if start_minimized {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }

            engine::spawn_engine_thread(handle, app_state.clone(), |app_h, phase, mono| {
                update_tray_for_phase(app_h, phase, mono);
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        });

    builder
        .run(tauri::generate_context!())
        .expect("error while running Cortado");
}
