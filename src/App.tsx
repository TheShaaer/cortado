import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  AppWindow,
  BarChart3,
  CalendarClock,
  Globe,
  Moon,
  ScrollText,
  Sliders,
  Sun,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { ActivityLogCard } from "./components/ActivityLogCard";
import { CortadoLogo } from "./components/CortadoLogo";
import { InsightsView } from "./components/InsightsView";
import { SafeActionCard } from "./components/SafeActionCard";
import { StatusHero } from "./components/StatusHero";
import { TriggerAppsCard } from "./components/TriggerAppsCard";
import { WorkScheduleView } from "./components/WorkScheduleView";
import { getCopy } from "./i18n";
import type {
  AnalyticsReport,
  AppConfig,
  AppProfile,
  DryRunResult,
  EngineSnapshot,
  MonitorInfo,
  RunningProcess,
  SafeSpotInspection,
  WorkSchedule,
} from "./types";

type NavTab = "overview" | "triggers" | "schedule" | "insights" | "safety" | "logs";

const EMPTY_REPORT: AnalyticsReport = {
  range_days: 7,
  total_armed_mins: 0,
  total_nudges: 0,
  total_clicks: 0,
  total_yields: 0,
  active_days: 0,
  current_streak_days: 0,
  avg_daily_armed_mins: 0,
  peak_hour: null,
  top_app: null,
  daily: [],
  app_breakdown: [],
  mode_breakdown: [],
  hourly_totals: Array(24).fill(0),
};

const DEFAULT_CONFIG: AppConfig = {
  trigger_apps: [],
  idle_threshold_secs: 600,
  pre_trigger_buffer_secs: 45,
  random_jitter_secs: 15,
  action_mode: "auto_empty_space",
  safe_point: null,
  click_count: 2,
  return_cursor: true,
  keep_system_awake_when_armed: true,
  keep_display_awake_when_armed: false,
  pause_on_lock_screen: true,
  max_auto_session_mins: 120,
  start_with_windows: false,
  start_minimized_to_tray: false,
  work_schedule: {
    enabled: false,
    days: [true, true, true, true, false, false, true],
    start_hour: 9,
    start_minute: 0,
    end_hour: 17,
    end_minute: 0,
    breaks: [],
  },
  language: "ar",
  theme: "dark",
  pause_on_low_battery: true,
  low_battery_threshold_pct: 20,
  meeting_mode_guard: true,
  preferred_monitor_index: null,
  preferred_monitor_id: null,
  monochrome_tray_icon: false,
};

const DEFAULT_SNAPSHOT: EngineSnapshot = {
  phase: "dormant",
  active_triggers: [],
  active_trigger_items: [],
  active_profile_label: "Global",
  active_threshold_secs: 600,
  idle_secs: 0,
  next_action_at_secs: 555,
  remaining_secs: 555,
  manual_paused: false,
  os_keep_awake_active: false,
  os_eco_qos_disabled: false,
  auto_session_elapsed_mins: 0,
  pre_cap_warning_mins: null,
  presentation_remaining_secs: 0,
  meeting_detected: false,
  meeting_suppression_active: false,
  battery_percent: null,
  on_battery: false,
  nudges_today: 0,
  weekly_stats: [],
  last_action_summary: null,
  activity_log: [],
};

