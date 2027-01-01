export type ActionMode = "auto_empty_space" | "pinned_safe_spot" | "move_only";

export type EnginePhase =
  | "dormant"
  | "armed"
  | "acting"
  | "paused"
  | "locked"
  | "session_limit_reached";

export interface TriggerApp {
  id: string;
  name: string;
  process_name: string;
  enabled: boolean;
}

export interface SafePoint {
  x: number;
  y: number;
  label: string;
}

export interface AppConfig {
  trigger_apps: TriggerApp[];
  idle_threshold_secs: number;
  pre_trigger_buffer_secs: number;
  random_jitter_secs: number;
  action_mode: ActionMode;
  safe_point: SafePoint | null;
  click_count: number;
  return_cursor: boolean;
  keep_system_awake_when_armed: boolean;
  keep_display_awake_when_armed: boolean;
  pause_on_lock_screen: boolean;
  max_auto_session_mins: number;
  start_with_windows: boolean;
  start_minimized_to_tray: boolean;
}

export interface ActivityEntry {
  timestamp: string;
  level: string;
  message: string;
}

export interface EngineSnapshot {
  phase: EnginePhase;
  active_triggers: string[];
  idle_secs: number;
  next_action_at_secs: number;
  remaining_secs: number;
  manual_paused: boolean;
  os_keep_awake_active: boolean;
  os_eco_qos_disabled: boolean;
  auto_session_elapsed_mins: number;
  nudges_today: number;
  last_action_summary: string | null;
  activity_log: ActivityEntry[];
}

export interface RunningProcess {
  process_name: string;
  display_name: string;
  has_window: boolean;
  pid: number;
}

export interface SafeSpotInspection {
  x: number;
  y: number;
  is_safe: boolean;
  control_type: string;
  window_class: string;
  reason: string;
}
