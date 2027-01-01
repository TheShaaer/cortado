use chrono::Weekday;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActionMode {
    /// Detect a verified non-interactive empty space via Windows UI Automation before clicking.
    /// Falls back to smooth movement-only if no safe empty spot is found.
    AutoEmptySpace,
    /// Move smoothly to a user-pinned safe coordinate, perform gentle clicks, and optionally return.
    PinnedSafeSpot,
    /// Smooth natural mouse movement only — zero click risk.
    MoveOnly,
}

impl Default for ActionMode {
    fn default() -> Self {
        Self::AutoEmptySpace
    }
}

/// Optional per-app override profile so each trigger app can have its own idle rules.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppProfile {
    pub use_custom: bool,
    pub idle_threshold_secs: u64,
    pub pre_trigger_buffer_secs: u64,
    pub action_mode: ActionMode,
    pub click_count: u8,
    pub return_cursor: bool,
}

impl Default for AppProfile {
    fn default() -> Self {
        Self {
            use_custom: false,
            idle_threshold_secs: 600,
            pre_trigger_buffer_secs: 45,
            action_mode: ActionMode::AutoEmptySpace,
            click_count: 2,
            return_cursor: true,
        }
    }
}

impl AppProfile {
    pub fn sanitized(mut self) -> Self {
        self.idle_threshold_secs = self.idle_threshold_secs.clamp(30, 7200);
        let max_buffer = self.idle_threshold_secs.saturating_sub(15);
        self.pre_trigger_buffer_secs = self.pre_trigger_buffer_secs.clamp(5, max_buffer.max(5));
        self.click_count = self.click_count.clamp(1, 5);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TriggerApp {
    pub id: String,
    pub name: String,
    pub process_name: String,
    pub enabled: bool,
    #[serde(default)]
    pub profile: Option<AppProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SafePoint {
    pub x: i32,
    pub y: i32,
    pub label: String,
}

/// Weekly work hours window. Outside these hours, Cortado automatically pauses and releases keep-awake.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkSchedule {
    pub enabled: bool,
    /// Indexed Monday = 0, Tuesday = 1, ..., Saturday = 5, Sunday = 6
    pub days: [bool; 7],
    pub start_hour: u8,
    pub start_minute: u8,
    pub end_hour: u8,
    pub end_minute: u8,
}

impl Default for WorkSchedule {
    fn default() -> Self {
        Self {
            enabled: false,
            // Default Sun–Thu active (indices: Mon=0, Tue=1, Wed=2, Thu=3, Fri=4, Sat=5, Sun=6)
            days: [true, true, true, true, false, false, true],
            start_hour: 9,
            start_minute: 0,
            end_hour: 17,
            end_minute: 0,
        }
    }
}

impl WorkSchedule {
    pub fn sanitized(mut self) -> Self {
        self.start_hour = self.start_hour.min(23);
        self.start_minute = self.start_minute.min(59);
        self.end_hour = self.end_hour.min(23);
        self.end_minute = self.end_minute.min(59);
        self
    }

    /// Returns true if the given local weekday and time fall inside active work hours.
    /// Supports both daytime windows (e.g. 09:00–17:00) and overnight windows (e.g. 22:00–06:00).
    pub fn is_within(&self, weekday: Weekday, hour: u8, minute: u8) -> bool {
        if !self.enabled {
            return true;
        }
        let day_idx = weekday.num_days_from_monday() as usize;
        let now_mins = (hour as u16) * 60 + (minute as u16);
        let start_mins = (self.start_hour as u16) * 60 + (self.start_minute as u16);
        let end_mins = (self.end_hour as u16) * 60 + (self.end_minute as u16);

        if start_mins == end_mins {
            // 24h on selected days
            return self.days[day_idx];
        }

        if start_mins < end_mins {
            self.days[day_idx] && now_mins >= start_mins && now_mins < end_mins
        } else {
            // Overnight shift (e.g. 22:00 to 06:00): after start on today OR before end on day after an active day
            let prev_idx = (day_idx + 6) % 7;
            (self.days[day_idx] && now_mins >= start_mins)
                || (self.days[prev_idx] && now_mins < end_mins)
        }
    }
}

fn default_language() -> String {
    "ar".to_string()
}

fn default_theme() -> String {
    "dark".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppConfig {
    /// List of apps that arm Cortado when running.
    pub trigger_apps: Vec<TriggerApp>,
    /// Global default work tracker idle threshold in seconds (e.g., 600 = 10 minutes).
    pub idle_threshold_secs: u64,
    /// Global default seconds BEFORE the threshold Cortado should intervene (e.g., 45s -> ~9m15s).
    pub pre_trigger_buffer_secs: u64,
    /// Small random variance (0..=jitter) subtracted before buffer to avoid robotic cadence.
    pub random_jitter_secs: u64,
    /// Global default action mode.
    pub action_mode: ActionMode,
    /// Optional user-selected safe click spot.
    pub safe_point: Option<SafePoint>,
    /// Global default gentle clicks when clicking (1..=5).
    pub click_count: u8,
    /// Return cursor back to its original position after safe action.
    pub return_cursor: bool,
    /// Call SetThreadExecutionState(ES_SYSTEM_REQUIRED) while armed so Windows won't sleep/suspend.
    pub keep_system_awake_when_armed: bool,
    /// Also keep display awake while armed.
    pub keep_display_awake_when_armed: bool,
    /// Pause automatically if the OS lock screen / UAC desktop is active.
    pub pause_on_lock_screen: bool,
    /// Safety cap: pause auto-nudging after N minutes with zero real human input (0 = disabled).
    pub max_auto_session_mins: u64,
    /// Launch Cortado automatically on Windows login.
    pub start_with_windows: bool,
    /// Start hidden in the system tray.
    pub start_minimized_to_tray: bool,
    /// Weekly active work hours schedule.
    #[serde(default)]
    pub work_schedule: WorkSchedule,
    /// UI language ("ar" or "en").
    #[serde(default = "default_language")]
    pub language: String,
    /// UI theme ("dark" or "light").
    #[serde(default = "default_theme")]
    pub theme: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            trigger_apps: vec![],
            idle_threshold_secs: 600,
            pre_trigger_buffer_secs: 45,
            random_jitter_secs: 15,
            action_mode: ActionMode::AutoEmptySpace,
            safe_point: None,
            click_count: 2,
            return_cursor: true,
            keep_system_awake_when_armed: true,
            keep_display_awake_when_armed: false,
            pause_on_lock_screen: true,
            max_auto_session_mins: 120,
            start_with_windows: false,
            start_minimized_to_tray: false,
            work_schedule: WorkSchedule::default(),
            language: default_language(),
            theme: default_theme(),
        }
    }
}

/// Effective settings resolved for the currently running trigger apps (strictest custom profile wins).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveProfile {
    pub profile_label: String,
    pub idle_threshold_secs: u64,
    pub pre_trigger_buffer_secs: u64,
    pub action_mode: ActionMode,
    pub click_count: u8,
    pub return_cursor: bool,
}

