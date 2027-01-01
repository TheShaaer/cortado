use super::{ActionOutcome, CursorPos, PlatformAdapter, RunningProcess, SafeSpotInspection};
use crate::config::{ActionMode, SafePoint};
use rand::Rng;
use std::collections::{HashMap, HashSet};
use std::mem::{size_of, zeroed};
use std::thread;
use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, POINT, RECT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, OpenInputDesktop, DESKTOP_ACCESS_FLAGS, DESKTOP_CONTROL_FLAGS,
};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{
    GetCurrentProcess, ProcessPowerThrottling, SetProcessInformation,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_STATE,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, UIA_ButtonControlTypeId, UIA_CheckBoxControlTypeId,
    UIA_ComboBoxControlTypeId, UIA_CONTROLTYPE_ID, UIA_DataItemControlTypeId,
    UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_GroupControlTypeId,
    UIA_HyperlinkControlTypeId, UIA_ImageControlTypeId, UIA_ListItemControlTypeId,
    UIA_MenuBarControlTypeId, UIA_MenuControlTypeId, UIA_MenuItemControlTypeId,
    UIA_PaneControlTypeId, UIA_RadioButtonControlTypeId, UIA_ScrollBarControlTypeId,
    UIA_SeparatorControlTypeId, UIA_SliderControlTypeId, UIA_SplitButtonControlTypeId,
    UIA_StatusBarControlTypeId, UIA_TabItemControlTypeId, UIA_TableControlTypeId,
    UIA_TextControlTypeId, UIA_TitleBarControlTypeId, UIA_TreeItemControlTypeId,
    UIA_WindowControlTypeId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, SendInput, INPUT, INPUT_0, INPUT_MOUSE, LASTINPUTINFO, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK,
    MOUSEINPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetClassNameW, GetCursorPos, GetSystemMetrics, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    WindowFromPoint, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

const DESKTOP_READOBJECTS_FLAG: u32 = 0x0001;

const SYSTEM_NOISE_PROCS: &[&str] = &[
    "svchost.exe",
    "conhost.exe",
    "csrss.exe",
    "smss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "winlogon.exe",
    "dwm.exe",
    "fontdrvhost.exe",
    "sihost.exe",
    "taskhostw.exe",
    "runtimebroker.exe",
    "ctfmon.exe",
    "dllhost.exe",
    "wmiprvse.exe",
    "spoolsv.exe",
    "searchindexer.exe",
    "securityhealthservice.exe",
    "system",
    "registry",
    "idle",
    "memory compression",
    "audiodg.exe",
    "smartscreen.exe",
    "applicationframehost.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "textinputhost.exe",
    "cortado.exe",
];

pub struct WindowsAdapter;

impl WindowsAdapter {
    pub fn new() -> Self {
        Self
    }

    fn utf16_to_string(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    fn to_virtual_desktop_coords(x: i32, y: i32) -> (i32, i32) {
        unsafe {
            let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
            let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);

            let norm_x = (((x - vx) as f64) * 65535.0 / ((vw - 1).max(1) as f64)).round() as i32;
            let norm_y = (((y - vy) as f64) * 65535.0 / ((vh - 1).max(1) as f64)).round() as i32;
            (norm_x.clamp(0, 65535), norm_y.clamp(0, 65535))
        }
    }

    fn send_absolute_mouse_move(x: i32, y: i32) {
        let (dx, dy) = Self::to_virtual_desktop_coords(x, y);
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe {
            SendInput(&[input], size_of::<INPUT>() as i32);
        }
    }

    fn send_left_click() {
        let inputs = [
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: 0,
                        dwFlags: MOUSEEVENTF_LEFTDOWN,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: 0,
                        dwFlags: MOUSEEVENTF_LEFTUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
        ];
        unsafe {
            SendInput(&inputs, size_of::<INPUT>() as i32);
        }
    }

    /// Moves cursor along a gentle quadratic Bezier arc while watching for physical user movement.
    /// Returns `Ok(())` if completed, or `Err(())` if the user physically took control (Instant Yield).
    fn move_cursor_smooth_with_yield(&self, from: CursorPos, to: CursorPos) -> Result<(), ()> {
        let mut rng = rand::thread_rng();
        let dx = (to.x - from.x) as f64;
        let dy = (to.y - from.y) as f64;
        let dist = (dx * dx + dy * dy).sqrt();
        let steps = ((dist / 22.0).round() as i32).clamp(10, 28);

        // Gentle perpendicular curve offset for natural human arc
        let mid_x = (from.x + to.x) as f64 / 2.0 + rng.gen_range(-24.0..=24.0);
        let mid_y = (from.y + to.y) as f64 / 2.0 + rng.gen_range(-18.0..=18.0);

        let mut expected = from;
        for step in 1..=steps {
            // Check whether the physical user moved the cursor away from our last set point
            if let Some(actual) = self.get_cursor_pos() {
                let err_x = (actual.x - expected.x).abs();
                let err_y = (actual.y - expected.y).abs();
                if err_x > 14 || err_y > 14 {
                    return Err(());
                }
            }

            let t = step as f64 / steps as f64;
            // Smooth ease-in-out cubic
            let ease = if t < 0.5 {
                4.0 * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
            };
            let inv = 1.0 - ease;
            let nx = (inv * inv * from.x as f64 + 2.0 * inv * ease * mid_x + ease * ease * to.x as f64)
                .round() as i32;
            let ny = (inv * inv * from.y as f64 + 2.0 * inv * ease * mid_y + ease * ease * to.y as f64)
                .round() as i32;

            Self::send_absolute_mouse_move(nx, ny);
            expected = CursorPos { x: nx, y: ny };
            thread::sleep(Duration::from_millis(rng.gen_range(10..=16)));
        }

        Ok(())
    }

    #[allow(non_upper_case_globals)]
    fn classify_uia_control(ctrl_id: UIA_CONTROLTYPE_ID) -> (&'static str, bool) {
        match ctrl_id {
            UIA_PaneControlTypeId => ("Pane", true),
            UIA_WindowControlTypeId => ("Window", true),
            UIA_GroupControlTypeId => ("Group", true),
            UIA_TextControlTypeId => ("Text", true),
            UIA_ImageControlTypeId => ("Image", true),
            UIA_StatusBarControlTypeId => ("StatusBar", true),
            UIA_SeparatorControlTypeId => ("Separator", true),
            UIA_TitleBarControlTypeId => ("TitleBar", true),
            // Explicitly interactive / unsafe controls
            UIA_ButtonControlTypeId => ("Button", false),
            UIA_EditControlTypeId => ("Edit", false),
            UIA_DocumentControlTypeId => ("Document", false),
            UIA_HyperlinkControlTypeId => ("Hyperlink", false),
            UIA_ListItemControlTypeId => ("ListItem", false),
            UIA_MenuItemControlTypeId => ("MenuItem", false),
            UIA_MenuControlTypeId => ("Menu", false),
            UIA_MenuBarControlTypeId => ("MenuBar", false),
            UIA_CheckBoxControlTypeId => ("CheckBox", false),
            UIA_RadioButtonControlTypeId => ("RadioButton", false),
            UIA_ComboBoxControlTypeId => ("ComboBox", false),
            UIA_TabItemControlTypeId => ("TabItem", false),
            UIA_TreeItemControlTypeId => ("TreeItem", false),
            UIA_SliderControlTypeId => ("Slider", false),
            UIA_ScrollBarControlTypeId => ("ScrollBar", false),
            UIA_SplitButtonControlTypeId => ("SplitButton", false),
            UIA_DataItemControlTypeId => ("DataItem", false),
            UIA_TableControlTypeId => ("Table", false),
            _ => ("InteractiveOrUnknown", false),
        }
    }

    fn window_class_at_point(x: i32, y: i32) -> String {
        unsafe {
            let hwnd = WindowFromPoint(POINT { x, y });
            if hwnd.0.is_null() {
                return String::new();
            }
            let mut buf = [0u16; 128];
            let len = GetClassNameW(hwnd, &mut buf);
            if len > 0 {
                String::from_utf16_lossy(&buf[..len as usize])
            } else {
                String::new()
            }
        }
    }

    fn taskbar_rect() -> Option<RECT> {
        unsafe {
            let wide: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
            let hwnd = FindWindowW(PCWSTR(wide.as_ptr()), PCWSTR::null()).ok()?;
            if hwnd.0.is_null() {
                return None;
            }
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_ok() {
                Some(rect)
            } else {
                None
            }
        }
    }
}

struct EnumWindowsCollector {
    visible_titles: HashMap<u32, String>,
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if IsWindowVisible(hwnd).as_bool() {
        let len = GetWindowTextLengthW(hwnd);
        if len > 0 {
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != 0 {
                let mut buf = vec![0u16; (len + 1) as usize];
                let copied = GetWindowTextW(hwnd, &mut buf);
                if copied > 0 {
                    let title = String::from_utf16_lossy(&buf[..copied as usize]);
                    let collector = &mut *(lparam.0 as *mut EnumWindowsCollector);
                    collector.visible_titles.entry(pid).or_insert(title);
                }
            }
        }
    }
    BOOL(1)
}

impl PlatformAdapter for WindowsAdapter {
    fn apply_process_anti_throttle(&self) -> bool {
        unsafe {
            let state = PROCESS_POWER_THROTTLING_STATE {
                Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                StateMask: 0, // Explicitly disable EcoQoS throttling for reliable timer ticks
            };
            SetProcessInformation(
                GetCurrentProcess(),
                ProcessPowerThrottling,
                &state as *const _ as *const _,
                size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            )
            .is_ok()
        }
    }

    fn set_execution_keep_awake(&self, system: bool, display: bool) -> bool {
        unsafe {
            let mut flags = ES_CONTINUOUS;
            if system {
                flags |= ES_SYSTEM_REQUIRED;
            }
            if display {
                flags |= ES_DISPLAY_REQUIRED;
            }
            let prev = SetThreadExecutionState(flags);
            prev.0 != 0
        }
    }

    fn is_session_locked(&self) -> bool {
        unsafe {
            match OpenInputDesktop(
                DESKTOP_CONTROL_FLAGS(0),
                false,
                DESKTOP_ACCESS_FLAGS(DESKTOP_READOBJECTS_FLAG),
            ) {
                Ok(hdesk) => {
                    let _ = CloseDesktop(hdesk);
                    false
                }
                Err(_) => true,
            }
        }
    }

    fn list_running_processes(&self) -> Vec<RunningProcess> {
        let mut collector = EnumWindowsCollector {
            visible_titles: HashMap::new(),
        };
        unsafe {
            let _ = EnumWindows(
                Some(enum_windows_proc),
                LPARAM(&mut collector as *mut EnumWindowsCollector as isize),
            );
        }

        let mut seen = HashSet::new();
        let mut results = Vec::new();

        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return results;
            };

            let mut entry: PROCESSENTRY32W = zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

            if Process32FirstW(snapshot, &mut entry).is_ok() {
                loop {
                    let exe = Self::utf16_to_string(&entry.szExeFile);
                    let lower = exe.to_ascii_lowercase();
                    if !exe.is_empty() && !SYSTEM_NOISE_PROCS.contains(&lower.as_str()) {
                        let has_window = collector.visible_titles.contains_key(&entry.th32ProcessID);
                        let display_name = collector
                            .visible_titles
                            .get(&entry.th32ProcessID)
                            .cloned()
                            .unwrap_or_else(|| exe.trim_end_matches(".exe").to_string());

                        if seen.insert(lower.clone()) {
                            results.push(RunningProcess {
                                process_name: exe,
                                display_name,
                                has_window,
                                pid: entry.th32ProcessID,
                            });
                        } else if has_window {
                            // Upgrade existing entry if another instance of the same exe owns a visible window
                            if let Some(existing) = results
                                .iter_mut()
                                .find(|p| p.process_name.eq_ignore_ascii_case(&exe))
                            {
                                existing.has_window = true;
                                existing.display_name = display_name;
                            }
                        }
                    }

                    if Process32NextW(snapshot, &mut entry).is_err() {
                        break;
                    }
                }
            }

            let _ = CloseHandle(snapshot);
        }

        // Show visible desktop applications first, then background processes alphabetically
        results.sort_by(|a, b| {
            b.has_window
                .cmp(&a.has_window)
                .then_with(|| a.process_name.to_ascii_lowercase().cmp(&b.process_name.to_ascii_lowercase()))
        });
        results
    }

    fn get_idle_duration_ms(&self) -> u64 {
        unsafe {
            let mut lii = LASTINPUTINFO {
                cbSize: size_of::<LASTINPUTINFO>() as u32,
                dwTime: 0,
            };
            if GetLastInputInfo(&mut lii).as_bool() {
                let now = GetTickCount();
                now.wrapping_sub(lii.dwTime) as u64
            } else {
                0
            }
        }
    }

    fn get_cursor_pos(&self) -> Option<CursorPos> {
        unsafe {
            let mut pt = POINT::default();
            if GetCursorPos(&mut pt).is_ok() {
                Some(CursorPos { x: pt.x, y: pt.y })
            } else {
                None
            }
        }
    }

    fn inspect_point_safety(&self, x: i32, y: i32) -> SafeSpotInspection {
        let window_class = Self::window_class_at_point(x, y);

        // Desktop wallpaper / empty desktop surface is always safe
        if window_class == "Progman" || window_class == "WorkerW" {
            return SafeSpotInspection {
                x,
                y,
                is_safe: true,
                control_type: "Desktop".to_string(),
                window_class,
                reason: "Empty Windows desktop surface".to_string(),
            };
        }

        // Inspect via Windows UI Automation (COM)
        unsafe {
            let com_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            let should_uninit = com_hr.is_ok();

            let result = (|| -> Option<SafeSpotInspection> {
                let uia: IUIAutomation =
                    CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
                let elem = uia.ElementFromPoint(POINT { x, y }).ok()?;
                let ctrl_type = elem.CurrentControlType().ok()?;
                let (label, is_safe) = Self::classify_uia_control(ctrl_type);
                let reason = if is_safe {
                    format!("Verified non-interactive UIA element ({label})")
                } else {
                    format!("Skipped interactive UIA control ({label})")
                };
                Some(SafeSpotInspection {
                    x,
                    y,
                    is_safe,
                    control_type: label.to_string(),
                    window_class: window_class.clone(),
                    reason,
                })
            })();

            if should_uninit {
                CoUninitialize();
            }

            if let Some(inspected) = result {
                return inspected;
            }
        }

        // Conservative fallback: if UIA failed, only trust empty taskbar shell class
        let fallback_safe = window_class == "Shell_TrayWnd";
        SafeSpotInspection {
            x,
            y,
            is_safe: fallback_safe,
            control_type: "Unknown".to_string(),
            window_class,
            reason: if fallback_safe {
                "Empty taskbar shell area".to_string()
            } else {
                "Could not verify empty space; avoiding click".to_string()
            },
        }
    }

    fn find_auto_safe_point(&self) -> Option<SafeSpotInspection> {
        let mut candidates: Vec<(i32, i32)> = Vec::new();

        // 1. Prioritize empty spots along the Windows Taskbar (rarely disrupts open work windows!)
        if let Some(tb) = Self::taskbar_rect() {
            let width = (tb.right - tb.left).max(1);
            let mid_y = tb.top + ((tb.bottom - tb.top) / 2);
            for pct in [68, 74, 62, 78, 56, 82, 22, 16] {
                let cx = tb.left + (width * pct / 100);
                candidates.push((cx, mid_y));
            }
        }

        // 2. Also check small offsets near the current cursor position
        if let Some(cur) = self.get_cursor_pos() {
            for (ox, oy) in [(0, 0), (16, 0), (-16, 0), (0, 16), (0, -16)] {
                candidates.push((cur.x + ox, cur.y + oy));
            }
        }

        for (x, y) in candidates {
            let inspection = self.inspect_point_safety(x, y);
            if inspection.is_safe {
                return Some(inspection);
            }
        }

        None
    }

    fn perform_safe_action(
        &self,
        mode: &ActionMode,
        safe_point: Option<&SafePoint>,
        click_count: u8,
        return_cursor: bool,
    ) -> ActionOutcome {
        let Some(origin) = self.get_cursor_pos() else {
            return ActionOutcome {
                performed: false,
                yielded_to_user: false,
                clicks_sent: 0,
                summary: "Could not read current cursor position.".to_string(),
            };
        };

        let mut rng = rand::thread_rng();
        let clicks = click_count.clamp(1, 5);

        match mode {
            ActionMode::MoveOnly => {
                let offset_x = rng.gen_range(28..=65) * if rng.gen_bool(0.5) { 1 } else { -1 };
                let offset_y = rng.gen_range(18..=45) * if rng.gen_bool(0.5) { 1 } else { -1 };
                let target = CursorPos {
                    x: origin.x + offset_x,
                    y: origin.y + offset_y,
                };

                if self.move_cursor_smooth_with_yield(origin, target).is_err() {
                    return ActionOutcome {
                        performed: false,
                        yielded_to_user: true,
                        clicks_sent: 0,
                        summary: "Yielded immediately to physical mouse movement.".to_string(),
                    };
                }

                thread::sleep(Duration::from_millis(rng.gen_range(80..=150)));

                if return_cursor && self.move_cursor_smooth_with_yield(target, origin).is_err() {
                    return ActionOutcome {
                        performed: true,
                        yielded_to_user: true,
                        clicks_sent: 0,
                        summary: "Smooth movement completed; yielded during return.".to_string(),
                    };
                }

                ActionOutcome {
                    performed: true,
                    yielded_to_user: false,
                    clicks_sent: 0,
                    summary: format!(
                        "Smooth natural cursor move ({offset_x:+}px, {offset_y:+}px) — no clicks."
                    ),
                }
            }

            ActionMode::PinnedSafeSpot => {
                let Some(sp) = safe_point else {
                    // Graceful fallback to move-only if user hasn't pinned a spot yet
                    return self.perform_safe_action(
                        &ActionMode::MoveOnly,
                        None,
                        clicks,
                        return_cursor,
                    );
                };

                let target = CursorPos {
                    x: sp.x + rng.gen_range(-2..=2),
                    y: sp.y + rng.gen_range(-2..=2),
                };

                if self.move_cursor_smooth_with_yield(origin, target).is_err() {
                    return ActionOutcome {
                        performed: false,
                        yielded_to_user: true,
                        clicks_sent: 0,
                        summary: "Yielded immediately to physical mouse movement.".to_string(),
                    };
                }

                let mut sent = 0;
                for i in 0..clicks {
                    if let Some(cur) = self.get_cursor_pos() {
                        if (cur.x - target.x).abs() > 14 || (cur.y - target.y).abs() > 14 {
                            return ActionOutcome {
                                performed: sent > 0,
                                yielded_to_user: true,
                                clicks_sent: sent,
                                summary: "Yielded to user before completing safe clicks.".to_string(),
                            };
                        }
                    }
                    Self::send_left_click();
                    sent += 1;
                    if i + 1 < clicks {
                        thread::sleep(Duration::from_millis(rng.gen_range(110..=190)));
                    }
                }

                thread::sleep(Duration::from_millis(rng.gen_range(60..=110)));

                if return_cursor && self.move_cursor_smooth_with_yield(target, origin).is_err() {
                    return ActionOutcome {
                        performed: true,
                        yielded_to_user: true,
                        clicks_sent: sent,
                        summary: format!(
                            "Clicked pinned safe spot ({}, {}) x{sent}; yielded on return.",
                            sp.x, sp.y
                        ),
                    };
                }

                ActionOutcome {
                    performed: true,
                    yielded_to_user: false,
                    clicks_sent: sent,
                    summary: format!(
                        "Safe click x{sent} at pinned spot ({}, {}) — cursor restored.",
                        sp.x, sp.y
                    ),
                }
            }

            ActionMode::AutoEmptySpace => {
                if let Some(spot) = self.find_auto_safe_point() {
                    let target = CursorPos {
                        x: spot.x,
                        y: spot.y,
                    };

                    if self.move_cursor_smooth_with_yield(origin, target).is_err() {
                        return ActionOutcome {
                            performed: false,
                            yielded_to_user: true,
                            clicks_sent: 0,
                            summary: "Yielded immediately to physical mouse movement.".to_string(),
                        };
                    }

                    let mut sent = 0;
                    for i in 0..clicks {
                        if let Some(cur) = self.get_cursor_pos() {
                            if (cur.x - target.x).abs() > 14 || (cur.y - target.y).abs() > 14 {
                                return ActionOutcome {
                                    performed: sent > 0,
                                    yielded_to_user: true,
                                    clicks_sent: sent,
                                    summary: "Yielded to user during auto-safe clicks.".to_string(),
                                };
                            }
                        }
                        Self::send_left_click();
                        sent += 1;
                        if i + 1 < clicks {
                            thread::sleep(Duration::from_millis(rng.gen_range(110..=190)));
                        }
                    }

                    thread::sleep(Duration::from_millis(rng.gen_range(60..=110)));

                    if return_cursor && self.move_cursor_smooth_with_yield(target, origin).is_err() {
                        return ActionOutcome {
                            performed: true,
                            yielded_to_user: true,
                            clicks_sent: sent,
                            summary: format!(
                                "Auto-safe click x{sent} on {} ({}, {}); yielded on return.",
                                spot.control_type, spot.x, spot.y
                            ),
                        };
                    }

                    ActionOutcome {
                        performed: true,
                        yielded_to_user: false,
                        clicks_sent: sent,
                        summary: format!(
                            "Auto-safe click x{sent} on verified {} at ({}, {}).",
                            spot.control_type, spot.x, spot.y
                        ),
                    }
                } else {
                    // Safety first: never click if no verified non-interactive space was found!
                    let mut fallback = self.perform_safe_action(
                        &ActionMode::MoveOnly,
                        None,
                        clicks,
                        return_cursor,
                    );
                    fallback.summary = format!(
                        "No empty click zone verified; fell back cleanly -> {}",
                        fallback.summary
                    );
                    fallback
                }
            }
        }
    }
}
