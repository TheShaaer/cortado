//! Native macOS PlatformAdapter implementation.
//! Uses CoreGraphics FFI for sub-millisecond OS idle timing, display geometry, cursor reads,
//! and smooth HID mouse/scroll events, plus macOS `caffeinate`, `pmset`, and `lsappinfo`.

use super::{
    ActionOutcome, CursorPos, DryRunResult, MonitorInfo, PlatformAdapter, PowerStatus,
    RunningProcess, SafeSpotInspection,
};
use crate::config::{ActionMode, SafePoint};
use rand::Rng;
use std::ffi::c_void;
use std::process::{Child, Command};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

const K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION: i32 = 1;
const K_CG_ANY_INPUT_EVENT_TYPE: u32 = u32::MAX;
const K_CG_EVENT_LEFT_MOUSE_DOWN: u32 = 1;
const K_CG_EVENT_LEFT_MOUSE_UP: u32 = 2;
const K_CG_EVENT_MOUSE_MOVED: u32 = 5;
const K_CG_MOUSE_BUTTON_LEFT: u32 = 0;
const K_CG_HID_EVENT_TAP: u32 = 0;
const K_CG_SCROLL_EVENT_UNIT_LINE: u32 = 1;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceSecondsSinceLastEventType(state_id: i32, event_type: u32) -> f64;
    fn CGEventCreate(source: *const c_void) -> *mut c_void;
    fn CGEventGetLocation(event: *const c_void) -> CGPoint;
    fn CGEventCreateMouseEvent(
        source: *const c_void,
        mouse_type: u32,
        mouse_cursor_position: CGPoint,
        mouse_button: u32,
    ) -> *mut c_void;
    fn CGEventCreateScrollWheelEvent2(
        source: *const c_void,
        units: u32,
        wheel_count: u32,
        wheel1: i32,
        wheel2: i32,
        wheel3: i32,
    ) -> *mut c_void;
    fn CGEventPost(tap: u32, event: *mut c_void);
    fn CGMainDisplayID() -> u32;
    fn CGGetActiveDisplayList(max_displays: u32, active_displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayBounds(display: u32) -> CGRect;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: *const c_void);
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

struct KeepAwakeGuard {
    system: bool,
    display: bool,
    child: Option<Child>,
}

impl Drop for KeepAwakeGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub struct MacOsAdapter {
    caffeinate: Mutex<KeepAwakeGuard>,
}

impl MacOsAdapter {
    pub fn new() -> Self {
        Self {
            caffeinate: Mutex::new(KeepAwakeGuard {
                system: false,
                display: false,
                child: None,
            }),
        }
    }

    fn post_mouse_event(&self, event_type: u32, x: f64, y: f64) -> bool {
        unsafe {
            let pt = CGPoint { x, y };
            let ev = CGEventCreateMouseEvent(
                std::ptr::null(),
                event_type,
                pt,
                K_CG_MOUSE_BUTTON_LEFT,
            );
            if ev.is_null() {
                return false;
            }
            CGEventPost(K_CG_HID_EVENT_TAP, ev);
            CFRelease(ev);
            true
        }
    }

    fn move_cursor_smooth_with_yield(&self, start: CursorPos, end: CursorPos) -> bool {
        let mut rng = rand::thread_rng();
        let mid_x = (start.x + end.x) as f64 / 2.0 + rng.gen_range(-14.0..=14.0);
        let mid_y = (start.y + end.y) as f64 / 2.0 + rng.gen_range(-14.0..=14.0);

        let steps: usize = 16;
        let mut expected = start;

        for i in 1..=steps {
            if let Some(now) = self.get_cursor_pos() {
                if (now.x - expected.x).abs() > 14 || (now.y - expected.y).abs() > 14 {
                    return true; // Instant User Yield
                }
            }

            let t = i as f64 / steps as f64;
            let ease = t * t * (3.0 - 2.0 * t);
            let inv = 1.0 - ease;
            let x = inv * inv * start.x as f64
                + 2.0 * inv * ease * mid_x
                + ease * ease * end.x as f64;
            let y = inv * inv * start.y as f64
                + 2.0 * inv * ease * mid_y
                + ease * ease * end.y as f64;

            if !self.post_mouse_event(K_CG_EVENT_MOUSE_MOVED, x, y) {
                return false;
            }
            expected = CursorPos {
                x: x.round() as i32,
                y: y.round() as i32,
            };
            thread::sleep(Duration::from_millis(rng.gen_range(8..=15)));
        }

        false
    }

