import { Crosshair, Download, Upload } from "lucide-react";
import { useState } from "react";
import { getCopy } from "../i18n";
import type {
  ActionMode,
  AppConfig,
  Language,
  MonitorInfo,
  SafeSpotInspection,
} from "../types";

interface Props {
  config: AppConfig;
  language: Language;
  monitors: MonitorInfo[];
  onChange: (patch: Partial<AppConfig>) => void;
  onCaptureSafeSpot: () => Promise<SafeSpotInspection | null>;
  onExportJson: () => Promise<void>;
  onImportJson: (raw: string) => Promise<boolean>;
}

type PrefsTab = "action" | "guards" | "system";

export function SafeActionCard({
  config,
  language,
  monitors,
  onChange,
  onCaptureSafeSpot,
  onExportJson,
  onImportJson,
}: Props) {
  const t = getCopy(language);
  const [subTab, setSubTab] = useState<PrefsTab>("action");
  const [capturing, setCapturing] = useState(false);
  const [lastInspection, setLastInspection] = useState<SafeSpotInspection | null>(null);
  const [showImport, setShowImport] = useState(false);
  const [importText, setImportText] = useState("");

  const modes: ActionMode[] = [
    "auto_empty_space",
    "pinned_safe_spot",
    "micro_scroll",
    "move_only",
    "power_only",
  ];
  const thresholdMins = Math.max(1, Math.round(config.idle_threshold_secs / 60));
  const activeModeMeta = t.safety.modes[config.action_mode];

  const handleCapture = async () => {
    setCapturing(true);
    try {
      const inspected = await onCaptureSafeSpot();
      setLastInspection(inspected);
    } finally {
      setCapturing(false);
    }
  };

  return (
    <div className="view view-compact">
      <div className="view-head">
        <div>
          <h1>{t.safety.title}</h1>
          <p>{t.safety.subtitle}</p>
        </div>
      </div>

      {/* Dropbox Dash / Notion style Underline Sub-Tabs (Zero Scroll!) */}
      <div className="underline-tabs" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={subTab === "action"}
          className={`underline-tab ${subTab === "action" ? "active" : ""}`}
          onClick={() => setSubTab("action")}
        >
          {t.safety.tabAction}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={subTab === "guards"}
          className={`underline-tab ${subTab === "guards" ? "active" : ""}`}
          onClick={() => setSubTab("guards")}
        >
          {t.safety.tabGuards}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={subTab === "system"}
          className={`underline-tab ${subTab === "system" ? "active" : ""}`}
          onClick={() => setSubTab("system")}
        >
          {t.safety.tabSystem}
        </button>
      </div>

      {/* TAB 1: Action Mode + Timing & Display (Fits 100% inside 640px with zero scroll) */}
      {subTab === "action" && (
        <div className="settings-stack">
          <div className="settings-group">
            <div className="settings-group-title">{t.safety.sectionModes}</div>
            <div className="mode-pills">
              {modes.map((id) => {
                const isSelected = config.action_mode === id;
                return (
                  <button
                    key={id}
                    type="button"
                    className={`mode-pill ${isSelected ? "selected" : ""}`}
                    onClick={() => onChange({ action_mode: id })}
                  >
                    <span className={`radio-dot ${isSelected ? "on" : ""}`} />
                    <span>{t.safety.modes[id].title}</span>
                  </button>
                );
              })}
            </div>
            <div className="mode-hint-bar">
              <span>{activeModeMeta.desc}</span>
              {config.action_mode === "pinned_safe_spot" && (
                <div style={{ display: "flex", alignItems: "center", gap: 8, flexShrink: 0 }}>
                  {config.safe_point && (
                    <span className="badge tabular" dir="ltr">
                      ({config.safe_point.x}, {config.safe_point.y})
                    </span>
                  )}
                  <button className="btn btn-primary btn-xs" onClick={handleCapture} disabled={capturing}>
                    <Crosshair size={12} />
                    {capturing ? t.actions.capturingSpot : t.actions.captureSpot}
                  </button>
                </div>
              )}
            </div>
            {config.action_mode === "pinned_safe_spot" && lastInspection && (
              <div style={{ fontSize: 11.5, color: "var(--text-muted)", marginTop: 4 }}>
                {lastInspection.reason} ({lastInspection.window_class})
              </div>
            )}
          </div>

          <div className="settings-group">
            <div className="settings-group-title">{t.safety.sectionTiming}</div>
            <div className="flat-list">
              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.timeout}</strong>
                </div>
                <div className="chip-picker">
                  {[3, 5, 10, 15, 20].map((m) => (
                    <button
                      key={m}
                      type="button"
                      className={`chip-opt ${thresholdMins === m ? "selected" : ""}`}
                      onClick={() => onChange({ idle_threshold_secs: m * 60 })}
                    >
                      {m} {t.triggers.min}
                    </button>
                  ))}
                </div>
              </div>

              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.buffer}</strong>
                </div>
                <div className="chip-picker">
                  {[20, 30, 45, 60, 90].map((s) => (
                    <button
                      key={s}
                      type="button"
                      className={`chip-opt ${config.pre_trigger_buffer_secs === s ? "selected" : ""}`}
                      onClick={() => onChange({ pre_trigger_buffer_secs: s })}
                    >
                      {s} {t.triggers.sec}
                    </button>
                  ))}
                </div>
              </div>

              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.jitter}</strong>
                </div>
                <div className="chip-picker">
                  {[0, 10, 15, 25].map((s) => (
                    <button
                      key={s}
                      type="button"
                      className={`chip-opt ${config.random_jitter_secs === s ? "selected" : ""}`}
                      onClick={() => onChange({ random_jitter_secs: s })}
                    >
                      ±{s} {t.triggers.sec}
                    </button>
                  ))}
                </div>
              </div>

              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.clicks}</strong>
                </div>
                <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                  <div className="chip-picker">
                    {[1, 2, 3].map((c) => (
                      <button
                        key={c}
                        type="button"
                        disabled={
                          config.action_mode === "move_only" ||
                          config.action_mode === "micro_scroll" ||
                          config.action_mode === "power_only"
                        }
                        className={`chip-opt ${config.click_count === c ? "selected" : ""}`}
                        onClick={() => onChange({ click_count: c })}
                      >
                        {c}×
                      </button>
                    ))}
                  </div>
                </div>
              </div>

              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.antiForget}</strong>
                </div>
                <div className="chip-picker">
                  {[0, 60, 120, 180, 240].map((m) => (
                    <button
                      key={m}
                      type="button"
                      className={`chip-opt ${config.max_auto_session_mins === m ? "selected" : ""}`}
                      onClick={() => onChange({ max_auto_session_mins: m })}
                    >
                      {m === 0
                        ? language === "ar"
                          ? "إيقاف"
                          : "Off"
                        : language === "ar"
                          ? `${m / 60} س`
                          : `${m / 60}h`}
                    </button>
                  ))}
                </div>
              </div>

              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.monitorLabel}</strong>
                </div>
                <select
                  className="select select-ghost"
                  value={config.preferred_monitor_index === null ? "auto" : String(config.preferred_monitor_index)}
                  onChange={(e) => {
                    if (e.target.value === "auto") {
                      onChange({ preferred_monitor_index: null, preferred_monitor_id: null });
                    } else {
                      const idx = Number(e.target.value);
                      const found = monitors.find((m) => m.index === idx);
                      onChange({
                        preferred_monitor_index: idx,
                        preferred_monitor_id: found?.device_id ?? null,
                      });
                    }
                  }}
                >
                  <option value="auto">{t.safety.monitorAuto}</option>
                  {monitors.map((m) => (
                    <option key={m.index} value={String(m.index)}>
                      {m.label}
                    </option>
                  ))}
                </select>
              </div>

              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.returnCursor}</strong>
                </div>
                <input
                  type="checkbox"
                  className="switch"
                  checked={config.return_cursor}
                  onChange={(e) => onChange({ return_cursor: e.target.checked })}
                />
              </div>
            </div>
          </div>
        </div>
      )}

      {/* TAB 2: Smart Guards & Power (Notion borderless flat list, zero scroll) */}
      {subTab === "guards" && (
        <div className="settings-stack">
          <div className="settings-group">
            <div className="settings-group-title">{t.safety.sectionGuards}</div>
            <div className="flat-list">
              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.meetingGuard}</strong>
                  <span>{t.safety.meetingGuardDesc}</span>
                </div>
                <input
                  type="checkbox"
                  className="switch"
                  checked={config.meeting_mode_guard}
                  onChange={(e) => onChange({ meeting_mode_guard: e.target.checked })}
                />
              </div>

              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.batteryGuard}</strong>
                  <span>{t.safety.batteryGuardDesc}</span>
                </div>
                <div style={{ display: "flex", alignItems: "center", gap: 10, flexShrink: 0 }}>
                  {config.pause_on_low_battery && (
                    <select
                      className="select select-ghost tabular"
                      style={{ minWidth: 70 }}
                      value={String(config.low_battery_threshold_pct)}
                      onChange={(e) => onChange({ low_battery_threshold_pct: Number(e.target.value) })}
                    >
                      {[15, 20, 25, 30].map((p) => (
                        <option key={p} value={String(p)}>
                          {p}%
                        </option>
                      ))}
                    </select>
                  )}
                  <input
                    type="checkbox"
                    className="switch"
                    checked={config.pause_on_low_battery}
                    onChange={(e) => onChange({ pause_on_low_battery: e.target.checked })}
                  />
                </div>
              </div>

              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.lockGuard}</strong>
                </div>
                <input
                  type="checkbox"
                  className="switch"
                  checked={config.pause_on_lock_screen}
                  onChange={(e) => onChange({ pause_on_lock_screen: e.target.checked })}
                />
              </div>
            </div>
          </div>

          <div className="settings-group">
            <div className="settings-group-title">{t.safety.sectionPower}</div>
            <div className="flat-list">
              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.keepAwake}</strong>
                </div>
                <input
                  type="checkbox"
                  className="switch"
                  checked={config.keep_system_awake_when_armed}
                  onChange={(e) => onChange({ keep_system_awake_when_armed: e.target.checked })}
                />
              </div>

              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.keepDisplay}</strong>
                </div>
                <input
                  type="checkbox"
                  className="switch"
                  checked={config.keep_display_awake_when_armed}
                  onChange={(e) => onChange({ keep_display_awake_when_armed: e.target.checked })}
                />
              </div>
            </div>
          </div>
        </div>
      )}

      {/* TAB 3: Windows System & JSON Backup (Zero scroll) */}
      {subTab === "system" && (
        <div className="settings-stack">
          <div className="settings-group">
            <div className="settings-group-title">{t.safety.sectionSystem}</div>
            <div className="flat-list">
              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.monoTray}</strong>
                </div>
                <input
                  type="checkbox"
                  className="switch"
                  checked={config.monochrome_tray_icon}
                  onChange={(e) => onChange({ monochrome_tray_icon: e.target.checked })}
                />
              </div>

              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.autostart}</strong>
                </div>
                <input
                  type="checkbox"
                  className="switch"
                  checked={config.start_with_windows}
                  onChange={(e) => onChange({ start_with_windows: e.target.checked })}
                />
              </div>

              <div className="flat-row">
                <div className="row-copy">
                  <strong>{t.safety.startMin}</strong>
                </div>
                <input
                  type="checkbox"
                  className="switch"
                  checked={config.start_minimized_to_tray}
                  onChange={(e) => onChange({ start_minimized_to_tray: e.target.checked })}
                />
              </div>
            </div>
          </div>

          <div className="settings-group">
            <div className="settings-group-title">{t.safety.sectionBackup}</div>
            <div className="flat-list">
              <div className="flat-row" style={{ flexWrap: "wrap", gap: 10 }}>
                <div className="row-copy">
                  <strong>{t.safety.backupTitle}</strong>
                  <span>{t.safety.backupDesc}</span>
                </div>
                <div style={{ display: "flex", gap: 6, flexShrink: 0 }}>
                  <button className="btn btn-xs" onClick={onExportJson}>
                    <Download size={12} />
                    {t.actions.exportJson}
                  </button>
                  <button className="btn btn-xs" onClick={() => setShowImport(!showImport)}>
                    <Upload size={12} />
                    {t.actions.importJson}
                  </button>
                </div>
              </div>
            </div>

            {showImport && (
              <div className="import-drawer">
                <textarea
                  className="textarea"
                  rows={4}
                  placeholder={t.safety.importPlaceholder}
                  value={importText}
                  onChange={(e) => setImportText(e.target.value)}
                />
                <div style={{ display: "flex", gap: 6, justifyContent: "flex-end" }}>
                  <button className="btn btn-xs" onClick={() => setShowImport(false)}>
                    {t.actions.cancel}
                  </button>
                  <button
                    className="btn btn-primary btn-xs"
                    onClick={async () => {
                      const ok = await onImportJson(importText);
                      if (ok) {
                        setImportText("");
                        setShowImport(false);
                      }
                    }}
                  >
                    {t.actions.applyImport}
                  </button>
                </div>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
