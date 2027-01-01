use crate::config::{normalize_process_name, AppConfig, EffectiveProfile, TriggerApp};
use crate::platform::{create_platform_adapter, RunningProcess};
use crate::state::{AppState, EnginePhase};
use chrono::{Datelike, Local, Timelike};
use rand::Rng;
use std::collections::HashSet;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// Returns all enabled trigger apps currently running.
pub fn find_active_trigger_apps<'a>(
    config: &'a AppConfig,
    processes: &[RunningProcess],
) -> Vec<&'a TriggerApp> {
    let running_norm: HashSet<String> = processes
        .iter()
        .map(|p| normalize_process_name(&p.process_name))
        .collect();

    config
        .trigger_apps
        .iter()
        .filter(|t| t.enabled && running_norm.contains(&normalize_process_name(&t.process_name)))
        .collect()
}

/// Resolve the active profile across all running trigger apps.
/// When multiple trigger apps are open simultaneously, chooses the strictest (shortest) pre-idle target
/// so none of the active trackers time out.
pub fn resolve_effective_profile(
    config: &AppConfig,
    active_apps: &[&TriggerApp],
) -> EffectiveProfile {
    let mut best = config.global_effective_profile();
    let mut best_target = best.compute_next_trigger_secs(0, 0);
    let mut matched_custom = false;

    for app in active_apps {
        let candidate = match &app.profile {
            Some(p) if p.use_custom => EffectiveProfile {
                profile_label: if app.name.is_empty() {
                    app.process_name.clone()
                } else {
                    app.name.clone()
                },
                idle_threshold_secs: p.idle_threshold_secs,
                pre_trigger_buffer_secs: p.pre_trigger_buffer_secs,
                action_mode: p.action_mode.clone(),
                click_count: p.click_count,
                return_cursor: p.return_cursor,
            },
            _ => config.global_effective_profile(),
        };

        let candidate_target = candidate.compute_next_trigger_secs(0, 0);
        if !matched_custom || candidate_target < best_target {
            best = candidate;
            best_target = candidate_target;
            matched_custom = true;
        }
    }

    best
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

            let mut last_synthetic_action: Option<Instant> = None;
            let mut auto_session_started_at: Option<Instant> = None;
            let mut prev_idle_secs: u64 = 0;

            while !state.is_shutting_down() {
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

                let active_apps = find_active_trigger_apps(&config, &cached_processes);
                let active_trigger_names: Vec<String> = active_apps
                    .iter()
                    .map(|t| {
                        if t.name.is_empty() {
                            t.process_name.clone()
                        } else {
                            t.name.clone()
                        }
                    })
                    .collect();

                let effective = resolve_effective_profile(&config, &active_apps);

                let now_local = Local::now();
                let in_work_hours = config.work_schedule.is_within(
                    now_local.weekday(),
                    now_local.hour() as u8,
                    now_local.minute() as u8,
                );

                let idle_secs = adapter.get_idle_duration_ms() / 1000;
                let locked = config.pause_on_lock_screen && adapter.is_session_locked();
                let manual_nudge_requested = state.take_manual_nudge();

                // Detect real physical user activity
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

                let new_phase = if manual_paused {
                    EnginePhase::Paused
                } else if !in_work_hours {
                    auto_session_started_at = None;
                    EnginePhase::OutsideWorkHours
                } else if active_trigger_names.is_empty() {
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

                if new_phase != prev_phase {
                    {
                        let mut guard = state.inner.lock().unwrap();
                        let msg = match new_phase {
                            EnginePhase::Dormant => {
                                "All trigger apps closed — returned to dormant sleep mode."
                                    .to_string()
                            }
                            EnginePhase::Armed => format!(
                                "Armed [{}] — active: {}",
                                effective.profile_label,
                                active_trigger_names.join(", ")
                            ),
                            EnginePhase::Paused => "Paused manually by user.".to_string(),
                            EnginePhase::OutsideWorkHours => {
                                "Outside configured work hours — standing by quietly.".to_string()
                            }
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

                // Clamp current target into effective profile bounds before checking trigger
                let max_possible = effective.compute_next_trigger_secs(config.random_jitter_secs, 0);
                let min_possible = effective.compute_next_trigger_secs(
                    config.random_jitter_secs,
                    config.random_jitter_secs,
                );
                let effective_target = if current_target > max_possible || current_target < min_possible {
                    max_possible
                } else {
                    current_target
                };

                let should_act = manual_nudge_requested
                    || (new_phase == EnginePhase::Armed && idle_secs >= effective_target);

                if should_act && !locked {
                    {
                        let mut guard = state.inner.lock().unwrap();
                        guard.phase = EnginePhase::Acting;
                    }
                    let _ = app_handle.emit("engine-state", state.inner.lock().unwrap().snapshot());

                    let outcome = adapter.perform_safe_action(
                        &effective.action_mode,
                        config.safe_point.as_ref(),
                        effective.click_count,
                        effective.return_cursor,
                    );

                    last_synthetic_action = Some(Instant::now());
                    if outcome.performed && !manual_nudge_requested {
                        auto_session_started_at.get_or_insert_with(Instant::now);
                    }
                    if outcome.yielded_to_user {
                        auto_session_started_at = None;
                    }

                    let jitter = if config.random_jitter_secs > 0 {
                        rng.gen_range(0..=config.random_jitter_secs)
                    } else {
                        0
                    };
                    let next_target =
                        effective.compute_next_trigger_secs(config.random_jitter_secs, jitter);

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

                let snapshot = {
                    let mut guard = state.inner.lock().unwrap();
                    guard.phase = new_phase;
                    guard.active_triggers = active_trigger_names;
                    guard.active_profile_label = effective.profile_label.clone();
                    guard.active_threshold_secs = effective.idle_threshold_secs;
                    guard.idle_secs = idle_secs;
                    guard.os_keep_awake_active = keep_awake_applied;
                    guard.auto_session_elapsed_mins = auto_session_elapsed_mins;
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

            if keep_awake_applied || keep_awake_display_applied {
                adapter.set_execution_keep_awake(false, false);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ActionMode, AppProfile};

    #[test]
    fn active_triggers_and_strictest_profile_win() {
        let cfg = AppConfig {
            idle_threshold_secs: 600,
            pre_trigger_buffer_secs: 45,
            trigger_apps: vec![
                TriggerApp {
                    id: "1".into(),
                    name: "Hubstaff".into(),
                    process_name: "HubstaffClient.exe".into(),
                    enabled: true,
                    profile: Some(AppProfile {
                        use_custom: true,
                        idle_threshold_secs: 300,
                        pre_trigger_buffer_secs: 30,
                        action_mode: ActionMode::MoveOnly,
                        click_count: 1,
                        return_cursor: true,
                    }),
                },
                TriggerApp {
                    id: "2".into(),
                    name: "Teams".into(),
                    process_name: "ms-teams.exe".into(),
                    enabled: true,
                    profile: None,
                },
                TriggerApp {
                    id: "3".into(),
                    name: "DisabledApp".into(),
                    process_name: "notepad.exe".into(),
                    enabled: false,
                    profile: None,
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
                process_name: "ms-teams.exe".into(),
                display_name: "Teams".into(),
                has_window: true,
                pid: 150,
            },
            RunningProcess {
                process_name: "notepad.exe".into(),
                display_name: "Notepad".into(),
                has_window: true,
                pid: 200,
            },
        ];

        let active = find_active_trigger_apps(&cfg, &procs);
        assert_eq!(active.len(), 2);

        let effective = resolve_effective_profile(&cfg, &active);
        assert_eq!(effective.profile_label, "Hubstaff");
        assert_eq!(effective.idle_threshold_secs, 300);
        assert_eq!(effective.action_mode, ActionMode::MoveOnly);
    }
}
