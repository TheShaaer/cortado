use crate::config::{ActionMode, SafePoint};
use serde::{Deserialize, Serialize};

#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
mod macos;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunningProcess {
    pub process_name: String,
    pub display_name: String,
    pub has_window: bool,
    pub pid: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CursorPos {
    pub x: i32,
    pub y: i32,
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
pub struct ActionOutcome {
    pub performed: bool,
    pub yielded_to_user: bool,
    pub clicks_sent: u8,
    pub summary: String,
}

/// Cross-platform OS abstraction layer.
/// Windows is implemented in v0.1; macOS implements the same trait for v0.2.
pub trait PlatformAdapter: Send + Sync {
    /// Prevent OS power throttling / EcoQoS from starving the background watcher thread.
    fn apply_process_anti_throttle(&self) -> bool;

    /// Toggle OS execution keep-awake while trigger apps are active.
    fn set_execution_keep_awake(&self, system: bool, display: bool) -> bool;

    /// Returns true if the OS desktop is locked or showing a secure UAC prompt.
    fn is_session_locked(&self) -> bool;

    /// Returns deduplicated running user processes, with visible windowed apps prioritized.
    fn list_running_processes(&self) -> Vec<RunningProcess>;

    /// Returns exact milliseconds since the last hardware/OS mouse or keyboard input.
    fn get_idle_duration_ms(&self) -> u64;

    /// Returns the current cursor position in virtual desktop coordinates.
    fn get_cursor_pos(&self) -> Option<CursorPos>;

    /// Inspect whether a given screen coordinate is a safe non-interactive empty space.
    fn inspect_point_safety(&self, x: i32, y: i32) -> SafeSpotInspection;

    /// Scan known safe desktop/taskbar regions to find a verified empty spot automatically.
    fn find_auto_safe_point(&self) -> Option<SafeSpotInspection>;

    /// Execute the configured smooth movement / safe click action with instant user-yield detection.
    fn perform_safe_action(
        &self,
        mode: &ActionMode,
        safe_point: Option<&SafePoint>,
        click_count: u8,
        return_cursor: bool,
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
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        panic!("Unsupported platform — Windows and macOS are supported targets.");
    }
}
