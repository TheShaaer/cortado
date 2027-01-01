import { AppWindow, ChevronDown, ChevronUp, Plus, RefreshCw, Sliders, Trash2 } from "lucide-react";
import { useState } from "react";
import { getCopy } from "../i18n";
import type { ActionMode, AppConfig, AppProfile, Language, RunningProcess, TriggerApp } from "../types";

interface Props {
  config: AppConfig;
  language: Language;
  activeTriggers: string[];
  runningProcesses: RunningProcess[];
  onRefreshProcesses: () => Promise<void>;
  onAddTrigger: (name: string, processName: string) => void;
  onToggleTrigger: (id: string) => void;
  onRemoveTrigger: (id: string) => void;
  onUpdateProfile: (id: string, profile: AppProfile) => void;
}

export function TriggerAppsCard({
  config,
  language,
  activeTriggers,
  runningProcesses,
  onRefreshProcesses,
  onAddTrigger,
  onToggleTrigger,
  onRemoveTrigger,
  onUpdateProfile,
}: Props) {
  const t = getCopy(language);
  const [showPicker, setShowPicker] = useState(false);
  const [search, setSearch] = useState("");
  const [manualProc, setManualProc] = useState("");
  const [loadingProcs, setLoadingProcs] = useState(false);
  const [expandedId, setExpandedId] = useState<string | null>(null);

  const openPicker = async () => {
    const next = !showPicker;
    setShowPicker(next);
    if (next) {
      setLoadingProcs(true);
      await onRefreshProcesses();
      setLoadingProcs(false);
    }
  };

  const handleManualAdd = () => {
    const trimmed = manualProc.trim();
    if (!trimmed) return;
    const cleanName = trimmed.replace(/\.exe$/i, "");
    onAddTrigger(cleanName, trimmed);
    setManualProc("");
  };

  const filteredProcs = runningProcesses.filter((p) => {
    if (!search.trim()) return true;
    const q = search.toLowerCase();
    return (
      p.process_name.toLowerCase().includes(q) ||
      p.display_name.toLowerCase().includes(q)
    );
  });

  const existingSet = new Set(
    config.trigger_apps.map((item) => item.process_name.toLowerCase().replace(/\.exe$/, "")),
  );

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
    <div className="page-wrap">
      <div className="page-header">
        <div>
          <h1>{t.triggers.title}</h1>
          <p>{t.triggers.subtitle}</p>
        </div>
        <button className="btn btn-primary" onClick={openPicker}>
          <Plus size={15} />
          {t.actions.pickRunning}
        </button>
      </div>

      <section className="card">
        <div className="input-row">
          <input
            className="input"
            placeholder={t.triggers.placeholder}
            value={manualProc}
            onChange={(e) => setManualProc(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && handleManualAdd()}
          />
          <button className="btn" onClick={handleManualAdd}>
            {t.actions.add}
          </button>
        </div>

        {showPicker && (
          <div className="picker-box">
            <div className="input-row">
              <input
                className="input"
                placeholder={t.triggers.searchPlaceholder}
                value={search}
                onChange={(e) => setSearch(e.target.value)}
              />
              <button
                className="btn btn-sm"
                onClick={async () => {
                  setLoadingProcs(true);
                  await onRefreshProcesses();
                  setLoadingProcs(false);
                }}
                disabled={loadingProcs}
              >
                <RefreshCw size={13} />
                {t.actions.refresh}
              </button>
            </div>
            <div className="picker-list">
              {filteredProcs.slice(0, 45).map((proc) => {
                const norm = proc.process_name.toLowerCase().replace(/\.exe$/, "");
                const alreadyAdded = existingSet.has(norm);
                return (
                  <div className="picker-row" key={`${proc.process_name}-${proc.pid}`}>
                    <div className="trigger-meta">
                      <span className="trigger-name">
                        {proc.display_name}{" "}
                        {proc.has_window && (
                          <span className="pill emerald" style={{ padding: "1px 7px", fontSize: 10.5 }}>
                            {t.triggers.windowBadge}
                          </span>
                        )}
                      </span>
                      <span className="trigger-proc">{proc.process_name}</span>
                    </div>
                    <button
                      className="btn btn-sm"
                      disabled={alreadyAdded}
                      onClick={() => onAddTrigger(proc.display_name, proc.process_name)}
                    >
                      {alreadyAdded ? t.actions.added : `+ ${t.actions.add}`}
                    </button>
                  </div>
                );
              })}
            </div>
          </div>
        )}

        <div className="trigger-list">
          {config.trigger_apps.length === 0 ? (
            <div className="empty-state">
              <AppWindow size={18} style={{ marginBottom: 6, opacity: 0.7 }} />
              <div>{t.triggers.empty}</div>
            </div>
          ) : (
            config.trigger_apps.map((app) => {
              const isRunning =
                activeTriggers.includes(app.name) || activeTriggers.includes(app.process_name);
              const prof = getOrInitProfile(app);
              const isExpanded = expandedId === app.id;

              return (
                <div className={`trigger-card ${isRunning && app.enabled ? "running" : ""}`} key={app.id}>
                  <div className="trigger-head">
                    <div className="trigger-meta">
                      <div className="trigger-title-line">
                        <span className="trigger-name">{app.name}</span>
                        {isRunning && app.enabled && (
                          <span className="pill emerald">{t.triggers.runningBadge}</span>
                        )}
                        <span className={`pill ${prof.use_custom ? "accent" : ""}`}>
                          {prof.use_custom
                            ? `${t.triggers.customProfile} (${Math.round(prof.idle_threshold_secs / 60)} ${t.triggers.minutes})`
                            : t.triggers.globalDefault}
                        </span>
                      </div>
                      <span className="trigger-proc">{app.process_name}</span>
                    </div>

                    <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                      <button
                        className="btn btn-sm"
                        onClick={() => setExpandedId(isExpanded ? null : app.id)}
                      >
                        <Sliders size={13} />
                        {isExpanded ? t.triggers.hideProfile : t.triggers.editProfile}
                        {isExpanded ? <ChevronUp size={13} /> : <ChevronDown size={13} />}
                      </button>
                      <input
                        type="checkbox"
                        className="switch"
                        checked={app.enabled}
                        onChange={() => onToggleTrigger(app.id)}
                      />
                      <button className="btn btn-ghost" onClick={() => onRemoveTrigger(app.id)}>
                        <Trash2 size={14} />
                      </button>
                    </div>
                  </div>

                  {isExpanded && (
                    <div className="profile-drawer">
                      <div className="setting-row" style={{ borderRadius: 10, border: "1px solid var(--border)" }}>
                        <div className="setting-copy">
                          <strong>{t.triggers.useCustomToggle}</strong>
                          <span>{t.triggers.useCustomDesc}</span>
                        </div>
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
                        <div className="profile-grid">
                          <div className="field">
                            <div className="field-label">
                              <span>{t.triggers.idleTimeout}</span>
                              <span className="field-value tabular">
                                {Math.max(1, Math.round(prof.idle_threshold_secs / 60))} {t.triggers.minutes}
                              </span>
                            </div>
                            <input
                              type="range"
                              className="range"
                              min={1}
                              max={30}
                              value={Math.max(1, Math.round(prof.idle_threshold_secs / 60))}
                              onChange={(e) =>
                                onUpdateProfile(app.id, {
                                  ...prof,
                                  idle_threshold_secs: Number(e.target.value) * 60,
                                })
                              }
                            />
                          </div>

                          <div className="field">
                            <div className="field-label">
                              <span>{t.triggers.bufferSecs}</span>
                              <span className="field-value tabular">
                                {prof.pre_trigger_buffer_secs} {t.triggers.seconds}
                              </span>
                            </div>
                            <input
                              type="range"
                              className="range"
                              min={10}
                              max={Math.min(180, Math.max(15, prof.idle_threshold_secs - 20))}
                              step={5}
                              value={prof.pre_trigger_buffer_secs}
                              onChange={(e) =>
                                onUpdateProfile(app.id, {
                                  ...prof,
                                  pre_trigger_buffer_secs: Number(e.target.value),
                                })
                              }
                            />
                          </div>

                          <div className="field">
                            <div className="field-label">
                              <span>{t.triggers.actionMode}</span>
                            </div>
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
                              <option value="move_only">{t.safety.modes.move_only.title}</option>
                            </select>
                          </div>

                          <div className="field">
                            <div className="field-label">
                              <span>{t.triggers.clicks}</span>
                              <span className="field-value tabular">
                                {prof.action_mode === "move_only" ? "0" : prof.click_count}
                              </span>
                            </div>
                            <input
                              type="range"
                              className="range"
                              min={1}
                              max={5}
                              disabled={prof.action_mode === "move_only"}
                              value={prof.click_count}
                              onChange={(e) =>
                                onUpdateProfile(app.id, {
                                  ...prof,
                                  click_count: Number(e.target.value),
                                })
                              }
                            />
                          </div>
                        </div>
                      )}
                    </div>
                  )}
                </div>
              );
            })
          )}
        </div>
      </section>
    </div>
  );
}
