use super::{
    ActionOutcome, CursorPos, DryRunResult, MonitorInfo, PlatformAdapter, PowerStatus,
    RunningProcess, SafeSpotInspection,
};
use crate::config::{ActionMode, SafePoint};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use image::codecs::png::PngEncoder;
use image::{ColorType, ImageEncoder};
use rand::Rng;
use std::collections::{HashMap, HashSet};
use std::mem::{size_of, zeroed};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC, GetDIBits,
    GetMonitorInfoW, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC,
    HMONITOR, MONITORINFOEXW,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Power::{
    GetSystemPowerStatus, SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED,
    ES_SYSTEM_REQUIRED, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    REG_QWORD,
};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, OpenInputDesktop, DESKTOP_ACCESS_FLAGS, DESKTOP_CONTROL_FLAGS,
};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessInformation, OpenProcess, ProcessPowerThrottling,
    QueryFullProcessImageNameW, SetProcessInformation, PROCESS_NAME_WIN32,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION,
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
    MOUSEEVENTF_WHEEL, MOUSEINPUT,
};
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, FindWindowW, GetClassNameW, GetCursorPos, GetForegroundWindow,
    GetIconInfo, GetSystemMetrics, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, WindowFromPoint, HICON, ICONINFO,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

const DESKTOP_READOBJECTS_FLAG: u32 = 0x0001;
const MONITORINFOF_PRIMARY: u32 = 0x00000001;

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

pub struct WindowsAdapter {
    icon_cache: Mutex<HashMap<String, Option<String>>>,
}

impl WindowsAdapter {
    pub fn new() -> Self {
        Self {
            icon_cache: Mutex::new(HashMap::new()),
        }
    }

