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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TriggerApp {
    pub id: String,
    pub name: String,
    pub process_name: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SafePoint {
    pub x: i32,
    pub y: i32,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppConfig {
    /// List of apps that arm Cortado when running.
    pub trigger_apps: Vec<TriggerApp>,
    /// Work tracker idle threshold in seconds (e.g., 600 = 10 minutes).
    pub idle_threshold_secs: u64,
    /// How many seconds BEFORE the threshold Cortado should intervene (e.g., 45s -> ~9m15s).
    pub pre_trigger_buffer_secs: u64,
    /// Small random variance (0..=jitter) subtracted before buffer to avoid robotic cadence.
    pub random_jitter_secs: u64,
    /// How Cortado keeps the session active.
    pub action_mode: ActionMode,
    /// Optional user-selected safe click spot.
    pub safe_point: Option<SafePoint>,
    /// Number of gentle clicks when clicking (1..=5).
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
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            trigger_apps: vec![],
            idle_threshold_secs: 600,     // 10 minutes
            pre_trigger_buffer_secs: 45,  // Trigger ~45s before threshold (~9m15s)
            random_jitter_secs: 15,       // Natural 0..15s variance
            action_mode: ActionMode::AutoEmptySpace,
            safe_point: None,
            click_count: 2,
            return_cursor: true,
            keep_system_awake_when_armed: true,
            keep_display_awake_when_armed: false,
            pause_on_lock_screen: true,
            max_auto_session_mins: 120,   // 2-hour anti-forget safety cap
            start_with_windows: false,
            start_minimized_to_tray: false,
        }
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
        for app in &mut self.trigger_apps {
            app.process_name = app.process_name.trim().to_string();
            app.name = app.name.trim().to_string();
        }
        self.trigger_apps.retain(|a| !a.process_name.is_empty());
        self
    }

    /// Compute the effective trigger time in seconds (always safely below `idle_threshold_secs`).
    pub fn compute_next_trigger_secs(&self, jitter_sample: u64) -> u64 {
        let clamped_jitter = jitter_sample.min(self.random_jitter_secs);
        let base = self
            .idle_threshold_secs
            .saturating_sub(self.pre_trigger_buffer_secs);
        base.saturating_sub(clamped_jitter).max(15)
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
        assert_eq!(t0, 555); // 9m 15s
        assert_eq!(t_max, 540); // 9m 00s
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
}
