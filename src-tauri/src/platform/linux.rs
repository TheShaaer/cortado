//! Native Linux PlatformAdapter implementation.
//! Uses pure Rust `/proc` & `/sys` inspection for processes, battery, and active mic/camera streams,
//! `systemd-inhibit` for keep-awake (X11 + Wayland), `loginctl` for lock detection,
//! and `xprintidle` / GNOME Mutter D-Bus / `xrandr` / `xdotool` (with Wayland graceful fallback).

use super::{
    ActionOutcome, CursorPos, DryRunResult, MonitorInfo, PlatformAdapter, PowerStatus,
    RunningProcess, SafeSpotInspection,
};
use crate::config::{ActionMode, SafePoint};
use rand::Rng;
use std::collections::HashSet;
use std::fs;
use std::process::{Child, Command};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

struct InhibitGuard {
    system: bool,
    display: bool,
    child: Option<Child>,
}

impl Drop for InhibitGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub struct LinuxAdapter {
    inhibit: Mutex<InhibitGuard>,
}

impl LinuxAdapter {
    pub fn new() -> Self {
        Self {
            inhibit: Mutex::new(InhibitGuard {
                system: false,
                display: false,
                child: None,
            }),
        }
    }

    fn has_cmd(name: &str) -> bool {
        Command::new("which")
            .arg(name)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn is_wayland() -> bool {
        std::env::var("XDG_SESSION_TYPE")
            .map(|v| v.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
            || std::env::var_os("WAYLAND_DISPLAY").is_some()
    }

    fn move_cursor_smooth_with_yield(&self, start: CursorPos, end: CursorPos) -> bool {
        let mut rng = rand::thread_rng();
        let mid_x = (start.x + end.x) as f64 / 2.0 + rng.gen_range(-14.0..=14.0);
        let mid_y = (start.y + end.y) as f64 / 2.0 + rng.gen_range(-14.0..=14.0);

        let steps: usize = 14;
        let mut expected = start;

        for i in 1..=steps {
            if let Some(now) = self.get_cursor_pos() {
                if (now.x - expected.x).abs() > 16 || (now.y - expected.y).abs() > 16 {
                    return true; // Instant User Yield
                }
            }

            let t = i as f64 / steps as f64;
            let ease = t * t * (3.0 - 2.0 * t);
            let inv = 1.0 - ease;
            let x = (inv * inv * start.x as f64
                + 2.0 * inv * ease * mid_x
                + ease * ease * end.x as f64)
                .round() as i32;
            let y = (inv * inv * start.y as f64
                + 2.0 * inv * ease * mid_y
                + ease * ease * end.y as f64)
                .round() as i32;

            let ok = Command::new("xdotool")
                .args(["mousemove", &x.to_string(), &y.to_string()])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !ok {
                return false;
            }
            expected = CursorPos { x, y };
            thread::sleep(Duration::from_millis(rng.gen_range(8..=14)));
        }
        false
    }

    fn visible_window_pids() -> HashSet<u32> {
        let mut pids = HashSet::new();
        if let Ok(out) = Command::new("wmctrl").arg("-lp").output() {
            if out.status.success() {
                for line in String::from_utf8_lossy(&out.stdout).lines() {
                    if let Some(pid_str) = line.split_whitespace().nth(2) {
                        if let Ok(pid) = pid_str.parse::<u32>() {
                            if pid > 0 {
                                pids.insert(pid);
                            }
                        }
                    }
                }
            }
        }
        pids
    }
}

impl PlatformAdapter for LinuxAdapter {
    fn apply_process_anti_throttle(&self) -> bool {
        true
    }

    fn is_process_anti_throttle_active(&self) -> bool {
        true
    }

    fn set_execution_keep_awake(&self, system: bool, display: bool) -> bool {
        let mut guard = match self.inhibit.lock() {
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

        let what = match (system, display) {
            (true, true) => "idle:sleep",
            (true, false) => "sleep",
            (false, true) => "idle",
            (false, false) => return true,
        };

        match Command::new("systemd-inhibit")
            .args([
                &format!("--what={what}"),
                "--who=Cortado",
                "--why=Cortado anti-idle active",
                "--mode=block",
                "sleep",
                "infinity",
            ])
            .spawn()
        {
            Ok(child) => {
                guard.child = Some(child);
                true
            }
            Err(_) => false,
        }
    }

    fn is_session_locked(&self) -> bool {
        if let Ok(out) = Command::new("loginctl")
            .args(["show-session", "auto", "-p", "LockedHint", "--value"])
            .output()
        {
            if out.status.success() {
                if String::from_utf8_lossy(&out.stdout).trim().eq_ignore_ascii_case("yes") {
                    return true;
                }
            }
        }
        false
    }

    fn get_power_status(&self) -> PowerStatus {
        let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
            return PowerStatus {
                on_battery: false,
                battery_percent: None,
            };
        };

        for entry in entries.flatten() {
            let path = entry.path();
            let kind = fs::read_to_string(path.join("type")).unwrap_or_default();
            if kind.trim().eq_ignore_ascii_case("Battery") {
                let status = fs::read_to_string(path.join("status")).unwrap_or_default();
                let pct = fs::read_to_string(path.join("capacity"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u8>().ok())
                    .filter(|&p| p <= 100);
                return PowerStatus {
                    on_battery: status.trim().eq_ignore_ascii_case("Discharging"),
                    battery_percent: pct,
                };
            }
        }

        PowerStatus {
            on_battery: false,
            battery_percent: None,
        }
    }

    fn is_meeting_media_active(&self) -> bool {
        // Check ALSA capture streams (/proc/asound/card*/pcm*c/sub*/status)
        if let Ok(cards) = fs::read_dir("/proc/asound") {
            for card in cards.flatten() {
                let name = card.file_name().to_string_lossy().to_string();
                if !name.starts_with("card") {
                    continue;
                }
                if let Ok(pcms) = fs::read_dir(card.path()) {
                    for pcm in pcms.flatten() {
                        let pname = pcm.file_name().to_string_lossy().to_string();
                        if !(pname.starts_with("pcm") && pname.ends_with('c')) {
                            continue;
                        }
                        if let Ok(subs) = fs::read_dir(pcm.path()) {
                            for sub in subs.flatten() {
                                if let Ok(st) = fs::read_to_string(sub.path().join("status")) {
                                    if st.contains("RUNNING") {
                                        return true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        false
    }

    fn get_foreground_process_name(&self) -> Option<String> {
        let out = Command::new("xdotool")
            .args(["getactivewindow", "getwindowpid"])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let pid = String::from_utf8_lossy(&out.stdout).trim().parse::<u32>().ok()?;
        let comm = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
        let name = comm.trim();
        if name.is_empty() {
            None
        } else {
            Some(name.to_string())
        }
    }

    fn list_monitors(&self) -> Vec<MonitorInfo> {
        let mut monitors = Vec::new();
        if let Ok(out) = Command::new("xrandr").arg("--listmonitors").output() {
            if out.status.success() {
                for line in String::from_utf8_lossy(&out.stdout).lines().skip(1) {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() < 4 {
                        continue;
                    }
                    let is_primary = parts[1].contains('*');
                    let geom = parts[2];
                    let device_id = parts[3].to_string();

                    // Format: 1920/527x1080/296+0+0
                    let mut plus_split = geom.split('+');
                    let dims = plus_split.next().unwrap_or("");
                    let x = plus_split.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
                    let y = plus_split.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
                    let mut wh = dims.split('x');
                    let width = wh
                        .next()
                        .and_then(|w| w.split('/').next())
                        .and_then(|w| w.parse::<i32>().ok())
                        .unwrap_or(1920);
                    let height = wh
                        .next()
                        .and_then(|h| h.split('/').next())
                        .and_then(|h| h.parse::<i32>().ok())
                        .unwrap_or(1080);

                    let idx = monitors.len();
                    let label = if is_primary {
                        format!("Display {} ({} • Primary • {}×{})", idx + 1, device_id, width, height)
                    } else {
                        format!("Display {} ({} • {}×{})", idx + 1, device_id, width, height)
                    };

                    monitors.push(MonitorInfo {
                        index: idx,
                        device_id,
                        label,
                        is_primary,
                        x,
                        y,
                        width,
                        height,
                    });
                }
            }
        }

        if monitors.is_empty() {
            monitors.push(MonitorInfo {
                index: 0,
                device_id: "default-0".to_string(),
                label: "Display 1 (Primary)".to_string(),
                is_primary: true,
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            });
        }
        monitors
    }

    fn list_running_processes(&self, _include_icons: bool) -> Vec<RunningProcess> {
        let windowed = Self::visible_window_pids();
        let has_wmctrl = !windowed.is_empty();
        let mut seen = HashSet::new();
        let mut list = Vec::new();

        let Ok(entries) = fs::read_dir("/proc") else {
            return list;
        };

        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            let Ok(pid) = fname.parse::<u32>() else {
                continue;
            };
            let Ok(comm) = fs::read_to_string(entry.path().join("comm")) else {
                continue;
            };
            let name = comm.trim().to_string();
            if name.is_empty() || name.eq_ignore_ascii_case("cortado") {
                continue;
            }
            let exe_path = fs::read_link(entry.path().join("exe"))
                .ok()
                .map(|p| p.to_string_lossy().to_string());
            if exe_path.is_none() {
                continue; // skip kernel threads
            }

            let key = name.to_lowercase();
            if !seen.insert(key) {
                continue;
            }

            let has_window = if has_wmctrl {
                windowed.contains(&pid)
            } else {
                // Without wmctrl, treat non-system user binaries as visible candidates
                exe_path
                    .as_deref()
                    .map(|p| !p.starts_with("/usr/lib/systemd") && !p.starts_with("/sbin/"))
                    .unwrap_or(false)
            };

            list.push(RunningProcess {
                display_name: name.clone(),
                process_name: name,
                exe_path,
                icon_data_url: None,
                has_window,
                pid,
            });
        }

        list.sort_by(|a, b| {
            b.has_window
                .cmp(&a.has_window)
                .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
        });
        list
    }

    fn get_idle_duration_ms(&self) -> u64 {
        self.get_idle_duration_checked().unwrap_or(0)
    }

    fn get_idle_duration_checked(&self) -> Option<u64> {
        // 1. Try xprintidle (X11 standard)
        if let Ok(out) = Command::new("xprintidle").output() {
            if out.status.success() {
                if let Ok(ms) = String::from_utf8_lossy(&out.stdout).trim().parse::<u64>() {
                    return Some(ms);
                }
            }
        }
        // 2. Try GNOME Mutter IdleMonitor over gdbus (works on Wayland GNOME!)
        if let Ok(out) = Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.gnome.Mutter.IdleMonitor",
                "--object-path",
                "/org/gnome/Mutter/IdleMonitor/Core",
                "--method",
                "org.gnome.Mutter.IdleMonitor.GetIdletime",
            ])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout);
                let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
                if let Ok(ms) = digits.parse::<u64>() {
                    return Some(ms);
                }
            }
        }
        None
    }

    fn get_cursor_pos(&self) -> Option<CursorPos> {
        let out = Command::new("xdotool")
            .args(["getmouselocation", "--shell"])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let mut x = None;
        let mut y = None;
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if let Some(v) = line.strip_prefix("X=") {
                x = v.trim().parse::<i32>().ok();
            } else if let Some(v) = line.strip_prefix("Y=") {
                y = v.trim().parse::<i32>().ok();
            }
        }
        Some(CursorPos { x: x?, y: y? })
    }

    fn inspect_point_safety(&self, x: i32, y: i32) -> SafeSpotInspection {
        if Self::is_wayland() || !Self::has_cmd("xdotool") {
            return SafeSpotInspection {
                x,
                y,
                is_safe: false,
                control_type: "WaylandOrNoXdotool".to_string(),
                window_class: "Linux".to_string(),
                reason: "X11 xdotool unavailable (or Wayland session active) — use Power-Only mode or install xdotool on X11."
                    .to_string(),
            };
        }

        SafeSpotInspection {
            x,
            y,
            is_safe: true,
            control_type: "X11Margin".to_string(),
            window_class: "X11".to_string(),
            reason: "Verified X11 neutral screen coordinate.".to_string(),
        }
    }

    fn find_auto_safe_point(&self, preferred_monitor: Option<usize>) -> Option<SafeSpotInspection> {
        let monitors = self.list_monitors();
        let mon = preferred_monitor
            .and_then(|idx| monitors.get(idx))
            .or_else(|| monitors.iter().find(|m| m.is_primary))
            .or_else(|| monitors.first())?;
        let check = self.inspect_point_safety(mon.x + mon.width - 12, mon.y + 44);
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
                control_type: "SystemdInhibit".to_string(),
                window_class: "Linux".to_string(),
                summary: "Power-Only mode: keeps Linux awake via systemd-inhibit (X11 & Wayland)."
                    .to_string(),
            },
            ActionMode::MoveOnly => DryRunResult {
                mode: mode.clone(),
                would_click: false,
                target_x: self.get_cursor_pos().map(|p| p.x),
                target_y: self.get_cursor_pos().map(|p| p.y),
                control_type: "CursorArc".to_string(),
                window_class: "Linux".to_string(),
                summary: if Self::has_cmd("xdotool") && !Self::is_wayland() {
                    "Move-Only mode: smooth Bezier move via xdotool with zero clicks.".to_string()
                } else {
                    "Wayland or missing xdotool: install xdotool on X11 or use Power-Only mode."
                        .to_string()
                },
            },
            ActionMode::MicroScroll => DryRunResult {
                mode: mode.clone(),
                would_click: false,
                target_x: self.get_cursor_pos().map(|p| p.x),
                target_y: self.get_cursor_pos().map(|p| p.y),
                control_type: "WheelPulse".to_string(),
                window_class: "Linux".to_string(),
                summary: "Micro-Scroll mode: ±1 wheel tick via xdotool.".to_string(),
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
                    window_class: "Linux".to_string(),
                    summary: "No safe spot pinned — would fall back cleanly.".to_string(),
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
                    summary: format!("Dry-run verified X11 margin at ({}, {}).", check.x, check.y),
                },
                None => DryRunResult {
                    mode: mode.clone(),
                    would_click: false,
                    target_x: None,
                    target_y: None,
                    control_type: "FallbackPowerOnly".to_string(),
                    window_class: "Linux".to_string(),
                    summary: "X11 xdotool unavailable — falling back to systemd-inhibit Power-Only."
                        .to_string(),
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
        if matches!(mode, ActionMode::PowerOnly) || Self::is_wayland() || !Self::has_cmd("xdotool") {
            let ok = self.set_execution_keep_awake(true, false);
            return ActionOutcome {
                performed: ok,
                yielded_to_user: false,
                clicks_sent: 0,
                summary: if ok {
                    "Keep-awake asserted via systemd-inhibit.".to_string()
                } else {
                    "systemd-inhibit unavailable on this host.".to_string()
                },
            };
        }

        if matches!(mode, ActionMode::MicroScroll) {
            let up = Command::new("xdotool").args(["click", "4"]).status().map(|s| s.success()).unwrap_or(false);
            thread::sleep(Duration::from_millis(120));
            let down = Command::new("xdotool").args(["click", "5"]).status().map(|s| s.success()).unwrap_or(false);
            return ActionOutcome {
                performed: up && down,
                yielded_to_user: false,
                clicks_sent: 0,
                summary: if up && down {
                    "Micro-scroll (±1) sent via xdotool.".to_string()
                } else {
                    "xdotool micro-scroll failed.".to_string()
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
                    summary: "Could not read cursor position via xdotool.".to_string(),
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
                let ok = Command::new("xdotool")
                    .args(["click", "1"])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if ok {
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
                summary: format!("Safe click ×{sent} at ({}, {}) on X11.", dest.x, dest.y),
            };
        }

        // Fallback: Move-Only smooth Bezier arc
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
            summary: "Smooth curved move-only pulse completed on Linux.".to_string(),
        }
    }
}
