use crate::config::{normalize_process_name, AppConfig};
use crate::platform::{create_platform_adapter, RunningProcess};
use crate::state::{AppState, EnginePhase};
use rand::Rng;
use std::collections::HashSet;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// Check which configured enabled trigger apps are currently running.
pub fn find_active_triggers(config: &AppConfig, processes: &[RunningProcess]) -> Vec<String> {
    let running_norm: HashSet<String> = processes
        .iter()
        .map(|p| normalize_process_name(&p.process_name))
        .collect();

    config
        .trigger_apps
        .iter()
        .filter(|t| t.enabled && running_norm.contains(&normalize_process_name(&t.process_name)))
        .map(|t| {
            if t.name.is_empty() {
                t.process_name.clone()
            } else {
                t.name.clone()
            }
        })
        .collect()
}

/// Spawn the dedicated native OS monitoring thread.
/// Running on a real OS thread ensures Windows/WebView2 background throttling NEVER affects timers.
pub fn spawn_engine_thread<F>(app_handle: AppHandle, state: AppState, on_phase_change: F)
where
    F: Fn(&AppHandle, EnginePhase) + Send + 'static,
{
    let _ = thread::Builder::new()
        .name("cortado-engine".to_string())
        .spawn(move || {
            let adapter = create_platform_adapter();
            let eco_qos_disabled = adapter.apply_process_anti_throttle();

            {
                let mut guard = state.inner.lock().unwrap();
                guard.os_eco_qos_disabled = eco_qos_disabled;
                if eco_qos_disabled {
                    guard.push_log(
                        "info",
                        "OS power throttling (EcoQoS) disabled for reliable background ticks.",
                    );
                }
            }

            let mut rng = rand::thread_rng();
            let mut last_proc_scan = Instant::now() - Duration::from_secs(10);
            let mut cached_processes: Vec<RunningProcess> = Vec::new();
            let mut prev_phase = EnginePhase::Dormant;
            let mut keep_awake_applied = false;
            let mut keep_awake_display_applied = false;

            // Tracks real human presence vs our own synthetic nudges (for Max Auto-Session Cap)
            let mut last_synthetic_action: Option<Instant> = None;
            let mut auto_session_started_at: Option<Instant> = None;
            let mut prev_idle_secs: u64 = 0;

            while !state.is_shutting_down() {
                // Refresh running processes every 2 seconds (very low CPU)
                if last_proc_scan.elapsed() >= Duration::from_secs(2) {
                    cached_processes = adapter.list_running_processes();
                    last_proc_scan = Instant::now();
                }

                let (config, manual_paused, current_target) = {
                    let guard = state.inner.lock().unwrap();
                    (
                        guard.config.clone(),
                        guard.manual_paused,
                        guard.next_action_at_secs,
                    )
                };

                let active_triggers = find_active_triggers(&config, &cached_processes);
                let idle_secs = adapter.get_idle_duration_ms() / 1000;
                let locked = config.pause_on_lock_screen && adapter.is_session_locked();
                let manual_nudge_requested = state.take_manual_nudge();

                // Detect real physical user activity (idle reset outside our synthetic nudge window)
                let within_synthetic_window = last_synthetic_action
                    .map(|t| t.elapsed() < Duration::from_secs(4))
                    .unwrap_or(false);

                if idle_secs + 2 < prev_idle_secs && !within_synthetic_window {
                    if auto_session_started_at.is_some() {
                        let mut guard = state.inner.lock().unwrap();
                        guard.push_log(
                            "info",
                            "Real user input detected — reset automatic session guard.",
                        );
                    }
                    auto_session_started_at = None;
                }
                prev_idle_secs = idle_secs;

                let auto_session_elapsed_mins = auto_session_started_at
                    .map(|t| t.elapsed().as_secs() / 60)
                    .unwrap_or(0);

                let session_limit_hit = config.max_auto_session_mins > 0
                    && auto_session_elapsed_mins >= config.max_auto_session_mins;

                // Determine current engine phase
                let new_phase = if manual_paused {
                    EnginePhase::Paused
                } else if active_triggers.is_empty() {
                    auto_session_started_at = None;
                    EnginePhase::Dormant
                } else if locked {
                    EnginePhase::Locked
                } else if session_limit_hit {
                    EnginePhase::SessionLimitReached
                } else {
                    EnginePhase::Armed
                };

                // Manage Windows SetThreadExecutionState cleanly on transitions
                let want_keep_awake =
                    new_phase == EnginePhase::Armed && config.keep_system_awake_when_armed;
                let want_display = want_keep_awake && config.keep_display_awake_when_armed;

                if want_keep_awake != keep_awake_applied
                    || want_display != keep_awake_display_applied
                {
                    let ok = adapter.set_execution_keep_awake(want_keep_awake, want_display);
                    keep_awake_applied = want_keep_awake && ok;
                    keep_awake_display_applied = want_display && ok;
                }

                // Log phase transitions & update tray icon
                if new_phase != prev_phase {
                    {
                        let mut guard = state.inner.lock().unwrap();
                        let msg = match new_phase {
                            EnginePhase::Dormant => {
                                "All trigger apps closed — returned to dormant sleep mode."
                                    .to_string()
                            }
                            EnginePhase::Armed => format!(
                                "Armed automatically — detected: {}",
                                active_triggers.join(", ")
                            ),
                            EnginePhase::Paused => "Paused manually by user.".to_string(),
                            EnginePhase::Locked => {
                                "Screen locked — paused safely until unlocked.".to_string()
                            }
                            EnginePhase::SessionLimitReached => format!(
                                "Safety cap reached ({}m without real input) — auto-paused.",
                                config.max_auto_session_mins
                            ),
                            EnginePhase::Acting => "Performing safe activity pulse.".to_string(),
                        };
                        guard.push_log("info", msg);
                    }
                    on_phase_change(&app_handle, new_phase);
                    prev_phase = new_phase;
                }

                // Check if it's time to trigger a safe action (either Armed + threshold met, or manual test)
                let should_act =
                    manual_nudge_requested || (new_phase == EnginePhase::Armed && idle_secs >= current_target);

                if should_act && !locked {
                    {
                        let mut guard = state.inner.lock().unwrap();
                        guard.phase = EnginePhase::Acting;
                    }
                    let _ = app_handle.emit("engine-state", state.inner.lock().unwrap().snapshot());

                    let outcome = adapter.perform_safe_action(
                        &config.action_mode,
                        config.safe_point.as_ref(),
                        config.click_count,
                        config.return_cursor,
                    );

                    last_synthetic_action = Some(Instant::now());
                    if outcome.performed && !manual_nudge_requested {
                        auto_session_started_at.get_or_insert_with(Instant::now);
                    }
                    if outcome.yielded_to_user {
                        auto_session_started_at = None;
                    }

                    // Pick next randomized pre-idle target for natural cadence
                    let jitter = if config.random_jitter_secs > 0 {
                        rng.gen_range(0..=config.random_jitter_secs)
                    } else {
                        0
                    };
                    let next_target = config.compute_next_trigger_secs(jitter);

                    let mut guard = state.inner.lock().unwrap();
                    if outcome.performed {
                        guard.nudges_today = guard.nudges_today.saturating_add(1);
                    }
                    guard.last_action_summary = Some(outcome.summary.clone());
                    guard.next_action_at_secs = next_target;
                    let level = if outcome.yielded_to_user {
                        "warn"
                    } else if outcome.performed {
                        "success"
                    } else {
                        "warn"
                    };
                    guard.push_log(level, outcome.summary);
                    guard.phase = new_phase;
                }

                // Update snapshot and broadcast to frontend UI
                let snapshot = {
                    let mut guard = state.inner.lock().unwrap();
                    guard.phase = new_phase;
                    guard.active_triggers = active_triggers;
                    guard.idle_secs = idle_secs;
                    guard.os_keep_awake_active = keep_awake_applied;
                    guard.auto_session_elapsed_mins = auto_session_elapsed_mins;
                    // Re-sync next_action_at_secs if user changed threshold/buffer settings
                    let max_possible = config.compute_next_trigger_secs(0);
                    let min_possible = config.compute_next_trigger_secs(config.random_jitter_secs);
                    if guard.next_action_at_secs > max_possible
                        || guard.next_action_at_secs < min_possible
                    {
                        guard.next_action_at_secs = max_possible;
                    }
                    guard.snapshot()
                };

                let _ = app_handle.emit("engine-state", snapshot);
                thread::sleep(Duration::from_secs(1));
            }

            // Cleanly release Windows execution state on exit
            if keep_awake_applied || keep_awake_display_applied {
                adapter.set_execution_keep_awake(false, false);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::TriggerApp;

    #[test]
    fn active_triggers_matches_case_and_exe_suffix() {
        let cfg = AppConfig {
            trigger_apps: vec![
                TriggerApp {
                    id: "1".into(),
                    name: "Hubstaff".into(),
                    process_name: "HubstaffClient.exe".into(),
                    enabled: true,
                },
                TriggerApp {
                    id: "2".into(),
                    name: "DisabledApp".into(),
                    process_name: "notepad.exe".into(),
                    enabled: false,
                },
            ],
            ..Default::default()
        };

        let procs = vec![
            RunningProcess {
                process_name: "hubstaffclient.EXE".into(),
                display_name: "Hubstaff".into(),
                has_window: true,
                pid: 100,
            },
            RunningProcess {
                process_name: "notepad.exe".into(),
                display_name: "Notepad".into(),
                has_window: true,
                pid: 200,
            },
        ];

        let active = find_active_triggers(&cfg, &procs);
        assert_eq!(active, vec!["Hubstaff".to_string()]);
    }
}
