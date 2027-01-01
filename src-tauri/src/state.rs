use crate::config::AppConfig;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

const MAX_ACTIVITY_ENTRIES: usize = 100;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EnginePhase {
    /// No configured trigger apps are currently running. Engine sleeps quietly.
    Dormant,
    /// One or more trigger apps are running; monitoring real system idle time.
    Armed,
    /// Currently performing a smooth safe movement / click.
    Acting,
    /// Manually paused by the user (or global shortcut).
    Paused,
    /// Outside configured weekly work hours.
    OutsideWorkHours,
    /// Desktop is locked or on a secure UAC screen.
    Locked,
    /// Safety cap reached (no real human input for `max_auto_session_mins`).
    SessionLimitReached,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityEntry {
    pub timestamp: String,
    pub level: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineSnapshot {
    pub phase: EnginePhase,
    pub active_triggers: Vec<String>,
    pub active_profile_label: String,
    pub active_threshold_secs: u64,
    pub idle_secs: u64,
    pub next_action_at_secs: u64,
    pub remaining_secs: u64,
    pub manual_paused: bool,
    pub os_keep_awake_active: bool,
    pub os_eco_qos_disabled: bool,
    pub auto_session_elapsed_mins: u64,
    pub nudges_today: u32,
    pub last_action_summary: Option<String>,
    pub activity_log: Vec<ActivityEntry>,
}

pub struct InnerState {
    pub config: AppConfig,
    pub phase: EnginePhase,
    pub active_triggers: Vec<String>,
    pub active_profile_label: String,
    pub active_threshold_secs: u64,
    pub idle_secs: u64,
    pub next_action_at_secs: u64,
    pub manual_paused: bool,
    pub os_keep_awake_active: bool,
    pub os_eco_qos_disabled: bool,
    pub auto_session_elapsed_mins: u64,
    pub nudges_today: u32,
    pub last_action_summary: Option<String>,
    pub activity_log: VecDeque<ActivityEntry>,
}

impl InnerState {
    pub fn new(config: AppConfig) -> Self {
        let next_action = config.compute_next_trigger_secs(0);
        let threshold = config.idle_threshold_secs;
        let mut log = VecDeque::with_capacity(MAX_ACTIVITY_ENTRIES);
        log.push_front(ActivityEntry {
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            level: "info".to_string(),
            message: "Cortado initialized in dormant background mode.".to_string(),
        });

        Self {
            config,
            phase: EnginePhase::Dormant,
            active_triggers: Vec::new(),
            active_profile_label: "Global".to_string(),
            active_threshold_secs: threshold,
            idle_secs: 0,
            next_action_at_secs: next_action,
            manual_paused: false,
            os_keep_awake_active: false,
            os_eco_qos_disabled: false,
            auto_session_elapsed_mins: 0,
            nudges_today: 0,
            last_action_summary: None,
            activity_log: log,
        }
    }

    pub fn push_log(&mut self, level: &str, message: impl Into<String>) {
        if self.activity_log.len() >= MAX_ACTIVITY_ENTRIES {
            self.activity_log.pop_back();
        }
        self.activity_log.push_front(ActivityEntry {
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            level: level.to_string(),
            message: message.into(),
        });
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        let remaining_secs = self.next_action_at_secs.saturating_sub(self.idle_secs);
        EngineSnapshot {
            phase: self.phase,
            active_triggers: self.active_triggers.clone(),
            active_profile_label: self.active_profile_label.clone(),
            active_threshold_secs: self.active_threshold_secs,
            idle_secs: self.idle_secs,
            next_action_at_secs: self.next_action_at_secs,
            remaining_secs,
            manual_paused: self.manual_paused,
            os_keep_awake_active: self.os_keep_awake_active,
            os_eco_qos_disabled: self.os_eco_qos_disabled,
            auto_session_elapsed_mins: self.auto_session_elapsed_mins,
            nudges_today: self.nudges_today,
            last_action_summary: self.last_action_summary.clone(),
            activity_log: self.activity_log.iter().cloned().collect(),
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub inner: Arc<Mutex<InnerState>>,
    pub shutdown: Arc<AtomicBool>,
    pub force_nudge: Arc<AtomicBool>,
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        Self {
            inner: Arc::new(Mutex::new(InnerState::new(config))),
            shutdown: Arc::new(AtomicBool::new(false)),
            force_nudge: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn request_shutdown(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
    }

    pub fn is_shutting_down(&self) -> bool {
        self.shutdown.load(Ordering::SeqCst)
    }

    pub fn request_manual_nudge(&self) {
        self.force_nudge.store(true, Ordering::SeqCst);
    }

    pub fn take_manual_nudge(&self) -> bool {
        self.force_nudge.swap(false, Ordering::SeqCst)
    }
}