impl EffectiveProfile {
    pub fn compute_next_trigger_secs(&self, jitter_limit: u64, jitter_sample: u64) -> u64 {
        let base = self
            .idle_threshold_secs
            .saturating_sub(self.pre_trigger_buffer_secs);
        let max_jitter = base.saturating_sub(15).min(jitter_limit);
        let clamped_jitter = jitter_sample.min(max_jitter);
        base.saturating_sub(clamped_jitter).max(15)
    }
}

impl AppConfig {
    /// Enforce safe bounds so misconfigured numbers can never underflow or spam inputs.
    pub fn sanitized(mut self) -> Self {
        self.idle_threshold_secs = self.idle_threshold_secs.clamp(30, 7200);
        let max_buffer = self.idle_threshold_secs.saturating_sub(15);
        self.pre_trigger_buffer_secs = self.pre_trigger_buffer_secs.clamp(5, max_buffer.max(5));
        let max_jitter = self
            .idle_threshold_secs
            .saturating_sub(self.pre_trigger_buffer_secs)
            .saturating_sub(10);
        self.random_jitter_secs = self.random_jitter_secs.min(max_jitter).min(120);
        self.click_count = self.click_count.clamp(1, 5);
        self.max_auto_session_mins = self.max_auto_session_mins.min(720);
        self.work_schedule = self.work_schedule.sanitized();
        if self.language != "ar" && self.language != "en" {
            self.language = "ar".to_string();
        }
        if self.theme != "dark" && self.theme != "light" {
            self.theme = "dark".to_string();
        }
        for app in &mut self.trigger_apps {
            app.process_name = app.process_name.trim().to_string();
            app.name = app.name.trim().to_string();
            if let Some(p) = app.profile.take() {
                app.profile = Some(p.sanitized());
            }
        }
        self.trigger_apps.retain(|a| !a.process_name.is_empty());
        self
    }