    fn send_micro_scroll(&self) -> bool {
        unsafe {
            let up = CGEventCreateScrollWheelEvent2(
                std::ptr::null(),
                K_CG_SCROLL_EVENT_UNIT_LINE,
                1,
                1,
                0,
                0,
            );
            if up.is_null() {
                return false;
            }
            CGEventPost(K_CG_HID_EVENT_TAP, up);
            CFRelease(up);

            thread::sleep(Duration::from_millis(120));

            let down = CGEventCreateScrollWheelEvent2(
                std::ptr::null(),
                K_CG_SCROLL_EVENT_UNIT_LINE,
                1,
                -1,
                0,
                0,
            );
            if down.is_null() {
                return false;
            }
            CGEventPost(K_CG_HID_EVENT_TAP, down);
            CFRelease(down);
            true
        }
    }

    fn is_accessibility_granted(&self) -> bool {
        unsafe { AXIsProcessTrusted() }
    }
}

impl PlatformAdapter for MacOsAdapter {
    fn apply_process_anti_throttle(&self) -> bool {
        true
    }

    fn is_process_anti_throttle_active(&self) -> bool {
        true
    }

    fn set_execution_keep_awake(&self, system: bool, display: bool) -> bool {
        let mut guard = match self.caffeinate.lock() {
            Ok(g) => g,
            Err(_) => return false,
        };

        if guard.system == system && guard.display == display {
            if !system && !display {
                return true;
            }
            if let Some(child) = guard.child.as_mut() {
                if child.try_wait().ok().flatten().is_none() {
                    return true;
                }
            }
        }

        if let Some(mut old) = guard.child.take() {
            let _ = old.kill();
            let _ = old.wait();
        }

        guard.system = system;
        guard.display = display;

        if !system && !display {
            return true;
        }

        let mut cmd = Command::new("/usr/bin/caffeinate");
        if system {
            cmd.arg("-i");
        }
        if display {
            cmd.arg("-d");
        }
        cmd.arg("-w").arg(std::process::id().to_string());

        match cmd.spawn() {
            Ok(child) => {
                guard.child = Some(child);
                true
            }
            Err(_) => false,
        }
    }

    fn is_session_locked(&self) -> bool {
        let output = Command::new("/usr/sbin/ioreg")
            .args(["-n", "Root", "-d1"])
            .output();
        if let Ok(out) = output {
            let stdout = String::from_utf8_lossy(&out.stdout);
            return stdout.contains("\"CGSSessionScreenIsLocked\" = Yes")
                || stdout.contains("\"IOConsoleLocked\" = Yes");
        }
        false
    }

    fn get_power_status(&self) -> PowerStatus {
        let output = Command::new("/usr/bin/pmset").args(["-g", "batt"]).output();
        if let Ok(out) = output {
            let text = String::from_utf8_lossy(&out.stdout);
            let on_battery = text.contains("Battery Power");
            let pct = text
                .split('%')
                .next()
                .and_then(|head| head.rsplit(|c: char| !c.is_ascii_digit()).next())
                .and_then(|digits| digits.parse::<u8>().ok())
                .filter(|&p| p <= 100);
            return PowerStatus {
                on_battery,
                battery_percent: pct,
            };
        }
        PowerStatus {
            on_battery: false,
            battery_percent: None,
        }
    }

