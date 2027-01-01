export type ActionMode =
  | "auto_empty_space"
  | "pinned_safe_spot"
  | "micro_scroll"
  | "move_only"
  | "power_only";

export type EnginePhase =
  | "dormant"
  | "armed"
  | "acting"
  | "paused"
  | "outside_work_hours"
  | "in_break"
  | "low_battery"
  | "locked"
  | "session_limit_reached"
  | "presentation_override";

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
  only_when_frontmost?: boolean;
  icon_data_url?: string | null;
  profile?: AppProfile | null;
}

export interface SafePoint {
  x: number;
  y: number;
  label: string;
  monitor_index?: number | null;
}

export interface BreakWindow {
  id: string;
  label: string;
  start_hour: number;
  start_minute: number;
  end_hour: number;
  end_minute: number;
}

export interface WorkSchedule {
  enabled: boolean;
  /** Monday = 0 .. Sunday = 6 */
  days: boolean[];
  start_hour: number;
  start_minute: number;
  end_hour: number;
  end_minute: number;
  breaks: BreakWindow[];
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
  pause_on_low_battery: boolean;
  low_battery_threshold_pct: number;
  meeting_mode_guard: boolean;
  preferred_monitor_index: number | null;
  preferred_monitor_id?: string | null;
  monochrome_tray_icon: boolean;
}

export interface ActivityEntry {
  timestamp: string;
  level: string;
  message: string;
}

export interface ActiveTriggerInfo {
  name: string;
  process_name: string;
  icon_data_url?: string | null;
}

export interface DailyStat {
  date: string;
  nudges: number;
  armed_mins: number;
  clicks_sent?: number;
  yields?: number;
  per_app_mins?: Record<string, number>;
  per_mode_counts?: Record<string, number>;
  hourly_nudges?: number[];
}

export interface AppBreakdownItem {
  name: string;
  armed_mins: number;
  share_pct: number;
}

export interface ModeBreakdownItem {
  mode: string;
  count: number;
  share_pct: number;
}

export interface AnalyticsReport {
  range_days: number;
  total_armed_mins: number;
  total_nudges: number;
  total_clicks: number;
  total_yields: number;
  active_days: number;
  current_streak_days: number;
  avg_daily_armed_mins: number;
  peak_hour: number | null;
  top_app: string | null;
  daily: DailyStat[];
  app_breakdown: AppBreakdownItem[];
  mode_breakdown: ModeBreakdownItem[];
  hourly_totals: number[];
}

export interface EngineSnapshot {
  phase: EnginePhase;
  active_triggers: string[];
  active_trigger_items: ActiveTriggerInfo[];
  active_profile_label: string;
  active_threshold_secs: number;
  idle_secs: number;
  next_action_at_secs: number;
  remaining_secs: number;
  manual_paused: boolean;
  os_keep_awake_active: boolean;
  os_eco_qos_disabled: boolean;
  auto_session_elapsed_mins: number;
  pre_cap_warning_mins: number | null;
  presentation_remaining_secs: number;
  meeting_detected: boolean;
  meeting_suppression_active?: boolean;
  battery_percent: number | null;
  on_battery: boolean;
  nudges_today: number;
  weekly_stats: DailyStat[];
  last_action_summary: string | null;
  activity_log: ActivityEntry[];
}

export interface RunningProcess {
  process_name: string;
  display_name: string;
  exe_path?: string | null;
  icon_data_url?: string | null;
  has_window: boolean;
  pid: number;
}

export interface MonitorInfo {
  index: number;
  device_id?: string;
  label: string;
  is_primary: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface SafeSpotInspection {
  x: number;
  y: number;
  is_safe: boolean;
  control_type: string;
  window_class: string;
  reason: string;
}

export interface DryRunResult {
  mode: ActionMode;
  would_click: boolean;
  target_x: number | null;
  target_y: number | null;
  control_type: string;
  window_class: string;
  summary: string;
}
