//! macOS PlatformAdapter stub (Phase 2 cross-platform implementation).
//!
//! Planned native bindings:
//! - Process detection: `NSWorkspace.sharedWorkspace.runningApplications` or `sysinfo`
//! - Idle duration: `CGEventSourceSecondsSinceLastEventType`
//! - Keep-awake assertion: `IOPMAssertionCreateWithName` (`kIOPMAssertionTypePreventUserIdleSystemSleep`)
//! - Smooth mouse & safe click: `CGEvent` + `AXUIElementCopyElementAtPosition` (requires Accessibility permission)

use super::{ActionOutcome, CursorPos, PlatformAdapter, RunningProcess, SafeSpotInspection};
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

    fn list_running_processes(&self) -> Vec<RunningProcess> {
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
            reason: "macOS adapter is scheduled for v0.2.".to_string(),
        }
    }

    fn find_auto_safe_point(&self) -> Option<SafeSpotInspection> {
        None
    }

    fn perform_safe_action(
        &self,
        _mode: &ActionMode,
        _safe_point: Option<&SafePoint>,
        _click_count: u8,
        _return_cursor: bool,
    ) -> ActionOutcome {
        ActionOutcome {
            performed: false,
            yielded_to_user: false,
            clicks_sent: 0,
            summary: "macOS adapter is not yet enabled in v0.1.".to_string(),
        }
    }
}
