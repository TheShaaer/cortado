import type { ActionMode } from "./types";

export interface TrackerPreset {
  id: string;
  name: string;
  process_name: string;
  color: string;
  abbr: string;
  idle_threshold_secs: number;
  pre_trigger_buffer_secs: number;
  action_mode: ActionMode;
  desc_ar: string;
  desc_en: string;
}

export const TRACKER_PRESETS: TrackerPreset[] = [
  {
    id: "hubstaff",
    name: "Hubstaff",
    process_name: "HubstaffClient.exe",
    color: "#2563EB",
    abbr: "HS",
    idle_threshold_secs: 600,
    pre_trigger_buffer_secs: 45,
    action_mode: "auto_empty_space",
    desc_ar: "مهلة 10 دقائق • ضغط آمن في مكان فاضي",
    desc_en: "10m timeout • auto empty-space click",
  },
  {
    id: "timedoctor",
    name: "Time Doctor",
    process_name: "timedoctor2.exe",
    color: "#0EA5E9",
    abbr: "TD",
    idle_threshold_secs: 300,
    pre_trigger_buffer_secs: 35,
    action_mode: "auto_empty_space",
    desc_ar: "مهلة 5 دقائق • ضغط آمن في مكان فاضي",
    desc_en: "5m timeout • auto empty-space click",
  },
  {
    id: "upwork",
    name: "Upwork Tracker",
    process_name: "Upwork.exe",
    color: "#16A34A",
    abbr: "UP",
    idle_threshold_secs: 600,
    pre_trigger_buffer_secs: 45,
    action_mode: "auto_empty_space",
    desc_ar: "مهلة 10 دقائق • ضغط آمن في مكان فاضي",
    desc_en: "10m timeout • auto empty-space click",
  },
  {
    id: "teams",
    name: "Microsoft Teams",
    process_name: "ms-teams.exe",
    color: "#4F46E5",
    abbr: "MT",
    idle_threshold_secs: 300,
    pre_trigger_buffer_secs: 30,
    action_mode: "move_only",
    desc_ar: "مهلة 5 دقائق • حركة ناعمة فقط",
    desc_en: "5m timeout • smooth move only",
  },
  {
    id: "slack",
    name: "Slack",
    process_name: "slack.exe",
    color: "#9333EA",
    abbr: "SL",
    idle_threshold_secs: 600,
    pre_trigger_buffer_secs: 45,
    action_mode: "move_only",
    desc_ar: "مهلة 10 دقائق • حركة ناعمة فقط",
    desc_en: "10m timeout • smooth move only",
  },
  {
    id: "toggl",
    name: "Toggl Track",
    process_name: "TogglTrack.exe",
    color: "#DB2777",
    abbr: "TG",
    idle_threshold_secs: 600,
    pre_trigger_buffer_secs: 45,
    action_mode: "micro_scroll",
    desc_ar: "مهلة 10 دقائق • تمرير خفيف آمن",
    desc_en: "10m timeout • safe micro-scroll",
  },
  {
    id: "clockify",
    name: "Clockify",
    process_name: "ClockifyWindows.exe",
    color: "#0284C7",
    abbr: "CK",
    idle_threshold_secs: 600,
    pre_trigger_buffer_secs: 45,
    action_mode: "auto_empty_space",
    desc_ar: "مهلة 10 دقائق • ضغط آمن في مكان فاضي",
    desc_en: "10m timeout • auto empty-space click",
  },
  {
    id: "zoom",
    name: "Zoom Workplace",
    process_name: "Zoom.exe",
    color: "#2563EB",
    abbr: "ZM",
    idle_threshold_secs: 900,
    pre_trigger_buffer_secs: 60,
    action_mode: "move_only",
    desc_ar: "مهلة 15 دقيقة • حركة فقط",
    desc_en: "15m timeout • move only",
  },
];