    fn utf16_to_string(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    fn query_process_exe_path(pid: u32) -> Option<String> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(handle);
            if ok && len > 0 {
                Some(String::from_utf16_lossy(&buf[..len as usize]))
            } else {
                None
            }
        }
    }

    /// Extracts the native 32x32 Windows executable icon as a base64 PNG data URL.
    fn extract_exe_icon_data_url(&self, exe_path: &str) -> Option<String> {
        let cache_key = exe_path.to_ascii_lowercase();
        if let Ok(cache) = self.icon_cache.lock() {
            if let Some(cached) = cache.get(&cache_key) {
                return cached.clone();
            }
        }

        let extracted = Self::extract_icon_uncached(exe_path);
        if let Ok(mut cache) = self.icon_cache.lock() {
            cache.insert(cache_key, extracted.clone());
        }
        extracted
    }

    fn extract_icon_uncached(exe_path: &str) -> Option<String> {
        unsafe {
            let wide: Vec<u16> = exe_path.encode_utf16().chain(std::iter::once(0)).collect();
            let mut shfi: SHFILEINFOW = zeroed();
            let res = SHGetFileInfoW(
                PCWSTR(wide.as_ptr()),
                windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
                Some(&mut shfi),
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            );
            if res == 0 || shfi.hIcon.0.is_null() {
                return None;
            }

            let png_url = Self::hicon_to_png_data_url(shfi.hIcon);
            let _ = DestroyIcon(shfi.hIcon);
            png_url
        }
    }

    unsafe fn hicon_to_png_data_url(hicon: HICON) -> Option<String> {
        let mut info: ICONINFO = zeroed();
        if GetIconInfo(hicon, &mut info).is_err() {
            return None;
        }

        let size: i32 = 32;
        let screen_dc = GetDC(HWND::default());
        if screen_dc.0.is_null() {
            if !info.hbmColor.0.is_null() {
                let _ = DeleteObject(info.hbmColor);
            }
            if !info.hbmMask.0.is_null() {
                let _ = DeleteObject(info.hbmMask);
            }
            return None;
        }

        let mem_dc = CreateCompatibleDC(screen_dc);
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = size;
        bmi.bmiHeader.biHeight = -size; // top-down DIB
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;

        let mut bgra = vec![0u8; (size * size * 4) as usize];
        let mut got_color = false;
        if !info.hbmColor.0.is_null() {
            let lines = GetDIBits(
                mem_dc,
                info.hbmColor,
                0,
                size as u32,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            got_color = lines > 0;
        }

        // If all alpha bytes are 0 (legacy non-alpha icon), apply hbmMask transparency
        let has_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);
        if got_color && !has_alpha && !info.hbmMask.0.is_null() {
            let mut mask_bgra = vec![0u8; (size * size * 4) as usize];
            let mlines = GetDIBits(
                mem_dc,
                info.hbmMask,
                0,
                size as u32,
                Some(mask_bgra.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            if mlines > 0 {
                for (c, m) in bgra.chunks_exact_mut(4).zip(mask_bgra.chunks_exact(4)) {
                    c[3] = if m[0] > 127 { 0 } else { 255 };
                }
            } else {
                for c in bgra.chunks_exact_mut(4) {
                    c[3] = 255;
                }
            }
        }

        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(HWND::default(), screen_dc);
        if !info.hbmColor.0.is_null() {
            let _ = DeleteObject(info.hbmColor);
        }
        if !info.hbmMask.0.is_null() {
            let _ = DeleteObject(info.hbmMask);
        }

        if !got_color {
            return None;
        }

        // Convert BGRA -> RGBA
        let mut rgba = Vec::with_capacity(bgra.len());
        for px in bgra.chunks_exact(4) {
            rgba.push(px[2]);
            rgba.push(px[1]);
            rgba.push(px[0]);
            rgba.push(px[3]);
        }

        let mut png_bytes = Vec::new();
        let encoder = PngEncoder::new(&mut png_bytes);
        encoder
            .write_image(&rgba, size as u32, size as u32, ColorType::Rgba8.into())
            .ok()?;

        Some(format!("data:image/png;base64,{}", BASE64.encode(png_bytes)))
    }

    /// Checks Windows CapabilityAccessManager ConsentStore for any actively running webcam/mic app.
    fn is_consent_device_in_use(device_subkey: &str) -> bool {
        unsafe {
            let root_path = format!(
                "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\{device_subkey}"
            );
            if Self::check_consent_key_recursive(&root_path) {
                return true;
            }
            let non_packaged = format!("{root_path}\\NonPackaged");
            Self::check_consent_key_recursive(&non_packaged)
        }
    }

    unsafe fn check_consent_key_recursive(path: &str) -> bool {
        let wide_path: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide_path.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }

        let mut idx: u32 = 0;
        let mut in_use = false;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            if RegEnumKeyExW(
                hkey,
                idx,
                PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                PWSTR::null(),
                None,
                None,
            )
            .is_err()
            {
                break;
            }
            idx += 1;
            let sub_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            if sub_name.eq_ignore_ascii_case("NonPackaged") {
                continue;
            }
            let sub_path = format!("{path}\\{sub_name}");
            if Self::key_has_active_media_session(&sub_path) {
                in_use = true;
                break;
            }
        }
        let _ = RegCloseKey(hkey);
        in_use
    }

    unsafe fn key_has_active_media_session(sub_path: &str) -> bool {
        let wide_path: Vec<u16> = sub_path.encode_utf16().chain(std::iter::once(0)).collect();
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide_path.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }

        let read_qword = |name: &str| -> Option<u64> {
            let wname: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let mut data: u64 = 0;
            let mut data_len = size_of::<u64>() as u32;
            let mut reg_type = REG_QWORD;
            if RegQueryValueExW(
                hkey,
                PCWSTR(wname.as_ptr()),
                None,
                Some(&mut reg_type),
                Some(&mut data as *mut u64 as *mut u8),
                Some(&mut data_len),
            )
            .is_ok()
                && reg_type == REG_QWORD
            {
                Some(data)
            } else {
                None
            }
        };

        let start = read_qword("LastUsedTimeStart").unwrap_or(0);
        let stop = read_qword("LastUsedTimeStop").unwrap_or(1);
        let _ = RegCloseKey(hkey);
        start > 0 && stop == 0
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

    fn send_absolute_mouse_move(x: i32, y: i32) -> bool {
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
        unsafe { SendInput(&[input], size_of::<INPUT>() as i32) == 1 }
    }

    fn send_left_click() -> bool {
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
        unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) == 2 }
    }

    fn send_micro_scroll(delta: i32) -> bool {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: delta as u32,
                    dwFlags: MOUSEEVENTF_WHEEL,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe { SendInput(&[input], size_of::<INPUT>() as i32) == 1 }
    }

    fn move_cursor_smooth_with_yield(&self, from: CursorPos, to: CursorPos) -> Result<(), ()> {
        let mut rng = rand::thread_rng();
        let dx = (to.x - from.x) as f64;
        let dy = (to.y - from.y) as f64;
        let dist = (dx * dx + dy * dy).sqrt();
        let steps = ((dist / 22.0).round() as i32).clamp(10, 28);

        let mid_x = (from.x + to.x) as f64 / 2.0 + rng.gen_range(-24.0..=24.0);
        let mid_y = (from.y + to.y) as f64 / 2.0 + rng.gen_range(-18.0..=18.0);

        let mut expected = from;
        for step in 1..=steps {
            if let Some(actual) = self.get_cursor_pos() {
                if (actual.x - expected.x).abs() > 14 || (actual.y - expected.y).abs() > 14 {
                    return Err(());
                }
            }

            let t = step as f64 / steps as f64;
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

            if !Self::send_absolute_mouse_move(nx, ny) {
                return Err(());
            }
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

unsafe extern "system" fn enum_monitors_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<MonitorInfo>);
    let mut info: MONITORINFOEXW = zeroed();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(hmonitor, &mut info.monitorInfo as *mut _).as_bool() {
        let idx = list.len();
        let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
        let r = info.monitorInfo.rcMonitor;
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        let dev_len = info
            .szDevice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(info.szDevice.len());
        let device_id = String::from_utf16_lossy(&info.szDevice[..dev_len]);
        let label = if is_primary {
            format!("Display {} (Primary • {}×{})", idx + 1, w, h)
        } else {
            format!("Display {} ({}×{})", idx + 1, w, h)
        };
        list.push(MonitorInfo {
            index: idx,
            device_id,
            label,
            is_primary,
            x: r.left,
            y: r.top,
            width: w,
            height: h,
        });
    }
    BOOL(1)
}