function isTauriEnv(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export default function App() {
  const [tab, setTab] = useState<NavTab>("overview");
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [snapshot, setSnapshot] = useState<EngineSnapshot>(DEFAULT_SNAPSHOT);
  const [runningProcesses, setRunningProcesses] = useState<RunningProcess[]>([]);
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [reportDays, setReportDays] = useState<number>(7);
  const [analyticsReport, setAnalyticsReport] = useState<AnalyticsReport>(EMPTY_REPORT);
  const [dryRun, setDryRun] = useState<DryRunResult | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  const lang = config.language ?? "ar";
  const t = getCopy(lang);

  useEffect(() => {
    document.documentElement.lang = lang;
    document.documentElement.dir = lang === "ar" ? "rtl" : "ltr";
    document.documentElement.setAttribute("data-theme", config.theme || "dark");
  }, [lang, config.theme]);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast(null), 2200);
  }, []);

  useEffect(() => {
    if (!isTauriEnv()) return;
    let unlisten: (() => void) | undefined;

    (async () => {
      try {
        const [loadedCfg, loadedSnap, loadedMonitors] = await Promise.all([
          invoke<AppConfig>("get_config"),
          invoke<EngineSnapshot>("get_engine_snapshot"),
          invoke<MonitorInfo[]>("list_monitors"),
        ]);
        setConfig(loadedCfg);
        setSnapshot(loadedSnap);
        setMonitors(loadedMonitors);

        unlisten = await listen<EngineSnapshot>("engine-state", (event) => {
          setSnapshot(event.payload);
        });
      } catch (err) {
        console.error("Tauri backend init error:", err);
      }
    })();

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const loadAnalytics = useCallback(
    async (days: number) => {
      if (!isTauriEnv()) return;
      try {
        const rep = await invoke<AnalyticsReport>("get_analytics_report", { days });
        setAnalyticsReport(rep);
      } catch (err) {
        console.error("Failed to load analytics report:", err);
      }
    },
    [],
  );

  // QA-08: Refresh monitor list whenever user opens Preferences so hot-plugged displays stay accurate
  useEffect(() => {
    if (tab === "safety" && isTauriEnv()) {
      void invoke<MonitorInfo[]>("list_monitors")
        .then(setMonitors)
        .catch(() => {});
    }
    if (tab === "insights") {
      void loadAnalytics(reportDays);
    }
  }, [tab, reportDays, loadAnalytics]);

  const persistConfig = useCallback(
    async (next: AppConfig, toastMsg?: string) => {
      setConfig(next);
      if (!isTauriEnv()) {
        if (toastMsg) showToast(toastMsg);
        return;
      }
      try {
        const saved = await invoke<AppConfig>("save_config", { config: next });
        setConfig(saved);
        if (toastMsg) showToast(toastMsg);
      } catch (err) {
        console.error("Failed to save config:", err);
      }
    },
    [showToast],
  );

  const handlePatchConfig = (patch: Partial<AppConfig>) => {
    void persistConfig({ ...config, ...patch });
  };

  const handleRefreshProcesses = useCallback(async () => {
    if (!isTauriEnv()) return;
    try {
      const procs = await invoke<RunningProcess[]>("list_running_processes");
      setRunningProcesses(procs);
    } catch (err) {
      console.error("Failed to list processes:", err);
    }
  }, []);

  const handleAddTrigger = (
    name: string,
    processName: string,
    iconDataUrl?: string | null,
    presetProfile?: AppProfile | null,
  ) => {
    const norm = processName.toLowerCase().replace(/\.exe$/, "");
    const duplicate = config.trigger_apps.some(
      (item) => item.process_name.toLowerCase().replace(/\.exe$/, "") === norm,
    );
    if (duplicate) return;

    const next: AppConfig = {
      ...config,
      trigger_apps: [
        ...config.trigger_apps,
        {
          id: `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
          name,
          process_name: processName,
          enabled: true,
          only_when_frontmost: false,
          icon_data_url: iconDataUrl ?? null,
          profile: presetProfile ?? null,
        },
      ],
    };
    void persistConfig(next, `${t.toasts.added}: ${name}`);
  };

  const handleToggleTrigger = (id: string) => {
    void persistConfig({
      ...config,
      trigger_apps: config.trigger_apps.map((item) =>
        item.id === id ? { ...item, enabled: !item.enabled } : item,
      ),
    });
  };

  const handleToggleFrontmost = (id: string) => {
    void persistConfig({
      ...config,
      trigger_apps: config.trigger_apps.map((item) =>
        item.id === id
          ? { ...item, only_when_frontmost: !item.only_when_frontmost }
          : item,
      ),
    });
  };

  const handleRemoveTrigger = (id: string) => {
    void persistConfig(
      {
        ...config,
        trigger_apps: config.trigger_apps.filter((item) => item.id !== id),
      },
      t.toasts.removed,
    );
  };

  const handleUpdateProfile = (id: string, profile: AppProfile) => {
    void persistConfig({
      ...config,
      trigger_apps: config.trigger_apps.map((item) =>
        item.id === id ? { ...item, profile } : item,
      ),
    });
  };

  const handleUpdateSchedule = (work_schedule: WorkSchedule) => {
    void persistConfig({ ...config, work_schedule });
  };

  const handleTogglePause = async () => {
    if (!isTauriEnv()) {
      setSnapshot((s) => ({
        ...s,
        manual_paused: !s.manual_paused,
        phase: !s.manual_paused ? "paused" : "dormant",
      }));
      return;
    }
    const nextSnap = await invoke<EngineSnapshot>("toggle_pause");
    setSnapshot(nextSnap);
  };

  const handleTestNudge = async () => {
    if (isTauriEnv()) {
      await invoke("trigger_test_nudge");
    }
    showToast(t.toasts.testing);
  };

  const handleDryRun = async () => {
    if (!isTauriEnv()) {
      setDryRun({
        mode: config.action_mode,
        would_click: config.action_mode !== "move_only",
        target_x: 1320,
        target_y: 1060,
        control_type: "Pane",
        window_class: "Shell_TrayWnd",
        summary: "Dry-run verified: (1320, 1060) on Pane (Shell_TrayWnd) — safe to click.",
      });
      return;
    }
    const result = await invoke<DryRunResult>("dry_run_safe_action", {
      mode: config.action_mode,
    });
    setDryRun(result);
  };

  const handleSetPresentation = async (minutes: number) => {
    if (!isTauriEnv()) {
      setSnapshot((s) => ({
        ...s,
        presentation_remaining_secs: minutes * 60,
        phase: minutes > 0 ? "presentation_override" : "dormant",
      }));
      return;
    }
    const nextSnap = await invoke<EngineSnapshot>("set_presentation_timer", { minutes });
    setSnapshot(nextSnap);
  };

  const handleClearLog = async () => {
    if (!isTauriEnv()) {
      setSnapshot((s) => ({ ...s, activity_log: [] }));
      return;
    }
    const nextSnap = await invoke<EngineSnapshot>("clear_activity_log");
    setSnapshot(nextSnap);
  };

  const handleCaptureSafeSpot = async (): Promise<SafeSpotInspection | null> => {
    if (!isTauriEnv()) return null;
    try {
      const inspected = await invoke<SafeSpotInspection>("capture_safe_spot_delayed", {
        delaySecs: 3,
      });
      // QA-03: Reject saving unsafe interactive controls on both frontend & backend
      if (!inspected.is_safe) {
        showToast(`${t.toasts.spotRejected} (${inspected.control_type})`);
        return inspected;
      }
      const updated = await invoke<AppConfig>("save_safe_spot", {
        spot: {
          x: inspected.x,
          y: inspected.y,
          label: inspected.control_type || inspected.window_class || "Custom",
          monitor_index: config.preferred_monitor_index,
        },
      });
      setConfig(updated);
      showToast(`${t.toasts.spotSaved} (${inspected.x}, ${inspected.y})`);
      return inspected;
    } catch (err) {
      console.error("Failed to capture safe spot:", err);
      showToast(t.toasts.spotRejected);
      return null;
    }
  };

  const handleExportJson = async () => {
    try {
      const json = isTauriEnv()
        ? await invoke<string>("export_config_json")
        : JSON.stringify(config, null, 2);
      await navigator.clipboard.writeText(json);
      showToast(t.toasts.exported);
    } catch {
      showToast(t.toasts.exported);
    }
  };

  const handleExportReportCsv = async () => {
    try {
      const csv = isTauriEnv()
        ? await invoke<string>("export_report_csv", { days: reportDays })
        : "date,armed_mins,pulses,safe_clicks,instant_yields\n";
      await navigator.clipboard.writeText(csv);
      showToast(t.insights.csvCopied);
    } catch {
      showToast(t.insights.csvCopied);
    }
  };

  const handleExportReportMarkdown = async () => {
    try {
      const md = isTauriEnv()
        ? await invoke<string>("export_report_markdown", { days: reportDays })
        : "# Cortado Report\n";
      await navigator.clipboard.writeText(md);
      showToast(t.insights.mdCopied);
    } catch {
      showToast(t.insights.mdCopied);
    }
  };

  const handleResetAnalytics = async () => {
    if (isTauriEnv()) {
      const nextSnap = await invoke<EngineSnapshot>("reset_analytics");
      setSnapshot(nextSnap);
      await loadAnalytics(reportDays);
    } else {
      setAnalyticsReport(EMPTY_REPORT);
    }
    showToast(t.insights.resetDone);
  };

  const handleImportJson = async (raw: string): Promise<boolean> => {
    try {
      if (isTauriEnv()) {
        const imported = await invoke<AppConfig>("import_config_json", { raw });
        setConfig(imported);
      } else {
        const parsed = JSON.parse(raw) as AppConfig;
        setConfig({ ...DEFAULT_CONFIG, ...parsed });
      }
      showToast(t.toasts.imported);
      return true;
    } catch {
      showToast(t.toasts.importErr);
      return false;
    }
  };

  const statusColor =
    snapshot.phase === "armed" || snapshot.phase === "presentation_override"
      ? "var(--green)"
      : snapshot.phase === "acting"
        ? "var(--blue)"
        : snapshot.phase === "dormant"
          ? "var(--text-muted)"
          : "var(--amber)";

  return (
    <div className="shell">
      <aside className="sidebar">
        <div>
          <div className="brand-row">
            <div className="brand-left">
              <CortadoLogo
                size={26}
                active={
                  snapshot.phase === "armed" ||
                  snapshot.phase === "acting" ||
                  snapshot.phase === "presentation_override"
                }
              />
              <span className="brand-title">Cortado</span>
            </div>
            <span style={{ fontSize: 11, color: "var(--text-muted)" }}>v0.2.1</span>
          </div>

          <nav className="nav-stack">
            <button
              className={`nav-item ${tab === "overview" ? "active" : ""}`}
              onClick={() => setTab("overview")}
            >
              <span className="nav-item-left">
                <Activity size={14} />
                {t.nav.overview}
              </span>
            </button>

            <button
              className={`nav-item ${tab === "triggers" ? "active" : ""}`}
              onClick={() => setTab("triggers")}
            >
              <span className="nav-item-left">
                <AppWindow size={14} />
                {t.nav.triggers}
              </span>
              <span className="nav-count tabular">{config.trigger_apps.length}</span>
            </button>

            <button
              className={`nav-item ${tab === "schedule" ? "active" : ""}`}
              onClick={() => setTab("schedule")}
            >
              <span className="nav-item-left">
                <CalendarClock size={14} />
                {t.nav.schedule}
              </span>
              {config.work_schedule.enabled && <span className="nav-count">ON</span>}
            </button>

            <button
              className={`nav-item ${tab === "insights" ? "active" : ""}`}
              onClick={() => setTab("insights")}
            >
              <span className="nav-item-left">
                <BarChart3 size={14} />
                {t.nav.insights}
              </span>
            </button>

            <button
              className={`nav-item ${tab === "safety" ? "active" : ""}`}
              onClick={() => setTab("safety")}
            >
              <span className="nav-item-left">
                <Sliders size={14} />
                {t.nav.safety}
              </span>
            </button>

            <button
              className={`nav-item ${tab === "logs" ? "active" : ""}`}
              onClick={() => setTab("logs")}
            >
              <span className="nav-item-left">
                <ScrollText size={14} />
                {t.nav.logs}
              </span>
              <span className="nav-count tabular">{snapshot.activity_log.length}</span>
            </button>
          </nav>
        </div>

        <div className="sidebar-bottom">
          <div className="mini-status">
            <span className="dot" style={{ color: statusColor }} />
            <span>{t.phases[snapshot.phase].label}</span>
          </div>

          <div className="footer-tools">
            <button
              className="tool-btn"
              onClick={() => handlePatchConfig({ language: lang === "ar" ? "en" : "ar" })}
            >
              <Globe size={12} />
              {lang === "ar" ? "EN" : "عربي"}
            </button>
            <button
              className="tool-btn"
              onClick={() =>
                handlePatchConfig({ theme: config.theme === "dark" ? "light" : "dark" })
              }
            >
              {config.theme === "dark" ? <Sun size={12} /> : <Moon size={12} />}
              {config.theme === "dark" ? "Light" : "Dark"}
            </button>
          </div>
        </div>
      </aside>

      <main className="content">
        {tab === "overview" && (
          <StatusHero
            snapshot={snapshot}
            meetingGuardEnabled={config.meeting_mode_guard}
            language={lang}
            dryRun={dryRun}
            onTogglePause={handleTogglePause}
            onTestNudge={handleTestNudge}
            onDryRun={handleDryRun}
            onSetPresentation={handleSetPresentation}
          />
        )}

        {tab === "triggers" && (
          <TriggerAppsCard
            config={config}
            language={lang}
            activeTriggers={snapshot.active_triggers}
            runningProcesses={runningProcesses}
            onRefreshProcesses={handleRefreshProcesses}
            onAddTrigger={handleAddTrigger}
            onToggleTrigger={handleToggleTrigger}
            onToggleFrontmost={handleToggleFrontmost}
            onRemoveTrigger={handleRemoveTrigger}
            onUpdateProfile={handleUpdateProfile}
          />
        )}

        {tab === "schedule" && (
          <WorkScheduleView
            schedule={config.work_schedule}
            language={lang}
            onChange={handleUpdateSchedule}
          />
        )}

        {tab === "insights" && (
          <InsightsView
            report={analyticsReport}
            rangeDays={reportDays}
            language={lang}
            triggerApps={config.trigger_apps}
            onRangeChange={(d) => {
              setReportDays(d);
              void loadAnalytics(d);
            }}
            onExportCsv={handleExportReportCsv}
            onExportMarkdown={handleExportReportMarkdown}
            onReset={handleResetAnalytics}
          />
        )}

        {tab === "safety" && (
          <SafeActionCard
            config={config}
            language={lang}
            monitors={monitors}
            onChange={handlePatchConfig}
            onCaptureSafeSpot={handleCaptureSafeSpot}
            onExportJson={handleExportJson}
            onImportJson={handleImportJson}
          />
        )}

        {tab === "logs" && (
          <ActivityLogCard
            entries={snapshot.activity_log}
            language={lang}
            onClear={handleClearLog}
          />
        )}
      </main>

      {toast && <div className="toast">{toast}</div>}
    </div>
  );
}
