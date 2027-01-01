use crate::config::{
    normalize_process_name, ActionMode, AppConfig, EffectiveProfile, ScheduleStatus, TriggerApp,
};
use crate::platform::{create_platform_adapter, RunningProcess};
use crate::state::{ActiveTriggerInfo, AppState, EnginePhase};
use chrono::{Datelike, Local, Timelike};
use rand::Rng;
use std::collections::HashSet;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// Returns all enabled trigger apps currently matching running/frontmost rules.
pub fn find_active_trigger_apps<'a>(
    config: &'a AppConfig,
    processes: &[RunningProcess],
    foreground_process: Option<&str>,
) -> Vec<&'a TriggerApp> {
    let running_norm: HashSet<String> = processes
        .iter()
        .map(|p| normalize_process_name(&p.process_name))
        .collect();
    let fg_norm = foreground_process.map(normalize_process_name);

    config
        .trigger_apps
        .iter()
        .filter(|t| {
            if !t.enabled {
                return false;
            }
            let target = normalize_process_name(&t.process_name);
            if !running_norm.contains(&target) {
                return false;
            }
            if t.only_when_frontmost {
                fg_norm.as_deref() == Some(target.as_str())
            } else {
                true
            }
        })
        .collect()
}

/// Resolve the active profile across all running trigger apps (strictest/shortest timeout wins).
pub fn resolve_effective_profile(
    config: &AppConfig,
    active_apps: &[&TriggerApp],
) -> EffectiveProfile {
    let mut best = config.global_effective_profile();
    let mut best_target = best.compute_next_trigger_secs(0, 0);
    let mut matched = false;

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
        if !matched || candidate_target < best_target {
            best = candidate;
            best_target = candidate_target;
            matched = true;
        }
    }

    best
}

/// Deterministic guard precedence decision table (QA-05):
/// Manual Pause > Screen Locked > Low Battery > Presentation Timer > Schedule (Off Hours / Break) > Dormant > Session Cap > Armed.
pub fn resolve_engine_phase(
    manual_paused: bool,
    locked: bool,
    low_battery: bool,
    presentation_remaining_secs: u64,
    schedule_status: ScheduleStatus,
    has_active_triggers: bool,
    session_limit_hit: bool,
) -> EnginePhase {
    if manual_paused {
        EnginePhase::Paused
    } else if locked {
        EnginePhase::Locked
    } else if low_battery {
        EnginePhase::LowBattery
    } else if presentation_remaining_secs > 0 {
        EnginePhase::PresentationOverride
    } else if schedule_status == ScheduleStatus::OutsideWorkHours {
        EnginePhase::OutsideWorkHours
    } else if schedule_status == ScheduleStatus::InBreak {
        EnginePhase::InBreak
    } else if !has_active_triggers {
        EnginePhase::Dormant
    } else if session_limit_hit {
        EnginePhase::SessionLimitReached
    } else {
        EnginePhase::Armed
    }
}

