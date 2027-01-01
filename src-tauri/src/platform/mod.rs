use crate::config::{ActionMode, SafePoint};
use serde::{Deserialize, Serialize};

#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
mod linux;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunningProcess {
    pub process_name: String,
    pub display_name: String,
    pub exe_path: Option<String>,
    pub icon_data_url: Option<String>,
    pub has_window: bool,
    pub pid: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CursorPos {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub index: usize,
    #[serde(default)]
    pub device_id: String,
    pub label: String,
    pub is_primary: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PowerStatus {
    pub on_battery: bool,
    pub battery_percent: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafeSpotInspection {
    pub x: i32,
    pub y: i32,
    pub is_safe: bool,
    pub control_type: String,
    pub window_class: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DryRunResult {
    pub mode: ActionMode,
    pub would_click: bool,
    pub target_x: Option<i32>,
    pub target_y: Option<i32>,
    pub control_type: String,
    pub window_class: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionOutcome {
    pub performed: bool,
    pub yielded_to_user: bool,
    pub clicks_sent: u8,
    pub summary: String,
}

/// Cross-platform OS abstraction layer (Windows, macOS, and Linux).
pub trait PlatformAdapter: Send + Sync {
    fn apply_process_anti_throttle(&self) -> bool;
    fn is_process_anti_throttle_active(&self) -> bool {
        false
    }
    fn set_execution_keep_awake(&self, system: bool, display: bool) -> bool;
    fn is_session_locked(&self) -> bool;
    fn get_power_status(&self) -> PowerStatus;
    fn is_meeting_media_active(&self) -> bool;
    fn get_foreground_process_name(&self) -> Option<String>;
    fn list_monitors(&self) -> Vec<MonitorInfo>;
    fn list_running_processes(&self, include_icons: bool) -> Vec<RunningProcess>;
    fn get_idle_duration_ms(&self) -> u64;
    fn get_idle_duration_checked(&self) -> Option<u64> {
        Some(self.get_idle_duration_ms())
    }
    fn get_cursor_pos(&self) -> Option<CursorPos>;
    fn inspect_point_safety(&self, x: i32, y: i32) -> SafeSpotInspection;
    fn find_auto_safe_point(&self, preferred_monitor: Option<usize>) -> Option<SafeSpotInspection>;
    fn dry_run_action(
        &self,
        mode: &ActionMode,
        safe_point: Option<&SafePoint>,
        preferred_monitor: Option<usize>,
    ) -> DryRunResult;
    fn perform_safe_action(
        &self,
        mode: &ActionMode,
        safe_point: Option<&SafePoint>,
        click_count: u8,
        return_cursor: bool,
        preferred_monitor: Option<usize>,
    ) -> ActionOutcome;
}

pub fn create_platform_adapter() -> Box<dyn PlatformAdapter> {
    #[cfg(windows)]
    {
        Box::new(windows::WindowsAdapter::new())
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacOsAdapter::new())
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(linux::LinuxAdapter::new())
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        panic!("Unsupported platform — Windows, macOS, and Linux are supported targets.");
    }
}
