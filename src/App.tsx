import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  AppWindow,
  CalendarClock,
  Coffee,
  Globe,
  Moon,
  ScrollText,
  Sliders,
  Sun,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { ActivityLogCard } from "./components/ActivityLogCard";
import { SafeActionCard } from "./components/SafeActionCard";
import { StatusHero } from "./components/StatusHero";
import { TriggerAppsCard } from "./components/TriggerAppsCard";
import { WorkScheduleView } from "./components/WorkScheduleView";
import { getCopy } from "./i18n";
import type {
  AppConfig,
  AppProfile,
  EngineSnapshot,
  RunningProcess,
  SafeSpotInspection,
  WorkSchedule,
} from "./types";

type NavTab = "overview" | "triggers" | "schedule" | "safety" | "logs";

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
  },
  language: "ar",
  theme: "dark",
};

const DEFAULT_SNAPSHOT: EngineSnapshot = {
  phase: "dormant",
  active_triggers: [],
  active_profile_label: "Global",
  active_threshold_secs: 600,
  idle_secs: 0,
  next_action_at_secs: 555,
  remaining_secs: 555,
  manual_paused: false,
  os_keep_awake_active: false,
  os_eco_qos_disabled: false,
  auto_session_elapsed_mins: 0,
  nudges_today: 0,
  last_action_summary: null,
  activity_log: [],
};