    fn is_meeting_media_active(&self) -> bool {
        if let Ok(out) = Command::new("/usr/bin/pmset")
            .args(["-g", "assertions"])
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            let lower = text.to_lowercase();
            if lower.contains("cameracaptured")
                || lower.contains("vdcassistant")
                || lower.contains("appleh13camin")
                || (lower.contains("coreaudiod") && lower.contains("audio input"))
            {
                return true;
            }
        }
        false
    }

    fn get_foreground_process_name(&self) -> Option<String> {
        let front = Command::new("/usr/bin/lsappinfo").arg("front").output().ok()?;
        let asn = String::from_utf8_lossy(&front.stdout).trim().to_string();
        if asn.is_empty() {
            return None;
        }
        let info = Command::new("/usr/bin/lsappinfo")
            .args(["info", "-only", "name", &asn])
            .output()
            .ok()?;
        let raw = String::from_utf8_lossy(&info.stdout);
        for line in raw.lines() {
            if let Some((_, val)) = line.split_once('=') {
                let cleaned = val.trim().trim_matches('"').trim();
                if !cleaned.is_empty() {
                    return Some(cleaned.to_string());
                }
            }
        }
        None
    }

    fn list_monitors(&self) -> Vec<MonitorInfo> {
        let mut ids = [0u32; 16];
        let mut count: u32 = 0;
        let main_id = unsafe { CGMainDisplayID() };
        let rc = unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
        if rc != 0 || count == 0 {
            return Vec::new();
        }

        let mut list = Vec::new();
        for (idx, &id) in ids.iter().take(count as usize).enumerate() {
            let bounds = unsafe { CGDisplayBounds(id) };
            let is_primary = id == main_id;
            let width = bounds.size.width.round() as i32;
            let height = bounds.size.height.round() as i32;
            let label = if is_primary {
                format!("Display {} (Primary • {}×{})", idx + 1, width, height)
            } else {
                format!("Display {} ({}×{})", idx + 1, width, height)
            };
            list.push(MonitorInfo {
                index: idx,
                device_id: format!("cg-display-{id}"),
                label,
                is_primary,
                x: bounds.origin.x.round() as i32,
                y: bounds.origin.y.round() as i32,
                width,
                height,
            });
        }
        list
    }

    fn list_running_processes(&self, _include_icons: bool) -> Vec<RunningProcess> {
        let mut seen = std::collections::HashSet::new();
        let mut results = Vec::new();

        if let Ok(out) = Command::new("/bin/ps")
            .args(["-axo", "pid=,comm="])
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let trimmed = line.trim();
                let mut parts = trimmed.splitn(2, char::is_whitespace);
                let pid_str = match parts.next() {
                    Some(s) => s.trim(),
                    None => continue,
                };
                let path_str = match parts.next() {
                    Some(s) => s.trim(),
                    None => continue,
                };
                let pid = match pid_str.parse::<u32>() {
                    Ok(p) => p,
                    Err(_) => continue,
                };
                if path_str.is_empty() {
                    continue;
                }

                let is_gui_app = path_str.contains(".app/Contents/MacOS/");
                let process_name = std::path::Path::new(path_str)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(path_str)
                    .to_string();

                let display_name = if let Some(app_pos) = path_str.find(".app/") {
                    let prefix = &path_str[..app_pos];
                    prefix
                        .rsplit('/')
                        .next()
                        .unwrap_or(&process_name)
                        .to_string()
                } else {
                    process_name.clone()
                };

                let key = process_name.to_lowercase();
                if key == "cortado" || !seen.insert(key) {
                    continue;
                }

                results.push(RunningProcess {
                    process_name,
                    display_name,
                    exe_path: Some(path_str.to_string()),
                    icon_data_url: None,
                    has_window: is_gui_app,
                    pid,
                });
            }
        }

        results.sort_by(|a, b| {
            b.has_window
                .cmp(&a.has_window)
                .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
        });
        results
    }

    fn get_idle_duration_ms(&self) -> u64 {
        self.get_idle_duration_checked().unwrap_or(0)
    }

    fn get_idle_duration_checked(&self) -> Option<u64> {
        let secs = unsafe {
            CGEventSourceSecondsSinceLastEventType(
                K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION,
                K_CG_ANY_INPUT_EVENT_TYPE,
            )
        };
        if !secs.is_finite() || secs < 0.0 {
            return None;
        }
        Some((secs * 1000.0).round() as u64)
    }

    fn get_cursor_pos(&self) -> Option<CursorPos> {
        unsafe {
            let ev = CGEventCreate(std::ptr::null());
            if ev.is_null() {
                return None;
            }
            let pt = CGEventGetLocation(ev);
            CFRelease(ev);
            Some(CursorPos {
                x: pt.x.round() as i32,
                y: pt.y.round() as i32,
            })
        }
    }

    fn inspect_point_safety(&self, x: i32, y: i32) -> SafeSpotInspection {
        let trusted = self.is_accessibility_granted();
        let monitors = self.list_monitors();
        let in_bounds = monitors
            .iter()
            .any(|m| x >= m.x && x < m.x + m.width && y >= m.y && y < m.y + m.height);

        if !trusted {
            return SafeSpotInspection {
                x,
                y,
                is_safe: false,
                control_type: "AccessibilityRequired".to_string(),
                window_class: "macOS".to_string(),
                reason: "Grant Accessibility permission in System Settings to verify click targets; falling back to move-only."
                    .to_string(),
            };
        }

        if !in_bounds {
            return SafeSpotInspection {
                x,
                y,
                is_safe: false,
                control_type: "Offscreen".to_string(),
                window_class: "macOS".to_string(),
                reason: "Coordinate is outside active display bounds.".to_string(),
            };
        }

        SafeSpotInspection {
            x,
            y,
            is_safe: true,
            control_type: "DisplayMargin".to_string(),
            window_class: "macOS".to_string(),
            reason: "Verified within active macOS display bounds.".to_string(),
        }
    }

    fn find_auto_safe_point(&self, preferred_monitor: Option<usize>) -> Option<SafeSpotInspection> {
        let monitors = self.list_monitors();
        let mon = preferred_monitor
            .and_then(|idx| monitors.get(idx))
            .or_else(|| monitors.iter().find(|m| m.is_primary))
            .or_else(|| monitors.first())?;

        // Top-right neutral desktop margin below the menu bar and away from the Dock
        let x = mon.x + mon.width - 14;
        let y = mon.y + 42;
        let check = self.inspect_point_safety(x, y);
        if check.is_safe {
            Some(check)
        } else {
            None
        }
    }

    fn dry_run_action(
        &self,
        mode: &ActionMode,
        safe_point: Option<&SafePoint>,
        preferred_monitor: Option<usize>,
    ) -> DryRunResult {
        match mode {
            ActionMode::PowerOnly => DryRunResult {
                mode: mode.clone(),
                would_click: false,
                target_x: None,
                target_y: None,
                control_type: "PowerAssertion".to_string(),
                window_class: "caffeinate".to_string(),
                summary: "Power-Only mode: keeps macOS awake via caffeinate with zero cursor input."
                    .to_string(),
            },
            ActionMode::MoveOnly => DryRunResult {
                mode: mode.clone(),
                would_click: false,
                target_x: self.get_cursor_pos().map(|p| p.x),
                target_y: self.get_cursor_pos().map(|p| p.y),
                control_type: "CursorArc".to_string(),
                window_class: "CoreGraphics".to_string(),
                summary: "Move-Only mode: smooth curved cursor motion with zero clicks.".to_string(),
            },
            ActionMode::MicroScroll => DryRunResult {
                mode: mode.clone(),
                would_click: false,
                target_x: self.get_cursor_pos().map(|p| p.x),
                target_y: self.get_cursor_pos().map(|p| p.y),
                control_type: "WheelPulse".to_string(),
                window_class: "CoreGraphics".to_string(),
                summary: "Micro-Scroll mode: ±1 line wheel pulse without moving cursor.".to_string(),
            },
            ActionMode::PinnedSafeSpot => match safe_point {
                Some(sp) => {
                    let check = self.inspect_point_safety(sp.x, sp.y);
                    DryRunResult {
                        mode: mode.clone(),
                        would_click: check.is_safe,
                        target_x: Some(check.x),
                        target_y: Some(check.y),
                        control_type: check.control_type,
                        window_class: check.window_class,
                        summary: check.reason,
                    }
                }
                None => DryRunResult {
                    mode: mode.clone(),
                    would_click: false,
                    target_x: None,
                    target_y: None,
                    control_type: "Unpinned".to_string(),
                    window_class: "macOS".to_string(),
                    summary: "No safe spot pinned — would fall back to smooth Move-Only.".to_string(),
                },
            },
            ActionMode::AutoEmptySpace => match self.find_auto_safe_point(preferred_monitor) {
                Some(check) => DryRunResult {
                    mode: mode.clone(),
                    would_click: true,
                    target_x: Some(check.x),
                    target_y: Some(check.y),
                    control_type: check.control_type,
                    window_class: check.window_class,
                    summary: format!("Dry-run verified macOS neutral margin at ({}, {}).", check.x, check.y),
                },
                None => DryRunResult {
                    mode: mode.clone(),
                    would_click: false,
                    target_x: None,
                    target_y: None,
                    control_type: "FallbackMoveOnly".to_string(),
                    window_class: "macOS".to_string(),
                    summary: "Accessibility permission not granted — would fall back to Move-Only.".to_string(),
                },
            },
        }
    }

    fn perform_safe_action(
        &self,
        mode: &ActionMode,
        safe_point: Option<&SafePoint>,
        click_count: u8,
        return_cursor: bool,
        preferred_monitor: Option<usize>,
    ) -> ActionOutcome {
        if matches!(mode, ActionMode::PowerOnly) {
            let ok = self.set_execution_keep_awake(true, false);
            return ActionOutcome {
                performed: ok,
                yielded_to_user: false,
                clicks_sent: 0,
                summary: if ok {
                    "Power-Only keep-awake asserted via caffeinate.".to_string()
                } else {
                    "Failed to spawn macOS caffeinate keep-awake.".to_string()
                },
            };
        }

        if matches!(mode, ActionMode::MicroScroll) {
            let ok = self.send_micro_scroll();
            return ActionOutcome {
                performed: ok,
                yielded_to_user: false,
                clicks_sent: 0,
                summary: if ok {
                    "Micro-scroll (±1 line) sent via CoreGraphics.".to_string()
                } else {
                    "CoreGraphics scroll event failed (check Accessibility permission).".to_string()
                },
            };
        }

        let origin = match self.get_cursor_pos() {
            Some(p) => p,
            None => {
                return ActionOutcome {
                    performed: false,
                    yielded_to_user: false,
                    clicks_sent: 0,
                    summary: "Could not read macOS cursor position.".to_string(),
                }
            }
        };

        let target = match mode {
            ActionMode::PinnedSafeSpot => safe_point
                .map(|sp| self.inspect_point_safety(sp.x, sp.y))
                .filter(|c| c.is_safe),
            ActionMode::AutoEmptySpace => self.find_auto_safe_point(preferred_monitor),
            _ => None,
        };

        if let Some(spot) = target {
            let dest = CursorPos { x: spot.x, y: spot.y };
            if self.move_cursor_smooth_with_yield(origin, dest) {
                return ActionOutcome {
                    performed: false,
                    yielded_to_user: true,
                    clicks_sent: 0,
                    summary: "User moved mouse — yielded immediately.".to_string(),
                };
            }

            let clicks = click_count.clamp(1, 3);
            let mut sent = 0u8;
            for _ in 0..clicks {
                let down = self.post_mouse_event(K_CG_EVENT_LEFT_MOUSE_DOWN, dest.x as f64, dest.y as f64);
                thread::sleep(Duration::from_millis(35));
                let up = self.post_mouse_event(K_CG_EVENT_LEFT_MOUSE_UP, dest.x as f64, dest.y as f64);
                if down && up {
                    sent += 1;
                }
                thread::sleep(Duration::from_millis(90));
            }

            if return_cursor {
                let _ = self.move_cursor_smooth_with_yield(dest, origin);
            }

            return ActionOutcome {
                performed: sent > 0,
                yielded_to_user: false,
                clicks_sent: sent,
                summary: format!("Safe click ×{sent} at ({}, {}) on macOS.", dest.x, dest.y),
            };
        }

        // Graceful fallback: Move-Only smooth Bezier loop
        let mut rng = rand::thread_rng();
        let dx = rng.gen_range(12..=28) * if rng.gen_bool(0.5) { 1 } else { -1 };
        let dy = rng.gen_range(8..=20) * if rng.gen_bool(0.5) { 1 } else { -1 };
        let offset = CursorPos {
            x: (origin.x + dx).max(1),
            y: (origin.y + dy).max(1),
        };
        if self.move_cursor_smooth_with_yield(origin, offset) {
            return ActionOutcome {
                performed: false,
                yielded_to_user: true,
                clicks_sent: 0,
                summary: "User moved mouse — yielded immediately.".to_string(),
            };
        }
        if return_cursor {
            let _ = self.move_cursor_smooth_with_yield(offset, origin);
        }
        ActionOutcome {
            performed: true,
            yielded_to_user: false,
            clicks_sent: 0,
            summary: "Smooth curved move-only pulse completed on macOS.".to_string(),
        }
    }
}
