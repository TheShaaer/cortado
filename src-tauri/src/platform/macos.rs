//! macOS PlatformAdapter stub (Phase 2 cross-platform implementation).
//! Planned bindings: NSWorkspace, CGEventSourceSecondsSinceLastEventType, CGEvent, IOKit, AXUIElement.

use super::{
    ActionOutcome, CursorPos, DryRunResult, MonitorInfo, PlatformAdapter, PowerStatus,
    RunningProcess, SafeSpotInspection,
};
use crate::config::{ActionMode, SafePoint};

pub struct MacOsAdapter;

impl MacOsAdapter {
    pub fn new() -> Self {
        Self
    }
}

impl PlatformAdapter for MacOsAdapter {
    fn apply_process_anti_throttle(&self) -> bool {
        false
    }
    fn set_execution_keep_awake(&self, _system: bool, _display: bool) -> bool {
        false
    }
    fn is_session_locked(&self) -> bool {
        false
    }
    fn get_power_status(&self) -> PowerStatus {
        PowerStatus {
            on_battery: false,
            battery_percent: None,
        }
    }
    fn is_meeting_media_active(&self) -> bool {
        false
    }
    fn get_foreground_process_name(&self) -> Option<String> {
        None
    }
    fn list_monitors(&self) -> Vec<MonitorInfo> {
        Vec::new()
    }
    fn list_running_processes(&self, _include_icons: bool) -> Vec<RunningProcess> {
        Vec::new()
    }
    fn get_idle_duration_ms(&self) -> u64 {
        0
    }
    fn get_cursor_pos(&self) -> Option<CursorPos> {
        None
    }
    fn inspect_point_safety(&self, x: i32, y: i32) -> SafeSpotInspection {
        SafeSpotInspection {
            x,
            y,
            is_safe: false,
            control_type: "Unsupported".to_string(),
            window_class: "macOS-Stub".to_string(),
            reason: "macOS adapter is scheduled for v0.3.".to_string(),
        }
    }
    fn find_auto_safe_point(&self, _preferred_monitor: Option<usize>) -> Option<SafeSpotInspection> {
        None
    }
    fn dry_run_action(
        &self,
        mode: &ActionMode,
        _safe_point: Option<&SafePoint>,
        _preferred_monitor: Option<usize>,
    ) -> DryRunResult {
        DryRunResult {
            mode: mode.clone(),
            would_click: false,
            target_x: None,
            target_y: None,
            control_type: "Stub".to_string(),
            window_class: "macOS".to_string(),
            summary: "macOS adapter dry-run stub.".to_string(),
        }
    }
    fn perform_safe_action(
        &self,
        _mode: &ActionMode,
        _safe_point: Option<&SafePoint>,
        _click_count: u8,
        _return_cursor: bool,
        _preferred_monitor: Option<usize>,
    ) -> ActionOutcome {
        ActionOutcome {
            performed: false,
            yielded_to_user: false,
            clicks_sent: 0,
            summary: "macOS adapter is not yet enabled.".to_string(),
        }
    }
}