pub fn spawn_engine_thread<F>(app_handle: AppHandle, state: AppState, on_phase_change: F)
where
    F: Fn(&AppHandle, EnginePhase, bool) + Send + 'static,
{
    let _ = thread::Builder::new()
        .name("cortado-engine".to_string())
        .spawn(move || {
            let adapter = create_platform_adapter();
            let _ = adapter.apply_process_anti_throttle();
            let mut eco_qos_disabled = adapter.is_process_anti_throttle_active();

            {
                let mut guard = state.inner.lock().unwrap();
                guard.os_eco_qos_disabled = eco_qos_disabled;
                if eco_qos_disabled {
                    guard.push_log(
                        "info",
                        "OS power throttling (EcoQoS) verified disabled via GetProcessInformation.",
                    );
                }
            }

            let mut rng = rand::thread_rng();
            let mut last_proc_scan = Instant::now() - Duration::from_secs(10);
            let mut last_env_scan = Instant::now() - Duration::from_secs(10);
            let mut cached_processes: Vec<RunningProcess> = Vec::new();
            let mut cached_meeting = false;
            let mut cached_power = adapter.get_power_status();
            let mut prev_phase = EnginePhase::Dormant;
            let mut prev_mono = false;
            let mut keep_awake_applied = false;
            let mut keep_awake_display_applied = false;

            let mut last_synthetic_action: Option<Instant> = None;
            let mut auto_session_started_at: Option<Instant> = None;
            let mut prev_idle_secs: u64 = 0;
            let mut armed_seconds_accum: u32 = 0;
            let mut pre_cap_logged = false;

            while !state.is_shutting_down() {
                if last_proc_scan.elapsed() >= Duration::from_secs(2) {
                    cached_processes = adapter.list_running_processes(false);
                    last_proc_scan = Instant::now();
                }

                if last_env_scan.elapsed() >= Duration::from_secs(5) {
                    cached_power = adapter.get_power_status();
                    cached_meeting = adapter.is_meeting_media_active();
                    eco_qos_disabled = adapter.is_process_anti_throttle_active();
                    last_env_scan = Instant::now();
                }

                let (config, manual_paused, current_target, presentation_rem) = {
                    let mut guard = state.inner.lock().unwrap();
                    let rem = guard.presentation_remaining_secs();
                    if rem == 0 && guard.presentation_until.is_some() {
                        guard.presentation_until = None;
                        guard.push_log("info", "Quick presentation keep-awake timer completed.");
                    }
                    (
                        guard.config.clone(),
                        guard.manual_paused,
                        guard.next_action_at_secs,
                        rem,
                    )
                };

                let fg_proc = if config.trigger_apps.iter().any(|a| a.only_when_frontmost) {
                    adapter.get_foreground_process_name()
                } else {
                    None
                };

                let active_apps =
                    find_active_trigger_apps(&config, &cached_processes, fg_proc.as_deref());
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
                let active_trigger_items: Vec<ActiveTriggerInfo> = active_apps
                    .iter()
                    .map(|t| ActiveTriggerInfo {
                        name: if t.name.is_empty() {
                            t.process_name.clone()
                        } else {
                            t.name.clone()
                        },
                        process_name: t.process_name.clone(),
                        icon_data_url: t.icon_data_url.clone(),
                    })
                    .collect();

                let effective = resolve_effective_profile(&config, &active_apps);

                let now_local = Local::now();
                let schedule_status = config.work_schedule.evaluate(
                    now_local.weekday(),
                    now_local.hour() as u8,
                    now_local.minute() as u8,
                );

                // QA-07: If OS idle query fails, keep prev_idle_secs instead of falsely resetting to 0
                let idle_sample = adapter.get_idle_duration_checked().map(|ms| ms / 1000);
                let idle_secs = idle_sample.unwrap_or(prev_idle_secs);
                let locked = config.pause_on_lock_screen && adapter.is_session_locked();
                let low_battery = config.pause_on_low_battery
                    && cached_power.on_battery
                    && cached_power
                        .battery_percent
                        .map(|p| p <= config.low_battery_threshold_pct)
                        .unwrap_or(false);
                let manual_nudge_requested = state.take_manual_nudge();

                // Detect real physical user activity only when OS idle read succeeded
                let within_synthetic_window = last_synthetic_action
                    .map(|t| t.elapsed() < Duration::from_secs(4))
                    .unwrap_or(false);

                if idle_sample.is_some() && idle_secs + 2 < prev_idle_secs && !within_synthetic_window
                {
                    if auto_session_started_at.is_some() {
                        let mut guard = state.inner.lock().unwrap();
                        guard.push_log(
                            "info",
                            "Real user input detected — reset automatic session guard.",
                        );
                    }
                    auto_session_started_at = None;
                    pre_cap_logged = false;
                }
                prev_idle_secs = idle_secs;

                let auto_session_elapsed_mins = auto_session_started_at
                    .map(|t| t.elapsed().as_secs() / 60)
                    .unwrap_or(0);

                let session_limit_hit = config.max_auto_session_mins > 0
                    && auto_session_elapsed_mins >= config.max_auto_session_mins;

                let pre_cap_warning_mins = if config.max_auto_session_mins > 5
                    && auto_session_started_at.is_some()
                    && !session_limit_hit
                {
                    let rem = config
                        .max_auto_session_mins
                        .saturating_sub(auto_session_elapsed_mins);
                    if rem <= 5 {
                        if !pre_cap_logged {
                            let mut guard = state.inner.lock().unwrap();
                            guard.push_log(
                                "warn",
                                format!("Approaching anti-forget cap ({rem}m left without real input)."),
                            );
                            pre_cap_logged = true;
                        }
                        Some(rem)
                    } else {
                        None
                    }
                } else {
                    None
                };

                let new_phase = resolve_engine_phase(
                    manual_paused,
                    locked,
                    low_battery,
                    presentation_rem,
                    schedule_status,
                    !active_trigger_names.is_empty(),
                    session_limit_hit,
                );
                if matches!(
                    new_phase,
                    EnginePhase::Dormant | EnginePhase::OutsideWorkHours | EnginePhase::InBreak
                ) {
                    auto_session_started_at = None;
                }

                if new_phase == EnginePhase::Armed || new_phase == EnginePhase::PresentationOverride
                {
                    armed_seconds_accum += 1;
                    if armed_seconds_accum >= 60 {
                        armed_seconds_accum = 0;
                        let mut guard = state.inner.lock().unwrap();
                        guard.stats.record_armed_minute(&active_trigger_names);
                    }
                }

                // Manage Windows SetThreadExecutionState cleanly
                let want_keep_awake = new_phase == EnginePhase::PresentationOverride
                    || (new_phase == EnginePhase::Armed && config.keep_system_awake_when_armed);
                let want_display = new_phase == EnginePhase::PresentationOverride
                    || (want_keep_awake
                        && (config.keep_display_awake_when_armed
                            || (config.meeting_mode_guard && cached_meeting)));

                if want_keep_awake != keep_awake_applied
                    || want_display != keep_awake_display_applied
                {
                    let ok = adapter.set_execution_keep_awake(want_keep_awake, want_display);
                    keep_awake_applied = want_keep_awake && ok;
                    keep_awake_display_applied = want_display && ok;
                }

                if new_phase != prev_phase || config.monochrome_tray_icon != prev_mono {
                    if new_phase != prev_phase {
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
                            EnginePhase::InBreak => {
                                "Scheduled break active — paused automatically.".to_string()
                            }
                            EnginePhase::LowBattery => format!(
                                "Battery low ({}%) — paused to save power.",
                                cached_power.battery_percent.unwrap_or(0)
                            ),
                            EnginePhase::Locked => {
                                "Screen locked — paused safely until unlocked.".to_string()
                            }
                            EnginePhase::SessionLimitReached => format!(
                                "Safety cap reached ({}m without real input) — auto-paused.",
                                config.max_auto_session_mins
                            ),
                            EnginePhase::PresentationOverride => {
                                "Presentation Keep-Awake active — display & system kept awake."
                                    .to_string()
                            }
                            EnginePhase::Acting => "Performing safe activity pulse.".to_string(),
                        };
                        guard.push_log("info", msg);
                    }
                    on_phase_change(&app_handle, new_phase, config.monochrome_tray_icon);
                    prev_phase = new_phase;
                    prev_mono = config.monochrome_tray_icon;
                }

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
                    || (new_phase == EnginePhase::Armed
                        && effective.action_mode != ActionMode::PowerOnly
                        && idle_secs >= effective_target);

                if should_act && !locked {
                    {
                        let mut guard = state.inner.lock().unwrap();
                        guard.phase = EnginePhase::Acting;
                    }
                    let _ = app_handle.emit("engine-state", state.inner.lock().unwrap().snapshot());

                    // QA-06 & QA-05: Freshly re-check webcam/mic right at dispatch (applies to both auto and manual nudges!)
                    let live_meeting = adapter.is_meeting_media_active();
                    cached_meeting = live_meeting;

                    let action_mode_to_run = if config.meeting_mode_guard
                        && live_meeting
                        && matches!(
                            effective.action_mode,
                            ActionMode::AutoEmptySpace | ActionMode::PinnedSafeSpot
                        ) {
                        ActionMode::MoveOnly
                    } else {
                        effective.action_mode.clone()
                    };

                    let mut outcome = adapter.perform_safe_action(
                        &action_mode_to_run,
                        config.safe_point.as_ref(),
                        effective.click_count,
                        effective.return_cursor,
                        config.preferred_monitor_index,
                    );

                    if config.meeting_mode_guard
                        && live_meeting
                        && action_mode_to_run != effective.action_mode
                    {
                        outcome.summary = format!("Meeting Guard (no clicks): {}", outcome.summary);
                    }

                    last_synthetic_action = Some(Instant::now());
                    if outcome.performed && !manual_nudge_requested {
                        auto_session_started_at.get_or_insert_with(Instant::now);
                    }
                    if outcome.yielded_to_user {
                        auto_session_started_at = None;
                        pre_cap_logged = false;
                    }

                    let jitter = if config.random_jitter_secs > 0 {
                        rng.gen_range(0..=config.random_jitter_secs)
                    } else {
                        0
                    };
                    let next_target =
                        effective.compute_next_trigger_secs(config.random_jitter_secs, jitter);

                    let mut guard = state.inner.lock().unwrap();
                    let mode_str = match action_mode_to_run {
                        ActionMode::AutoEmptySpace => "auto_empty_space",
                        ActionMode::PinnedSafeSpot => "pinned_safe_spot",
                        ActionMode::MicroScroll => "micro_scroll",
                        ActionMode::MoveOnly => "move_only",
                        ActionMode::PowerOnly => "power_only",
                    };
                    if outcome.performed {
                        guard
                            .stats
                            .record_action(mode_str, outcome.clicks_sent, outcome.yielded_to_user);
                    } else if outcome.yielded_to_user {
                        guard.stats.record_yield_only();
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
                    guard.active_trigger_items = active_trigger_items;
                    guard.active_profile_label = effective.profile_label.clone();
                    guard.active_threshold_secs = effective.idle_threshold_secs;
                    guard.idle_secs = idle_secs;
                    guard.os_keep_awake_active = keep_awake_applied;
                    guard.os_eco_qos_disabled = eco_qos_disabled;
                    guard.auto_session_elapsed_mins = auto_session_elapsed_mins;
                    guard.pre_cap_warning_mins = pre_cap_warning_mins;
                    guard.meeting_detected = cached_meeting;
                    guard.battery_percent = cached_power.battery_percent;
                    guard.on_battery = cached_power.on_battery;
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
    use crate::config::AppProfile;

    #[test]
    fn active_triggers_respect_frontmost_and_strictest_profile() {
        let cfg = AppConfig {
            idle_threshold_secs: 600,
            pre_trigger_buffer_secs: 45,
            trigger_apps: vec![
                TriggerApp {
                    id: "1".into(),
                    name: "Hubstaff".into(),
                    process_name: "HubstaffClient.exe".into(),
                    enabled: true,
                    only_when_frontmost: false,
                    icon_data_url: None,
                    profile: Some(AppProfile {
                        use_custom: true,
                        idle_threshold_secs: 300,
                        pre_trigger_buffer_secs: 30,
                        action_mode: ActionMode::MicroScroll,
                        click_count: 1,
                        return_cursor: true,
                    }),
                },
                TriggerApp {
                    id: "2".into(),
                    name: "FrontmostOnlyApp".into(),
                    process_name: "code.exe".into(),
                    enabled: true,
                    only_when_frontmost: true,
                    icon_data_url: None,
                    profile: None,
                },
            ],
            ..Default::default()
        };

        let procs = vec![
            RunningProcess {
                process_name: "hubstaffclient.EXE".into(),
                display_name: "Hubstaff".into(),
                exe_path: None,
                icon_data_url: None,
                has_window: true,
                pid: 100,
            },
            RunningProcess {
                process_name: "code.exe".into(),
                display_name: "VS Code".into(),
                exe_path: None,
                icon_data_url: None,
                has_window: true,
                pid: 150,
            },
        ];

        // When another window is foreground, FrontmostOnlyApp does NOT arm
        let active_bg = find_active_trigger_apps(&cfg, &procs, Some("chrome.exe"));
        assert_eq!(active_bg.len(), 1);
        assert_eq!(active_bg[0].name, "Hubstaff");

        // When code.exe is foreground, both arm and Hubstaff's stricter 5m profile still wins
        let active_fg = find_active_trigger_apps(&cfg, &procs, Some("Code.exe"));
        assert_eq!(active_fg.len(), 2);
        let eff = resolve_effective_profile(&cfg, &active_fg);
        assert_eq!(eff.profile_label, "Hubstaff");
        assert_eq!(eff.idle_threshold_secs, 300);
        assert_eq!(eff.action_mode, ActionMode::MicroScroll);
    }

    #[test]
    fn guard_precedence_respects_pause_lock_and_low_battery_over_presentation() {
        // Manual pause always beats Presentation and Armed
        assert_eq!(
            resolve_engine_phase(true, false, false, 1800, ScheduleStatus::Active, true, false),
            EnginePhase::Paused
        );
        // Lock screen beats Presentation and LowBattery
        assert_eq!(
            resolve_engine_phase(false, true, true, 1800, ScheduleStatus::Active, true, false),
            EnginePhase::Locked
        );
        // Low battery beats Presentation so laptop isn't drained
        assert_eq!(
            resolve_engine_phase(false, false, true, 1800, ScheduleStatus::Active, true, false),
            EnginePhase::LowBattery
        );
        // Presentation overrides Off-Hours / Dormant when unlocked & battery OK
        assert_eq!(
            resolve_engine_phase(
                false,
                false,
                false,
                900,
                ScheduleStatus::OutsideWorkHours,
                false,
                false
            ),
            EnginePhase::PresentationOverride
        );
        // InBreak wins over Armed triggers when no presentation override
        assert_eq!(
            resolve_engine_phase(false, false, false, 0, ScheduleStatus::InBreak, true, false),
            EnginePhase::InBreak
        );
    }
}