    pub fn global_effective_profile(&self) -> EffectiveProfile {
        EffectiveProfile {
            profile_label: "Global".to_string(),
            idle_threshold_secs: self.idle_threshold_secs,
            pre_trigger_buffer_secs: self.pre_trigger_buffer_secs,
            action_mode: self.action_mode.clone(),
            click_count: self.click_count,
            return_cursor: self.return_cursor,
        }
    }

    /// Compute the effective trigger time in seconds using global defaults.
    pub fn compute_next_trigger_secs(&self, jitter_sample: u64) -> u64 {
        self.global_effective_profile()
            .compute_next_trigger_secs(self.random_jitter_secs, jitter_sample)
    }

    pub fn config_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("Cortado").join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                return cfg.sanitized();
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        fs::write(&path, json).map_err(|e| format!("Failed to write config: {e}"))
    }
}

/// Normalize executable names so "Teams" and "ms-teams.exe" / "Teams.exe" match reliably.
pub fn normalize_process_name(name: &str) -> String {
    let trimmed = name.trim().to_ascii_lowercase();
    trimmed.strip_suffix(".exe").unwrap_or(&trimmed).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_triggers_before_threshold() {
        let cfg = AppConfig::default().sanitized();
        let t0 = cfg.compute_next_trigger_secs(0);
        let t_max = cfg.compute_next_trigger_secs(cfg.random_jitter_secs);
        assert_eq!(t0, 555);
        assert_eq!(t_max, 540);
        assert!(t0 < cfg.idle_threshold_secs);
        assert!(t_max < cfg.idle_threshold_secs);
    }

    #[test]
    fn sanitize_prevents_underflow_on_extreme_values() {
        let bad = AppConfig {
            idle_threshold_secs: 5,
            pre_trigger_buffer_secs: 999,
            random_jitter_secs: 500,
            click_count: 99,
            ..Default::default()
        };
        let clean = bad.sanitized();
        assert_eq!(clean.idle_threshold_secs, 30);
        assert!(clean.pre_trigger_buffer_secs < clean.idle_threshold_secs);
        assert_eq!(clean.click_count, 5);
        assert!(clean.compute_next_trigger_secs(100) >= 15);
    }

    #[test]
    fn normalize_process_strips_exe_and_case() {
        assert_eq!(normalize_process_name("HubstaffClient.EXE "), "hubstaffclient");
        assert_eq!(normalize_process_name("Slack"), "slack");
    }

    #[test]
    fn work_schedule_handles_daytime_and_overnight_windows() {
        let daytime = WorkSchedule {
            enabled: true,
            days: [true, true, true, true, false, false, true], // Sun–Thu
            start_hour: 9,
            start_minute: 0,
            end_hour: 17,
            end_minute: 0,
        };
        assert!(daytime.is_within(Weekday::Sun, 9, 0));
        assert!(daytime.is_within(Weekday::Mon, 16, 59));
        assert!(!daytime.is_within(Weekday::Mon, 17, 0));
        assert!(!daytime.is_within(Weekday::Fri, 12, 0));

        let overnight = WorkSchedule {
            enabled: true,
            days: [true, false, false, false, false, false, false], // Monday night -> Tuesday morning
            start_hour: 22,
            start_minute: 0,
            end_hour: 6,
            end_minute: 0,
        };
        assert!(overnight.is_within(Weekday::Mon, 23, 30));
        assert!(overnight.is_within(Weekday::Tue, 3, 15));
        assert!(!overnight.is_within(Weekday::Tue, 6, 0));
        assert!(!overnight.is_within(Weekday::Mon, 14, 0));
    }
}
