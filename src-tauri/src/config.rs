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
    /// Subtle ±1 wheel micro-scroll — keeps document reading sessions alive without moving cursor.
    MicroScroll,
    /// Smooth natural mouse movement only — zero click risk.
    MoveOnly,
    /// Pure OS keep-awake (SetThreadExecutionState) — zero mouse or keyboard input.
    PowerOnly,
}

impl Default for ActionMode {
    fn default() -> Self {
        Self::AutoEmptySpace
    }
}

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
    pub only_when_frontmost: bool,
    #[serde(default)]
    pub icon_data_url: Option<String>,
    #[serde(default)]
    pub profile: Option<AppProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SafePoint {
    pub x: i32,
    pub y: i32,
    pub label: String,
    #[serde(default)]
    pub monitor_index: Option<usize>,
}

/// Optional daily break window (e.g., lunch / prayer break) inside active work hours.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BreakWindow {
    pub id: String,
    pub label: String,
    pub start_hour: u8,
    pub start_minute: u8,
    pub end_hour: u8,
    pub end_minute: u8,
}

impl BreakWindow {
    pub fn sanitized(mut self) -> Self {
        self.start_hour = self.start_hour.min(23);
        self.start_minute = self.start_minute.min(59);
        self.end_hour = self.end_hour.min(23);
        self.end_minute = self.end_minute.min(59);
        self.label = self.label.trim().to_string();
        if self.label.is_empty() {
            self.label = "Break".to_string();
        }
        self
    }

    pub fn contains(&self, hour: u8, minute: u8) -> bool {
        let now = (hour as u16) * 60 + (minute as u16);
        let start = (self.start_hour as u16) * 60 + (self.start_minute as u16);
        let end = (self.end_hour as u16) * 60 + (self.end_minute as u16);
        if start == end {
            return false;
        }
        if start < end {
            now >= start && now < end
        } else {
            now >= start || now < end
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleStatus {
    Active,
    OutsideWorkHours,
    InBreak,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkSchedule {
    pub enabled: bool,
    /// Indexed Monday = 0 .. Sunday = 6
    pub days: [bool; 7],
    pub start_hour: u8,
    pub start_minute: u8,
    pub end_hour: u8,
    pub end_minute: u8,
    #[serde(default)]
    pub breaks: Vec<BreakWindow>,
}

impl Default for WorkSchedule {
    fn default() -> Self {
        Self {
            enabled: false,
            days: [true, true, true, true, false, false, true], // Sun–Thu
            start_hour: 9,
            start_minute: 0,
            end_hour: 17,
            end_minute: 0,
            breaks: vec![],
        }
    }
}

impl WorkSchedule {
    pub fn sanitized(mut self) -> Self {
        self.start_hour = self.start_hour.min(23);
        self.start_minute = self.start_minute.min(59);
        self.end_hour = self.end_hour.min(23);
        self.end_minute = self.end_minute.min(59);
        self.breaks = self.breaks.into_iter().map(|b| b.sanitized()).collect();
        self
    }

    pub fn evaluate(&self, weekday: Weekday, hour: u8, minute: u8) -> ScheduleStatus {
        if !self.enabled {
            return ScheduleStatus::Active;
        }
        let day_idx = weekday.num_days_from_monday() as usize;
        let now_mins = (hour as u16) * 60 + (minute as u16);
        let start_mins = (self.start_hour as u16) * 60 + (self.start_minute as u16);
        let end_mins = (self.end_hour as u16) * 60 + (self.end_minute as u16);

        let in_shift = if start_mins == end_mins {
            self.days[day_idx]
        } else if start_mins < end_mins {
            self.days[day_idx] && now_mins >= start_mins && now_mins < end_mins
        } else {
            let prev_idx = (day_idx + 6) % 7;
            (self.days[day_idx] && now_mins >= start_mins)
                || (self.days[prev_idx] && now_mins < end_mins)
        };

        if !in_shift {
            return ScheduleStatus::OutsideWorkHours;
        }

        if self.breaks.iter().any(|b| b.contains(hour, minute)) {
            return ScheduleStatus::InBreak;
        }

        ScheduleStatus::Active
    }
}

fn default_language() -> String {
    "ar".to_string()
}

fn default_theme() -> String {
    "dark".to_string()
}

fn default_true() -> bool {
    true
}

fn default_battery_pct() -> u8 {
    20
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppConfig {
    pub trigger_apps: Vec<TriggerApp>,
    pub idle_threshold_secs: u64,
    pub pre_trigger_buffer_secs: u64,
    pub random_jitter_secs: u64,
    pub action_mode: ActionMode,
    pub safe_point: Option<SafePoint>,
    pub click_count: u8,
    pub return_cursor: bool,
    pub keep_system_awake_when_armed: bool,
    pub keep_display_awake_when_armed: bool,
    pub pause_on_lock_screen: bool,
    pub max_auto_session_mins: u64,
    pub start_with_windows: bool,
    pub start_minimized_to_tray: bool,
    #[serde(default)]
    pub work_schedule: WorkSchedule,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Tier 2 #19: Pause automatically on unplugged low battery.
    #[serde(default = "default_true")]
    pub pause_on_low_battery: bool,
    #[serde(default = "default_battery_pct")]
    pub low_battery_threshold_pct: u8,
    /// Tier 2 #18: When webcam or microphone is active (call/meeting), avoid clicking and use subtle move-only.
    #[serde(default = "default_true")]
    pub meeting_mode_guard: bool,
    /// Tier 2 #22: Optional preferred monitor index & stable OS device ID for auto empty-space clicking.
    #[serde(default)]
    pub preferred_monitor_index: Option<usize>,
    #[serde(default)]
    pub preferred_monitor_id: Option<String>,
    /// Tier 2 #26: Minimal monochrome tray icon toggle.
    #[serde(default)]
    pub monochrome_tray_icon: bool,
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
            pause_on_low_battery: true,
            low_battery_threshold_pct: 20,
            meeting_mode_guard: true,
            preferred_monitor_index: None,
            preferred_monitor_id: None,
            monochrome_tray_icon: false,
        }
    }
}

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
        self.low_battery_threshold_pct = self.low_battery_threshold_pct.clamp(5, 80);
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

    pub fn export_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("Export failed: {e}"))
    }

