import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Activity } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { ActivityLogCard } from "./components/ActivityLogCard";
import { IdleSafetyCard } from "./components/IdleSafetyCard";
import { SafeActionCard } from "./components/SafeActionCard";
import { StatusHero } from "./components/StatusHero";
import { TriggerAppsCard } from "./components/TriggerAppsCard";
import type { AppConfig, EngineSnapshot, RunningProcess, SafeSpotInspection } from "./types";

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
};

const DEFAULT_SNAPSHOT: EngineSnapshot = {
  phase: "dormant",
  active_triggers: [],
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
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [snapshot, setSnapshot] = useState<EngineSnapshot>(DEFAULT_SNAPSHOT);
  const [runningProcesses, setRunningProcesses] = useState<RunningProcess[]>([]);
  const [toast, setToast] = useState<string | null>(null);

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
    const next = { ...config, ...patch };
    void persistConfig(next);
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
      (t) => t.process_name.toLowerCase().replace(/\.exe$/, "") === norm,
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
        },
      ],
    };
    void persistConfig(next, `Added trigger: ${name}`);
  };

  const handleToggleTrigger = (id: string) => {
    const next: AppConfig = {
      ...config,
      trigger_apps: config.trigger_apps.map((t) =>
        t.id === id ? { ...t, enabled: !t.enabled } : t,
      ),
    };
    void persistConfig(next);
  };

  const handleRemoveTrigger = (id: string) => {
    const next: AppConfig = {
      ...config,
      trigger_apps: config.trigger_apps.filter((t) => t.id !== id),
    };
    void persistConfig(next, "Removed trigger app");
  };

  const handleTogglePause = async () => {
    const nextSnap = await invoke<EngineSnapshot>("toggle_pause");
    setSnapshot(nextSnap);
  };

  const handleTestNudge = async () => {
    await invoke("trigger_test_nudge");
    showToast("Running safe test nudge...");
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
          ? `Safe spot verified & pinned (${inspected.x}, ${inspected.y})`
          : `Pinned (${inspected.x}, ${inspected.y}) — warning: ${inspected.control_type}`,
      );
      return inspected;
    } catch (err) {
      console.error("Failed to capture safe spot:", err);
      return null;
    }
  };

  return (
    <main className="app-shell">
      <header className="top-bar">
        <div className="brand">
          <div className="brand-mark">
            <Activity size={20} color="#ecfdf5" strokeWidth={2.5} />
          </div>
          <div>
            <h1>Cortado</h1>
            <p>App-triggered, safe anti-idle utility • Windows v0.1 (macOS-ready architecture)</p>
          </div>
        </div>
        <div className="top-actions">
          <span className="pill">Open-Source Ready (MIT)</span>
        </div>
      </header>

      <StatusHero
        snapshot={snapshot}
        config={config}
        onTogglePause={handleTogglePause}
        onTestNudge={handleTestNudge}
      />

      <div className="grid-2">
        <TriggerAppsCard
          triggers={config.trigger_apps}
          activeTriggers={snapshot.active_triggers}
          runningProcesses={runningProcesses}
          onRefreshProcesses={handleRefreshProcesses}
          onAddTrigger={handleAddTrigger}
          onToggleTrigger={handleToggleTrigger}
          onRemoveTrigger={handleRemoveTrigger}
        />

        <IdleSafetyCard config={config} onChange={handlePatchConfig} />
      </div>

      <SafeActionCard
        config={config}
        onChange={handlePatchConfig}
        onCaptureSafeSpot={handleCaptureSafeSpot}
      />

      <ActivityLogCard entries={snapshot.activity_log} onClear={handleClearLog} />

      {toast && <div className="save-toast">{toast}</div>}
    </main>
  );
}
