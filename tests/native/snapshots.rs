use crate::config::AppConfig;
use crate::state::{AppState, EnginePhase, InnerState};
use std::time::{Duration, Instant};

#[test]
fn countdown_saturates_at_the_idle_target_and_recovers_after_input() {
    let mut state = InnerState::new(AppConfig::default());
    state.phase = EnginePhase::Armed;
    state.next_action_at_secs = 30;
    for (idle, remaining) in [(29, 1), (30, 0), (31, 0), (0, 30)] {
        state.idle_secs = idle;
        assert_eq!(state.snapshot().remaining_secs, remaining);
    }
}

#[test]
fn terminal_presentation_period_is_reported_as_expired() {
    let mut state = InnerState::new(AppConfig::default());
    assert_eq!(state.snapshot().presentation_remaining_secs, 0);
    state.presentation_until = Some(Instant::now() + Duration::from_secs(90));
    assert!((1..=90).contains(&state.snapshot().presentation_remaining_secs));
    state.presentation_until = Some(Instant::now() - Duration::from_secs(1));
    assert_eq!(state.snapshot().presentation_remaining_secs, 0);
}

#[test]
fn queued_manual_action_is_one_shot_and_shutdown_is_shared() {
    let ui = AppState::new(AppConfig::default());
    let engine = ui.clone();
    assert!(!engine.take_manual_nudge());
    ui.request_manual_nudge();
    assert!(engine.take_manual_nudge());
    assert!(!engine.take_manual_nudge());
    ui.request_shutdown();
    assert!(engine.is_shutting_down());
}
