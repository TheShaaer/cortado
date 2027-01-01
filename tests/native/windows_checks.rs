use crate::config::{ActionMode, SafePoint};
use crate::platform::create_platform_adapter;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::env;
use std::thread;
use std::time::Duration;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessInformation, ProcessPowerThrottling,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_STATE,
};

#[test]
fn efficiency_mode_opt_out_is_reported_by_windows() {
    let adapter = create_platform_adapter();
    assert!(adapter.apply_process_anti_throttle());
    let mut state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ..Default::default()
    };
    unsafe {
        GetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&mut state as *mut PROCESS_POWER_THROTTLING_STATE).cast(),
            std::mem::size_of_val(&state) as u32,
        )
        .expect("read Cortado test process power policy");
    }
    assert_ne!(
        state.ControlMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        0
    );
    assert_eq!(
        state.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        0
    );
}

#[test]
#[ignore = "needs an unlocked, unattended Windows desktop"]
fn desktop_idle_ticks_without_user_input() {
    let adapter = create_platform_adapter();
    assert!(!adapter.is_session_locked());
    let first = adapter.get_idle_duration_ms();
    thread::sleep(Duration::from_secs(2));
    let second = adapter.get_idle_duration_ms();
    assert!(
        second >= first + 1_700,
        "idle timer did not advance while hands-off: {first} ms -> {second} ms"
    );
}

#[test]
#[ignore = "needs an interactive Windows desktop with Explorer"]
fn explorer_icon_decodes_and_monitor_geometry_is_consistent() {
    let adapter = create_platform_adapter();
    let processes = adapter.list_running_processes(true);
    let explorer = processes
        .iter()
        .find(|process| process.process_name.eq_ignore_ascii_case("explorer.exe"))
        .expect("Explorer is running in the test session");
    let encoded = explorer
        .icon_data_url
        .as_deref()
        .and_then(|data| data.strip_prefix("data:image/png;base64,"))
        .expect("Explorer PNG data URL");
    let png = STANDARD.decode(encoded).expect("base64 icon");
    let icon = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
        .expect("decode Explorer PNG")
        .into_rgba8();
    assert_eq!(icon.dimensions(), (32, 32));
    assert!(icon.pixels().any(|pixel| pixel.0[3] != 0));

    let monitors = adapter.list_monitors();
    assert_eq!(
        monitors.iter().filter(|monitor| monitor.is_primary).count(),
        1
    );
    for (index, monitor) in monitors.iter().enumerate() {
        assert_eq!(monitor.index, index);
        assert!(monitor.width > 0 && monitor.height > 0);
    }
    if let Ok(expected) = env::var("CORTADO_QA_MONITORS") {
        assert_eq!(
            monitors.len(),
            expected.parse::<usize>().expect("monitor count")
        );
    }
}

#[test]
#[ignore = "needs CORTADO_QA_BUTTON_X/Y on a visible Windows fixture button"]
fn pinned_dry_run_rejects_interactive_button() {
    let coordinate = |name| env::var(name).expect(name).parse::<i32>().expect(name);
    let (x, y) = (
        coordinate("CORTADO_QA_BUTTON_X"),
        coordinate("CORTADO_QA_BUTTON_Y"),
    );
    let adapter = create_platform_adapter();
    let point = SafePoint {
        x,
        y,
        label: "QA fixture button".into(),
        monitor_index: None,
    };
    let inspection = adapter.inspect_point_safety(x, y);
    assert_eq!(
        inspection.control_type, "Button",
        "fixture must be visible to UIA"
    );
    assert!(!inspection.is_safe);

    let before = adapter.get_cursor_pos().expect("cursor before preview");
    let result = adapter.dry_run_action(&ActionMode::PinnedSafeSpot, Some(&point), None);
    let after = adapter.get_cursor_pos().expect("cursor after preview");
    assert_eq!((before.x, before.y), (after.x, after.y));
    assert!(
        !result.would_click,
        "unsafe point was reported as clickable: {}",
        result.summary
    );
}

#[test]
#[ignore = "needs an unlocked Windows desktop"]
fn nonclick_modes_and_missing_pin_preview_without_input() {
    let adapter = create_platform_adapter();
    let before = adapter.get_cursor_pos().expect("cursor before preview");
    for (mode, control_type) in [
        (ActionMode::MoveOnly, "CursorArc"),
        (ActionMode::MicroScroll, "Wheel"),
        (ActionMode::PinnedSafeSpot, "Unset"),
    ] {
        let result = adapter.dry_run_action(&mode, None, None);
        assert_eq!(result.mode, mode);
        assert_eq!(result.control_type, control_type);
        assert!(!result.would_click);
    }
    let after = adapter.get_cursor_pos().expect("cursor after preview");
    assert_eq!((before.x, before.y), (after.x, after.y));
}