export default function App() {
  const [tab, setTab] = useState<NavTab>("overview");
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [snapshot, setSnapshot] = useState<EngineSnapshot>(DEFAULT_SNAPSHOT);
  const [runningProcesses, setRunningProcesses] = useState<RunningProcess[]>([]);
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
    let unlisten: (() => void) | undefined;

    (async () => {
      try {
        const [loadedCfg, loadedSnap] = await Promise.all([
          invoke<AppConfig>("get_config"),
          invoke<EngineSnapshot>("get_engine_snapshot"),
        ]);
        setConfig(loadedCfg);
        setSnapshot(loadedSnap);

        unlisten = await listen<EngineSnapshot>("engine-state", (event) => {
          setSnapshot(event.payload);
        });
      } catch (err) {
        console.error("Failed to connect to Tauri backend:", err);
      }
    })();

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const persistConfig = useCallback(
    async (next: AppConfig, toastMsg?: string) => {
      setConfig(next);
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

  const handleRefreshProcesses = async () => {
    try {
      const procs = await invoke<RunningProcess[]>("list_running_processes");
      setRunningProcesses(procs);
    } catch (err) {
      console.error("Failed to list processes:", err);
    }
  };

  const handleAddTrigger = (name: string, processName: string) => {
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
          profile: null,
        },
      ],
    };
    void persistConfig(next, `${t.toasts.addedTrigger}: ${name}`);
  };

  const handleToggleTrigger = (id: string) => {
    const next: AppConfig = {
      ...config,
      trigger_apps: config.trigger_apps.map((item) =>
        item.id === id ? { ...item, enabled: !item.enabled } : item,
      ),
    };
    void persistConfig(next);
  };

  const handleRemoveTrigger = (id: string) => {
    const next: AppConfig = {
      ...config,
      trigger_apps: config.trigger_apps.filter((item) => item.id !== id),
    };
    void persistConfig(next, t.toasts.removedTrigger);
  };

  const handleUpdateProfile = (id: string, profile: AppProfile) => {
    const next: AppConfig = {
      ...config,
      trigger_apps: config.trigger_apps.map((item) =>
        item.id === id ? { ...item, profile } : item,
      ),
    };
    void persistConfig(next);
  };

  const handleUpdateSchedule = (work_schedule: WorkSchedule) => {
    void persistConfig({ ...config, work_schedule });
  };

  const handleTogglePause = async () => {
    const nextSnap = await invoke<EngineSnapshot>("toggle_pause");
    setSnapshot(nextSnap);
  };

  const handleTestNudge = async () => {
    await invoke("trigger_test_nudge");
    showToast(t.toasts.testing);
  };

  const handleClearLog = async () => {
    const nextSnap = await invoke<EngineSnapshot>("clear_activity_log");
    setSnapshot(nextSnap);
  };

  const handleCaptureSafeSpot = async (): Promise<SafeSpotInspection | null> => {
    try {
      const inspected = await invoke<SafeSpotInspection>("capture_safe_spot_delayed", {
        delaySecs: 3,
      });
      const updated = await invoke<AppConfig>("save_safe_spot", {
        spot: {
          x: inspected.x,
          y: inspected.y,
          label: inspected.control_type || inspected.window_class || "Custom Spot",
        },
      });
      setConfig(updated);
      showToast(
        inspected.is_safe
          ? `${t.toasts.spotSafe} (${inspected.x}, ${inspected.y})`
          : `${t.toasts.spotWarn} (${inspected.x}, ${inspected.y})`,
      );
      return inspected;
    } catch (err) {
      console.error("Failed to capture safe spot:", err);
      return null;
    }
  };

  const phaseDotColor =
    snapshot.phase === "armed"
      ? "var(--emerald)"
      : snapshot.phase === "acting"
        ? "var(--sky)"
        : snapshot.phase === "dormant"
          ? "var(--text-muted)"
          : "var(--amber)";

  return (
    <div className="workspace">
      <aside className="sidebar">
        <div>
          <div className="brand-block">
            <div className="brand-icon">
              <Coffee size={20} strokeWidth={2.3} />
            </div>
            <div>
              <div className="brand-name">Cortado</div>
              <div className="brand-sub">{t.brandTagline}</div>
            </div>
          </div>

          <div className="sidebar-status-chip">
            <span
              className={`dot ${snapshot.phase === "armed" || snapshot.phase === "acting" ? "pulse" : ""}`}
              style={{ color: phaseDotColor }}
            />
            <span>{t.phases[snapshot.phase].label}</span>
          </div>

          <nav className="nav-list">
            <button
              className={`nav-btn ${tab === "overview" ? "active" : ""}`}
              onClick={() => setTab("overview")}
            >
              <span className="nav-btn-left">
                <Activity size={16} />
                {t.nav.overview}
              </span>
            </button>

            <button
              className={`nav-btn ${tab === "triggers" ? "active" : ""}`}
              onClick={() => setTab("triggers")}
            >
              <span className="nav-btn-left">
                <AppWindow size={16} />
                {t.nav.triggers}
              </span>
              <span className="nav-badge tabular">{config.trigger_apps.length}</span>
            </button>

            <button
              className={`nav-btn ${tab === "schedule" ? "active" : ""}`}
              onClick={() => setTab("schedule")}
            >
              <span className="nav-btn-left">
                <CalendarClock size={16} />
                {t.nav.schedule}
              </span>
              {config.work_schedule.enabled && <span className="nav-badge">ON</span>}
            </button>

            <button
              className={`nav-btn ${tab === "safety" ? "active" : ""}`}
              onClick={() => setTab("safety")}
            >
              <span className="nav-btn-left">
                <Sliders size={16} />
                {t.nav.safety}
              </span>
            </button>

            <button
              className={`nav-btn ${tab === "logs" ? "active" : ""}`}
              onClick={() => setTab("logs")}
            >
              <span className="nav-btn-left">
                <ScrollText size={16} />
                {t.nav.logs}
              </span>
              <span className="nav-badge tabular">{snapshot.activity_log.length}</span>
            </button>
          </nav>
        </div>

        <div className="sidebar-footer">
          <div className="pref-row">
            <button
              className="seg-btn"
              onClick={() => handlePatchConfig({ language: lang === "ar" ? "en" : "ar" })}
            >
              <Globe size={13} />
              {lang === "ar" ? "EN" : "عربي"}
            </button>
            <button
              className="seg-btn"
              onClick={() =>
                handlePatchConfig({ theme: config.theme === "dark" ? "light" : "dark" })
              }
            >
              {config.theme === "dark" ? <Sun size={13} /> : <Moon size={13} />}
              {config.theme === "dark" ? t.actions.lightTheme : t.actions.darkTheme}
            </button>
          </div>
        </div>
      </aside>

      <main className="main-pane">
        {tab === "overview" && (
          <StatusHero
            snapshot={snapshot}
            language={lang}
            onTogglePause={handleTogglePause}
            onTestNudge={handleTestNudge}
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

        {tab === "safety" && (
          <SafeActionCard
            config={config}
            language={lang}
            onChange={handlePatchConfig}
            onCaptureSafeSpot={handleCaptureSafeSpot}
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

      {toast && <div className="save-toast">{toast}</div>}
    </div>
  );
}