impl PlatformAdapter for WindowsAdapter {
    fn apply_process_anti_throttle(&self) -> bool {
        unsafe {
            let state = PROCESS_POWER_THROTTLING_STATE {
                Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                StateMask: 0,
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

    fn is_process_anti_throttle_active(&self) -> bool {
        unsafe {
            let mut state = PROCESS_POWER_THROTTLING_STATE {
                Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ..Default::default()
            };
            if GetProcessInformation(
                GetCurrentProcess(),
                ProcessPowerThrottling,
                (&mut state as *mut PROCESS_POWER_THROTTLING_STATE).cast(),
                size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            )
            .is_ok()
            {
                (state.ControlMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED) != 0
                    && (state.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED) == 0
            } else {
                false
            }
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
            SetThreadExecutionState(flags).0 != 0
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

    fn get_power_status(&self) -> PowerStatus {
        unsafe {
            let mut status = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut status).is_ok() {
                let on_battery = status.ACLineStatus == 0;
                let battery_percent = if status.BatteryLifePercent <= 100 {
                    Some(status.BatteryLifePercent)
                } else {
                    None
                };
                PowerStatus {
                    on_battery,
                    battery_percent,
                }
            } else {
                PowerStatus {
                    on_battery: false,
                    battery_percent: None,
                }
            }
        }
    }

    fn is_meeting_media_active(&self) -> bool {
        Self::is_consent_device_in_use("webcam") || Self::is_consent_device_in_use("microphone")
    }

    fn get_foreground_process_name(&self) -> Option<String> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                return None;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 {
                return None;
            }
            let path = Self::query_process_exe_path(pid)?;
            std::path::Path::new(&path)
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
        }
    }

    fn list_monitors(&self) -> Vec<MonitorInfo> {
        let mut monitors = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(
                HDC::default(),
                None,
                Some(enum_monitors_proc),
                LPARAM(&mut monitors as *mut Vec<MonitorInfo> as isize),
            );
        }
        monitors
    }

    fn list_running_processes(&self, include_icons: bool) -> Vec<RunningProcess> {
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
                        let raw_title = collector.visible_titles.get(&entry.th32ProcessID);
                        let friendly = raw_title
                            .map(|t| {
                                // Use clean app name segment when window titles contain " - AppName"
                                let parts: Vec<&str> = t.split(" - ").collect();
                                if parts.len() >= 2 {
                                    parts.last().unwrap_or(&t.as_str()).trim().to_string()
                                } else {
                                    t.trim().to_string()
                                }
                            })
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| exe.trim_end_matches(".exe").to_string());

                        if seen.insert(lower.clone()) {
                            let exe_path = if include_icons {
                                Self::query_process_exe_path(entry.th32ProcessID)
                            } else {
                                None
                            };
                            let icon_data_url = if include_icons {
                                exe_path
                                    .as_deref()
                                    .and_then(|p| self.extract_exe_icon_data_url(p))
                            } else {
                                None
                            };

                            results.push(RunningProcess {
                                process_name: exe,
                                display_name: friendly,
                                exe_path,
                                icon_data_url,
                                has_window,
                                pid: entry.th32ProcessID,
                            });
                        } else if has_window {
                            if let Some(existing) = results
                                .iter_mut()
                                .find(|p| p.process_name.eq_ignore_ascii_case(&exe))
                            {
                                existing.has_window = true;
                                existing.display_name = friendly;
                                if include_icons && existing.icon_data_url.is_none() {
                                    let exe_path = Self::query_process_exe_path(entry.th32ProcessID);
                                    existing.icon_data_url = exe_path
                                        .as_deref()
                                        .and_then(|p| self.extract_exe_icon_data_url(p));
                                    existing.exe_path = exe_path;
                                }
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

        results.sort_by(|a, b| {
            b.has_window
                .cmp(&a.has_window)
                .then_with(|| a.display_name.to_ascii_lowercase().cmp(&b.display_name.to_ascii_lowercase()))
        });
        results
    }

    fn get_idle_duration_ms(&self) -> u64 {
        self.get_idle_duration_checked().unwrap_or(0)
    }

    fn get_idle_duration_checked(&self) -> Option<u64> {
        unsafe {
            let mut lii = LASTINPUTINFO {
                cbSize: size_of::<LASTINPUTINFO>() as u32,
                dwTime: 0,
            };
            if GetLastInputInfo(&mut lii).as_bool() {
                Some(GetTickCount().wrapping_sub(lii.dwTime) as u64)
            } else {
                None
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

        // Inspect via Windows UI Automation (COM) — ALWAYS Fail-Closed if UIA fails or reports interactive controls!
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

        // Fail-Closed (QA-04): If UI Automation cannot inspect the target, never click blindly.
        SafeSpotInspection {
            x,
            y,
            is_safe: false,
            control_type: "Unverified".to_string(),
            window_class,
            reason: "UI Automation could not verify empty space; fail-closed avoiding click"
                .to_string(),
        }
    }

    fn find_auto_safe_point(&self, preferred_monitor: Option<usize>) -> Option<SafeSpotInspection> {
        let mut candidates: Vec<(i32, i32)> = Vec::new();
        let monitors = self.list_monitors();

        // QA-08: When user explicitly pinned a preferred monitor, restrict candidates strictly to that display
        if let Some(idx) = preferred_monitor {
            if let Some(m) = monitors.get(idx) {
                let tb_y = m.y + m.height - 20;
                for pct in [70, 76, 64, 80, 56, 20, 14] {
                    candidates.push((m.x + (m.width * pct / 100), tb_y));
                }
                for (x, y) in candidates {
                    let inspection = self.inspect_point_safety(x, y);
                    if inspection.is_safe {
                        return Some(inspection);
                    }
                }
                return None;
            }
        }

        if let Some(tb) = Self::taskbar_rect() {
            let width = (tb.right - tb.left).max(1);
            let mid_y = tb.top + ((tb.bottom - tb.top) / 2);
            for pct in [68, 74, 62, 78, 56, 82, 22, 16] {
                candidates.push((tb.left + (width * pct / 100), mid_y));
            }
        }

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

    fn dry_run_action(
        &self,
        mode: &ActionMode,
        safe_point: Option<&SafePoint>,
        preferred_monitor: Option<usize>,
    ) -> DryRunResult {
        match mode {
            ActionMode::PowerOnly => DryRunResult {
                mode: ActionMode::PowerOnly,
                would_click: false,
                target_x: None,
                target_y: None,
                control_type: "PowerAssertion".to_string(),
                window_class: "None".to_string(),
                summary: "Dry-run: Power-only keep-awake (zero mouse or keyboard input)."
                    .to_string(),
            },
            ActionMode::MoveOnly => DryRunResult {
                mode: ActionMode::MoveOnly,
                would_click: false,
                target_x: self.get_cursor_pos().map(|p| p.x),
                target_y: self.get_cursor_pos().map(|p| p.y),
                control_type: "CursorArc".to_string(),
                window_class: "None".to_string(),
                summary: "Dry-run: Smooth curved Bezier cursor move & return (0 clicks)."
                    .to_string(),
            },
            ActionMode::MicroScroll => DryRunResult {
                mode: ActionMode::MicroScroll,
                would_click: false,
                target_x: self.get_cursor_pos().map(|p| p.x),
                target_y: self.get_cursor_pos().map(|p| p.y),
                control_type: "Wheel".to_string(),
                window_class: "ActiveWindow".to_string(),
                summary: "Dry-run: Subtle +1 / -1 wheel micro-scroll without moving cursor."
                    .to_string(),
            },
            ActionMode::PinnedSafeSpot => {
                if let Some(sp) = safe_point {
                    let check = self.inspect_point_safety(sp.x, sp.y);
                    // QA-03: Never report would_click=true for an interactive or unverified control!
                    let summary = if check.is_safe {
                        format!(
                            "Dry-run verified: pinned spot ({}, {}) is safe — {}",
                            sp.x, sp.y, check.reason
                        )
                    } else {
                        format!(
                            "Dry-run rejected: pinned spot ({}, {}) is unsafe — {}",
                            sp.x, sp.y, check.reason
                        )
                    };
                    DryRunResult {
                        mode: ActionMode::PinnedSafeSpot,
                        would_click: check.is_safe,
                        target_x: Some(sp.x),
                        target_y: Some(sp.y),
                        control_type: check.control_type,
                        window_class: check.window_class,
                        summary,
                    }
                } else {
                    DryRunResult {
                        mode: ActionMode::PinnedSafeSpot,
                        would_click: false,
                        target_x: None,
                        target_y: None,
                        control_type: "Unset".to_string(),
                        window_class: "None".to_string(),
                        summary:
                            "Dry-run: No pinned spot set yet — would safely fall back to move-only."
                                .to_string(),
                    }
                }
            }
            ActionMode::AutoEmptySpace => {
                if let Some(spot) = self.find_auto_safe_point(preferred_monitor) {
                    DryRunResult {
                        mode: ActionMode::AutoEmptySpace,
                        would_click: true,
                        target_x: Some(spot.x),
                        target_y: Some(spot.y),
                        control_type: spot.control_type.clone(),
                        window_class: spot.window_class.clone(),
                        summary: format!(
                            "Dry-run verified: ({}, {}) on {} ({}) — safe to click.",
                            spot.x, spot.y, spot.control_type, spot.window_class
                        ),
                    }
                } else {
                    DryRunResult {
                        mode: ActionMode::AutoEmptySpace,
                        would_click: false,
                        target_x: None,
                        target_y: None,
                        control_type: "FallbackMoveOnly".to_string(),
                        window_class: "None".to_string(),
                        summary:
                            "Dry-run: No empty space verified right now — would fall back to move-only."
                                .to_string(),
                    }
                }
            }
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
        if *mode == ActionMode::PowerOnly {
            return ActionOutcome {
                performed: true,
                yielded_to_user: false,
                clicks_sent: 0,
                summary: "Power-only mode: OS keep-awake active (no mouse or keyboard input)."
                    .to_string(),
            };
        }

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
            ActionMode::PowerOnly => unreachable!(),

            ActionMode::MicroScroll => {
                let up_ok = Self::send_micro_scroll(20);
                thread::sleep(Duration::from_millis(rng.gen_range(90..=140)));
                let down_ok = Self::send_micro_scroll(-20);
                if !up_ok && !down_ok {
                    return ActionOutcome {
                        performed: false,
                        yielded_to_user: false,
                        clicks_sent: 0,
                        summary: "OS denied micro-scroll input (UIPI / elevated window).".to_string(),
                    };
                }
                ActionOutcome {
                    performed: true,
                    yielded_to_user: false,
                    clicks_sent: 0,
                    summary: "Safe micro-scroll pulse (+1 / -1) — position unchanged.".to_string(),
                }
            }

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
                    return self.perform_safe_action(
                        &ActionMode::MoveOnly,
                        None,
                        clicks,
                        return_cursor,
                        preferred_monitor,
                    );
                };

                let target = CursorPos {
                    x: sp.x + rng.gen_range(-2..=2),
                    y: sp.y + rng.gen_range(-2..=2),
                };

                // QA-03: Validate target before moving (fail-closed if covered by an interactive window!)
                let precheck = self.inspect_point_safety(target.x, target.y);
                if !precheck.is_safe {
                    return ActionOutcome {
                        performed: false,
                        yielded_to_user: false,
                        clicks_sent: 0,
                        summary: format!(
                            "Blocked unsafe pinned click at ({}, {}): {}",
                            target.x, target.y, precheck.reason
                        ),
                    };
                }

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
                    // QA-03 / QA-04: Revalidate at dispatch right before each click!
                    let live_check = self.inspect_point_safety(target.x, target.y);
                    if !live_check.is_safe {
                        if return_cursor {
                            let _ = self.move_cursor_smooth_with_yield(target, origin);
                        }
                        return ActionOutcome {
                            performed: sent > 0,
                            yielded_to_user: false,
                            clicks_sent: sent,
                            summary: format!(
                                "Aborted pinned click on dispatch recheck ({}, {}): {}",
                                target.x, target.y, live_check.reason
                            ),
                        };
                    }
                    if !Self::send_left_click() {
                        break;
                    }
                    sent += 1;
                    if i + 1 < clicks {
                        thread::sleep(Duration::from_millis(rng.gen_range(110..=190)));
                    }
                }

                thread::sleep(Duration::from_millis(rng.gen_range(60..=110)));

                if return_cursor && self.move_cursor_smooth_with_yield(target, origin).is_err() {
                    return ActionOutcome {
                        performed: sent > 0,
                        yielded_to_user: true,
                        clicks_sent: sent,
                        summary: format!(
                            "Clicked pinned safe spot ({}, {}) x{sent}; yielded on return.",
                            sp.x, sp.y
                        ),
                    };
                }

                ActionOutcome {
                    performed: sent > 0,
                    yielded_to_user: false,
                    clicks_sent: sent,
                    summary: if sent > 0 {
                        format!(
                            "Safe click x{sent} at verified pinned spot ({}, {}) — cursor restored.",
                            sp.x, sp.y
                        )
                    } else {
                        "OS denied click input (UIPI / elevated window).".to_string()
                    },
                }
            }

            ActionMode::AutoEmptySpace => {
                if let Some(spot) = self.find_auto_safe_point(preferred_monitor) {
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
                        // QA-04: Revalidate target immediately before each click to catch overlays/popups
                        let live_check = self.inspect_point_safety(target.x, target.y);
                        if !live_check.is_safe {
                            if return_cursor {
                                let _ = self.move_cursor_smooth_with_yield(target, origin);
                            }
                            return ActionOutcome {
                                performed: sent > 0,
                                yielded_to_user: false,
                                clicks_sent: sent,
                                summary: format!(
                                    "Aborted auto-safe click on dispatch recheck ({}, {}): {}",
                                    target.x, target.y, live_check.reason
                                ),
                            };
                        }
                        if !Self::send_left_click() {
                            break;
                        }
                        sent += 1;
                        if i + 1 < clicks {
                            thread::sleep(Duration::from_millis(rng.gen_range(110..=190)));
                        }
                    }

                    thread::sleep(Duration::from_millis(rng.gen_range(60..=110)));

                    if return_cursor && self.move_cursor_smooth_with_yield(target, origin).is_err() {
                        return ActionOutcome {
                            performed: sent > 0,
                            yielded_to_user: true,
                            clicks_sent: sent,
                            summary: format!(
                                "Auto-safe click x{sent} on {} ({}, {}); yielded on return.",
                                spot.control_type, spot.x, spot.y
                            ),
                        };
                    }

                    ActionOutcome {
                        performed: sent > 0,
                        yielded_to_user: false,
                        clicks_sent: sent,
                        summary: if sent > 0 {
                            format!(
                                "Auto-safe click x{sent} on verified {} at ({}, {}).",
                                spot.control_type, spot.x, spot.y
                            )
                        } else {
                            "OS denied click input (UIPI / elevated window).".to_string()
                        },
                    }
                } else {
                    let mut fallback = self.perform_safe_action(
                        &ActionMode::MoveOnly,
                        None,
                        clicks,
                        return_cursor,
                        preferred_monitor,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_real_process_list_extracts_icons_and_monitors() {
        let adapter = WindowsAdapter::new();
        let monitors = adapter.list_monitors();
        assert!(!monitors.is_empty(), "Expected at least 1 Windows display");

        let procs = adapter.list_running_processes(true);
        assert!(!procs.is_empty(), "Expected running Windows processes");
        let with_icons = procs.iter().filter(|p| p.icon_data_url.is_some()).count();
        assert!(
            with_icons > 0,
            "Expected at least one extracted native Windows app icon"
        );

        let dry = adapter.dry_run_action(&ActionMode::AutoEmptySpace, None, Some(0));
        assert!(!dry.summary.is_empty());
    }
}