    pub fn import_json(raw: &str) -> Result<Self, String> {
        let parsed: AppConfig =
            serde_json::from_str(raw).map_err(|e| format!("Invalid Cortado config JSON: {e}"))?;
        Ok(parsed.sanitized())
    }
}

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
            low_battery_threshold_pct: 1,
            ..Default::default()
        };
        let clean = bad.sanitized();
        assert_eq!(clean.idle_threshold_secs, 30);
        assert!(clean.pre_trigger_buffer_secs < clean.idle_threshold_secs);
        assert_eq!(clean.click_count, 5);
        assert_eq!(clean.low_battery_threshold_pct, 5);
        assert!(clean.compute_next_trigger_secs(100) >= 15);
    }

    #[test]
    fn work_schedule_handles_daytime_overnight_and_breaks() {
        let schedule = WorkSchedule {
            enabled: true,
            days: [true, true, true, true, false, false, true], // Sun–Thu
            start_hour: 9,
            start_minute: 0,
            end_hour: 17,
            end_minute: 0,
            breaks: vec![BreakWindow {
                id: "lunch".into(),
                label: "Lunch".into(),
                start_hour: 13,
                start_minute: 0,
                end_hour: 14,
                end_minute: 0,
            }],
        };
        assert_eq!(schedule.evaluate(Weekday::Sun, 9, 0), ScheduleStatus::Active);
        assert_eq!(schedule.evaluate(Weekday::Sun, 13, 30), ScheduleStatus::InBreak);
        assert_eq!(schedule.evaluate(Weekday::Sun, 14, 0), ScheduleStatus::Active);
        assert_eq!(schedule.evaluate(Weekday::Mon, 17, 0), ScheduleStatus::OutsideWorkHours);
        assert_eq!(schedule.evaluate(Weekday::Fri, 12, 0), ScheduleStatus::OutsideWorkHours);

        let overnight = WorkSchedule {
            enabled: true,
            days: [true, false, false, false, false, false, false],
            start_hour: 22,
            start_minute: 0,
            end_hour: 6,
            end_minute: 0,
            breaks: vec![],
        };
        assert_eq!(overnight.evaluate(Weekday::Mon, 23, 30), ScheduleStatus::Active);
        assert_eq!(overnight.evaluate(Weekday::Tue, 3, 15), ScheduleStatus::Active);
        assert_eq!(overnight.evaluate(Weekday::Tue, 6, 0), ScheduleStatus::OutsideWorkHours);
    }

    #[test]
    fn config_export_and_import_roundtrip() {
        let mut cfg = AppConfig::default();
        cfg.idle_threshold_secs = 480;
        cfg.monochrome_tray_icon = true;
        let json = cfg.export_json().expect("export");
        let imported = AppConfig::import_json(&json).expect("import");
        assert_eq!(imported.idle_threshold_secs, 480);
        assert!(imported.monochrome_tray_icon);
        assert!(AppConfig::import_json("{not valid").is_err());
    }
}
