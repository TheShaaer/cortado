import { Check, Plus, RefreshCw, Sliders, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { getCopy } from "../i18n";
import { TRACKER_PRESETS, type TrackerPreset } from "../presets";
import type {
  ActionMode,
  AppConfig,
  AppProfile,
  Language,
  RunningProcess,
  TriggerApp,
} from "../types";
import { AppIcon } from "./AppIcon";

interface Props {
  config: AppConfig;
  language: Language;
  activeTriggers: string[];
  runningProcesses: RunningProcess[];
  onRefreshProcesses: () => Promise<void>;
  onAddTrigger: (
    name: string,
    processName: string,
    iconDataUrl?: string | null,
    presetProfile?: AppProfile | null,
  ) => void;
  onToggleTrigger: (id: string) => void;
  onToggleFrontmost: (id: string) => void;
  onRemoveTrigger: (id: string) => void;
  onUpdateProfile: (id: string, profile: AppProfile) => void;
}

type SubTab = "my_apps" | "running" | "presets";

const QUICK_MINUTES = [3, 5, 10, 15, 20];

export function TriggerAppsCard({
  config,
  language,
  activeTriggers,
  runningProcesses,
  onRefreshProcesses,
  onAddTrigger,
  onToggleTrigger,
  onToggleFrontmost,
  onRemoveTrigger,
  onUpdateProfile,
}: Props) {
  const t = getCopy(language);
  const [subTab, setSubTab] = useState<SubTab>("my_apps");
  const [search, setSearch] = useState("");
  const [manualProc, setManualProc] = useState("");
  const [showBg, setShowBg] = useState(false);
  const [loading, setLoading] = useState(false);
  const [expandedId, setExpandedId] = useState<string | null>(null);

  useEffect(() => {
    if (subTab === "running" && runningProcesses.length === 0) {
      setLoading(true);
      void onRefreshProcesses().finally(() => setLoading(false));
    }
  }, [subTab, runningProcesses.length, onRefreshProcesses]);

  const existingSet = new Set(
    config.trigger_apps.map((item) => item.process_name.toLowerCase().replace(/\.exe$/, "")),
  );

  const visibleRunning = runningProcesses.filter((p) => {
    if (!showBg && !p.has_window) return false;
    if (!search.trim()) return true;
    const q = search.toLowerCase();
    return (
      p.display_name.toLowerCase().includes(q) || p.process_name.toLowerCase().includes(q)
    );
  });

  const handleManualAdd = () => {
    const trimmed = manualProc.trim();
    if (!trimmed) return;
    onAddTrigger(trimmed.replace(/\.exe$/i, ""), trimmed, null, null);
    setManualProc("");
    setSubTab("my_apps");
  };

  const handleAddPreset = (preset: TrackerPreset) => {
    onAddTrigger(preset.name, preset.process_name, null, {
      use_custom: true,
      idle_threshold_secs: preset.idle_threshold_secs,
      pre_trigger_buffer_secs: preset.pre_trigger_buffer_secs,
      action_mode: preset.action_mode,
      click_count: 2,
      return_cursor: true,
    });
  };

  const getOrInitProfile = (app: TriggerApp): AppProfile =>
    app.profile ?? {
      use_custom: false,
      idle_threshold_secs: config.idle_threshold_secs,
      pre_trigger_buffer_secs: config.pre_trigger_buffer_secs,
      action_mode: config.action_mode,
      click_count: config.click_count,
      return_cursor: config.return_cursor,
    };

  return (
    <div className="view">
      <div className="view-head">
        <div>
          <h1>{t.triggers.title}</h1>
          <p>{t.triggers.subtitle}</p>
        </div>
      </div>

      {/* Dropbox Dash style Segmented Tabs */}
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: 8 }}>
        <div className="seg-group">
          <button
            className={`seg-item ${subTab === "my_apps" ? "active" : ""}`}
            onClick={() => setSubTab("my_apps")}
          >
            {t.triggers.tabMyApps} ({config.trigger_apps.length})
          </button>
          <button
            className={`seg-item ${subTab === "running" ? "active" : ""}`}
            onClick={() => setSubTab("running")}
          >
            {t.triggers.tabRunning}
          </button>
          <button
            className={`seg-item ${subTab === "presets" ? "active" : ""}`}
            onClick={() => setSubTab("presets")}
          >
            {t.triggers.tabPresets}
          </button>
        </div>

        {subTab === "running" && (
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 12, color: "var(--text-muted)", cursor: "pointer" }}>
              <input
                type="checkbox"
                checked={showBg}
                onChange={(e) => setShowBg(e.target.checked)}
              />
              {t.triggers.showBackground}
            </label>
            <button
              className="btn btn-xs"
              disabled={loading}
              onClick={async () => {
                setLoading(true);
                await onRefreshProcesses();
                setLoading(false);
              }}
            >
              <RefreshCw size={12} />
              {t.actions.refresh}
            </button>
          </div>
        )}
      </div>

      {/* TAB 1: My Configured Trigger Apps (Linear style rows + per-app profile) */}
      {subTab === "my_apps" && (
        <>
          <div className="search-bar">
            <input
              className="input"
              placeholder={t.triggers.manualPlaceholder}
              value={manualProc}
              onChange={(e) => setManualProc(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && handleManualAdd()}
            />
            <button className="btn" onClick={handleManualAdd}>
              <Plus size={13} />
              {t.actions.add}
            </button>
          </div>

          <section className="panel-tight">
            {config.trigger_apps.length === 0 ? (
              <div className="empty-box">{t.triggers.empty}</div>
            ) : (
              config.trigger_apps.map((app) => {
                const isRunning =
                  activeTriggers.includes(app.name) || activeTriggers.includes(app.process_name);
                const prof = getOrInitProfile(app);
                const isExpanded = expandedId === app.id;
                const matchedPreset = TRACKER_PRESETS.find(
                  (p) => p.process_name.toLowerCase() === app.process_name.toLowerCase(),
                );

                return (
                  <div key={app.id} style={{ borderBottom: "1px solid var(--border)" }}>
                    <div className="row-item" style={{ borderBottom: "none" }}>
                      <div className="app-card-left">
                        <AppIcon
                          iconDataUrl={app.icon_data_url}
                          name={app.name}
                          color={matchedPreset?.color}
                          abbr={matchedPreset?.abbr}
                          size={34}
                        />
                        <div className="app-card-meta">
                          <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                            <span className="app-card-name">{app.name}</span>
                            {isRunning && app.enabled && (
                              <span className="badge green">{t.triggers.runningBadge}</span>
                            )}
                            <span className="badge">
                              {prof.use_custom
                                ? `${Math.round(prof.idle_threshold_secs / 60)}${t.triggers.min}`
                                : t.triggers.globalDefault}
                            </span>
                          </div>
                          <span className="app-card-sub">{app.process_name}</span>
                        </div>
                      </div>

                      <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                        <button
                          className="btn btn-xs"
                          onClick={() => setExpandedId(isExpanded ? null : app.id)}
                        >
                          <Sliders size={12} />
                          {t.triggers.customize}
                        </button>
                        <input
                          type="checkbox"
                          className="switch"
                          checked={app.enabled}
                          onChange={() => onToggleTrigger(app.id)}
                        />
                        <button
                          className="btn btn-ghost"
                          onClick={() => onRemoveTrigger(app.id)}
                          title="Remove"
                        >
                          <Trash2 size={14} />
                        </button>
                      </div>
                    </div>

                    {isExpanded && (
                      <div className="profile-box">
                        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                          <span style={{ fontSize: 12.5 }}>{t.triggers.frontmostOnly}</span>
                          <input
                            type="checkbox"
                            className="switch"
                            checked={Boolean(app.only_when_frontmost)}
                            onChange={() => onToggleFrontmost(app.id)}
                          />
                        </div>

                        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                          <span style={{ fontSize: 12.5, fontWeight: 500 }}>{t.triggers.useCustom}</span>
                          <input
                            type="checkbox"
                            className="switch"
                            checked={prof.use_custom}
                            onChange={(e) =>
                              onUpdateProfile(app.id, { ...prof, use_custom: e.target.checked })
                            }
                          />
                        </div>

                        {prof.use_custom && (
                          <div style={{ display: "flex", flexDirection: "column", gap: 10, paddingTop: 4 }}>
                            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: 8 }}>
                              <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                                {t.triggers.timeout}
                              </span>
                              <div className="chip-picker">
                                {QUICK_MINUTES.map((m) => (
                                  <button
                                    key={m}
                                    type="button"
                                    className={`chip-opt ${Math.round(prof.idle_threshold_secs / 60) === m ? "selected" : ""}`}
                                    onClick={() =>
                                      onUpdateProfile(app.id, {
                                        ...prof,
                                        idle_threshold_secs: m * 60,
                                      })
                                    }
                                  >
                                    {m} {t.triggers.min}
                                  </button>
                                ))}
                              </div>
                            </div>

                            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: 8 }}>
                              <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                                {t.triggers.buffer}
                              </span>
                              <div className="chip-picker">
                                {[20, 30, 45, 60].map((sec) => (
                                  <button
                                    key={sec}
                                    type="button"
                                    className={`chip-opt ${prof.pre_trigger_buffer_secs === sec ? "selected" : ""}`}
                                    onClick={() =>
                                      onUpdateProfile(app.id, {
                                        ...prof,
                                        pre_trigger_buffer_secs: sec,
                                      })
                                    }
                                  >
                                    {sec} {t.triggers.sec}
                                  </button>
                                ))}
                              </div>
                            </div>

                            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                              <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                                {t.triggers.mode}
                              </span>
                              <select
                                className="select"
                                value={prof.action_mode}
                                onChange={(e) =>
                                  onUpdateProfile(app.id, {
                                    ...prof,
                                    action_mode: e.target.value as ActionMode,
                                  })
                                }
                              >
                                <option value="auto_empty_space">
                                  {t.safety.modes.auto_empty_space.title}
                                </option>
                                <option value="pinned_safe_spot">
                                  {t.safety.modes.pinned_safe_spot.title}
                                </option>
                                <option value="micro_scroll">
                                  {t.safety.modes.micro_scroll.title}
                                </option>
                                <option value="move_only">
                                  {t.safety.modes.move_only.title}
                                </option>
                                <option value="power_only">
                                  {t.safety.modes.power_only.title}
                                </option>
                              </select>
                            </div>
                          </div>
                        )}
                      </div>
                    )}
                  </div>
                );
              })
            )}
          </section>
        </>
      )}

      {/* TAB 2: Visual Running Windows App Picker (Real Windows Icons!) */}
      {subTab === "running" && (
        <>
          <div className="search-bar">
            <input
              className="input"
              placeholder={t.triggers.searchPlaceholder}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
          </div>

          <div className="app-grid">
            {visibleRunning.map((proc) => {
              const norm = proc.process_name.toLowerCase().replace(/\.exe$/, "");
              const isAdded = existingSet.has(norm);
              return (
                <div className="app-card" key={`${proc.process_name}-${proc.pid}`}>
                  <div className="app-card-left">
                    <AppIcon
                      iconDataUrl={proc.icon_data_url}
                      name={proc.display_name}
                      size={36}
                    />
                    <div className="app-card-meta">
                      <span className="app-card-name" title={proc.display_name}>
                        {proc.display_name}
                      </span>
                      <span className="app-card-sub">{proc.process_name}</span>
                    </div>
                  </div>
                  <button
                    className={`btn btn-xs ${isAdded ? "" : "btn-primary"}`}
                    disabled={isAdded}
                    onClick={() =>
                      onAddTrigger(proc.display_name, proc.process_name, proc.icon_data_url, null)
                    }
                  >
                    {isAdded ? <Check size={13} /> : <Plus size={13} />}
                    {isAdded ? t.actions.added : t.actions.add}
                  </button>
                </div>
              );
            })}
          </div>
          {visibleRunning.length === 0 && (
            <div className="panel empty-box">
              {loading ? "..." : t.triggers.searchPlaceholder}
            </div>
          )}
        </>
      )}

      {/* TAB 3: One-Click Popular Tracker Presets (Tier 2 #21) */}
      {subTab === "presets" && (
        <div className="app-grid">
          {TRACKER_PRESETS.map((preset) => {
            const norm = preset.process_name.toLowerCase().replace(/\.exe$/, "");
            const isAdded = existingSet.has(norm);
            return (
              <div className="app-card" key={preset.id}>
                <div className="app-card-left">
                  <AppIcon
                    name={preset.name}
                    color={preset.color}
                    abbr={preset.abbr}
                    size={36}
                  />
                  <div className="app-card-meta">
                    <span className="app-card-name">{preset.name}</span>
                    <span className="app-card-sub">
                      {language === "ar" ? preset.desc_ar : preset.desc_en}
                    </span>
                  </div>
                </div>
                <button
                  className={`btn btn-xs ${isAdded ? "" : "btn-primary"}`}
                  disabled={isAdded}
                  onClick={() => handleAddPreset(preset)}
                >
                  {isAdded ? <Check size={13} /> : <Plus size={13} />}
                  {isAdded ? t.actions.added : t.actions.add}
                </button>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
