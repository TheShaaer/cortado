export type ActionMode = "auto_empty_space" | "pinned_safe_spot" | "move_only";

export type EnginePhase =
  | "dormant"
  | "armed"
  | "acting"
  | "paused"
  | "outside_work_hours"
  | "locked"
  | "session_limit_reached";

export type Language = "ar" | "en";
export type ThemeMode = "dark" | "light";

export interface AppProfile {
  use_custom: boolean;
  idle_threshold_secs: number;
  pre_trigger_buffer_secs: number;
  action_mode: ActionMode;
  click_count: number;
  return_cursor: boolean;
}

export interface TriggerApp {
  id: string;
  name: string;
  process_name: string;
  enabled: boolean;
  profile?: AppProfile | null;
}

export interface SafePoint {
  x: number;
  y: number;
  label: string;
}

export interface WorkSchedule {
  enabled: boolean;
  /** Monday = 0 .. Sunday = 6 */
  days: boolean[];
  start_hour: number;
  start_minute: number;
  end_hour: number;
  end_minute: number;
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
  work_schedule: WorkSchedule;
  language: Language;
  theme: ThemeMode;
}

export interface ActivityEntry {
  timestamp: string;
  level: string;
  message: string;
}

export interface EngineSnapshot {
  phase: EnginePhase;
  active_triggers: string[];
  active_profile_label: string;
  active_threshold_secs: number;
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
