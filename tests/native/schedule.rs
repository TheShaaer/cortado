use crate::config::{AppConfig, BreakWindow, ScheduleStatus, WorkSchedule};
use chrono::Weekday::*;

fn window(start: (u8, u8), end: (u8, u8)) -> BreakWindow {
    BreakWindow {
        id: "test-break".into(),
        label: "Test break".into(),
        start_hour: start.0,
        start_minute: start.1,
        end_hour: end.0,
        end_minute: end.1,
    }
}

#[test]
fn overnight_shift_and_blackout_use_half_open_bounds() {
    let schedule = WorkSchedule {
        enabled: true,
        days: [false, false, false, false, false, false, true],
        start_hour: 22,
        end_hour: 6,
        breaks: vec![window((23, 45), (0, 15))],
        ..WorkSchedule::default()
    };
    use ScheduleStatus::*;
    let cases = [
        (Sun, 21, 59, OutsideWorkHours),
        (Sun, 22, 0, Active),
        (Sun, 23, 44, Active),
        (Sun, 23, 45, InBreak),
        (Mon, 0, 0, InBreak),
        (Mon, 0, 14, InBreak),
        (Mon, 0, 15, Active),
        (Mon, 5, 59, Active),
        (Mon, 6, 0, OutsideWorkHours),
        (Mon, 23, 45, OutsideWorkHours),
        (Tue, 0, 10, OutsideWorkHours),
    ];
    for (day, hour, minute, expected) in cases {
        assert_eq!(
            schedule.evaluate(day, hour, minute),
            expected,
            "{day} {hour:02}:{minute:02}"
        );
    }
}

fn count_week(schedule: &WorkSchedule) -> (usize, usize, usize) {
    let mut counts = (0, 0, 0);
    for day in [Mon, Tue, Wed, Thu, Fri, Sat, Sun] {
        for hour in 0..24 {
            for minute in 0..60 {
                match schedule.evaluate(day, hour, minute) {
                    ScheduleStatus::Active => counts.0 += 1,
                    ScheduleStatus::InBreak => counts.1 += 1,
                    ScheduleStatus::OutsideWorkHours => counts.2 += 1,
                }
            }
        }
    }
    counts
}

#[test]
fn overlapping_breaks_compose_once_and_empty_breaks_do_nothing() {
    let schedule = WorkSchedule {
        enabled: true,
        days: [true, true, true, true, true, false, false],
        breaks: vec![
            window((12, 0), (13, 0)),
            window((12, 30), (13, 30)),
            window((14, 0), (14, 0)),
        ],
        ..WorkSchedule::default()
    };
    assert_eq!(count_week(&schedule), (1950, 450, 7680));
}

#[test]
fn equal_shift_endpoints_are_all_day_only_on_enabled_days() {
    let schedule = WorkSchedule {
        enabled: true,
        start_hour: 8,
        end_hour: 8,
        days: [false, false, false, false, false, true, false],
        breaks: vec![window((0, 0), (0, 10))],
        ..WorkSchedule::default()
    };
    assert_eq!(count_week(&schedule), (1430, 10, 8640));
    assert_eq!(
        count_week(&WorkSchedule {
            enabled: false,
            ..schedule
        }),
        (10080, 0, 0)
    );
}

#[test]
fn invalid_schedule_fields_are_sanitized_on_import() {
    let mut raw = serde_json::to_value(AppConfig::default()).unwrap();
    raw["work_schedule"]["enabled"] = true.into();
    raw["work_schedule"]["start_hour"] = 48.into();
    raw["work_schedule"]["start_minute"] = 90.into();
    raw["work_schedule"]["breaks"] = serde_json::json!([{
        "id": "late", "label": "  ", "start_hour": 42, "start_minute": 61,
        "end_hour": 24, "end_minute": 80
    }]);
    let config = AppConfig::import_json(&raw.to_string()).unwrap();
    let schedule = config.work_schedule;
    assert_eq!((schedule.start_hour, schedule.start_minute), (23, 59));
    let brk = &schedule.breaks[0];
    assert_eq!(
        (
            brk.start_hour,
            brk.start_minute,
            brk.end_hour,
            brk.end_minute
        ),
        (23, 59, 23, 59)
    );
    assert_eq!(brk.label, "Break");
    assert!(!brk.contains(23, 59));
}

#[test]
fn old_config_without_breaks_restores_empty_list() {
    let mut raw = serde_json::to_value(AppConfig::default()).unwrap();
    raw["work_schedule"]
        .as_object_mut()
        .unwrap()
        .remove("breaks");
    let config = AppConfig::import_json(&raw.to_string()).unwrap();
    assert!(config.work_schedule.breaks.is_empty());
}

#[test]
fn sanitized_idle_targets_remain_before_threshold_and_monotonic_with_jitter() {
    for threshold in [0, 30, 31, 600, 7200, u64::MAX] {
        for buffer in [0, 5, 30, 599, u64::MAX] {
            let config = AppConfig {
                idle_threshold_secs: threshold,
                pre_trigger_buffer_secs: buffer,
                random_jitter_secs: u64::MAX,
                ..AppConfig::default()
            }
            .sanitized();
            let mut previous = config.idle_threshold_secs;
            for sample in (0..=config.random_jitter_secs).chain([u64::MAX]) {
                let target = config.compute_next_trigger_secs(sample);
                assert!((15..config.idle_threshold_secs).contains(&target));
                assert!(target <= previous);
                previous = target;
            }
        }
    }
}
