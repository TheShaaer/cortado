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
    <div className="view">
      <div className="view-head">
        <div>
          <h1>{t.safety.title}</h1>
          <p>{t.safety.subtitle}</p>
        </div>
      </div>

      {/* Default Action Mode (4 compact tiles) */}
      <section className="panel">
        <div className="section-label">{t.safety.actionTitle}</div>
        <div className="mode-grid-4">
          {modes.map((id) => (
            <button
              key={id}
              type="button"
              className={`mode-tile ${config.action_mode === id ? "selected" : ""}`}
              onClick={() => onChange({ action_mode: id })}
            >
              <strong>{t.safety.modes[id].title}</strong>
              <span>{t.safety.modes[id].desc}</span>
            </button>
          ))}
        </div>

        {config.action_mode === "pinned_safe_spot" && (
          <div className="notice" style={{ marginTop: 10 }}>
            <div>
              <strong>
                {config.safe_point
                  ? `(${config.safe_point.x}, ${config.safe_point.y}) • ${config.safe_point.label}`
                  : t.safety.pinnedNone}
              </strong>
              {lastInspection && (
                <div style={{ fontSize: 11.5, color: "var(--text-muted)", marginTop: 2 }}>
                  {lastInspection.reason} ({lastInspection.window_class})
                </div>
              )}
            </div>
            <button className="btn btn-primary btn-xs" onClick={handleCapture} disabled={capturing}>
              <Crosshair size={13} />
              {capturing ? t.actions.capturingSpot : t.actions.captureSpot}
            </button>
          </div>
        )}
      </section>

      {/* Timing & Multi-Monitor Grouped Rows */}
      <section className="panel-tight">
        <div className="row-item">
          <div className="row-copy">
            <strong>{t.safety.timeout}</strong>
          </div>
          <div className="chip-picker">
            {[3, 5, 10, 15, 20].map((m) => (
              <button
                key={m}
                className={`chip-opt ${thresholdMins === m ? "selected" : ""}`}
                onClick={() => onChange({ idle_threshold_secs: m * 60 })}
              >
                {m} {t.triggers.min}
              </button>
            ))}
          </div>
        </div>

        <div className="row-item">
          <div className="row-copy">
            <strong>{t.safety.buffer}</strong>
          </div>
          <div className="chip-picker">
            {[20, 30, 45, 60, 90].map((s) => (
              <button
                key={s}
                className={`chip-opt ${config.pre_trigger_buffer_secs === s ? "selected" : ""}`}
                onClick={() => onChange({ pre_trigger_buffer_secs: s })}
              >
                {s} {t.triggers.sec}
              </button>
            ))}
          </div>
        </div>

        <div className="row-item">
          <div className="row-copy">
            <strong>{t.safety.jitter}</strong>
          </div>
          <div className="chip-picker">
            {[0, 10, 15, 25].map((s) => (
              <button
                key={s}
                className={`chip-opt ${config.random_jitter_secs === s ? "selected" : ""}`}
                onClick={() => onChange({ random_jitter_secs: s })}
              >
                ±{s} {t.triggers.sec}
              </button>
            ))}
          </div>
        </div>

        <div className="row-item">
          <div className="row-copy">
            <strong>{t.safety.clicks}</strong>
          </div>
          <div className="chip-picker">
            {[1, 2, 3].map((c) => (
              <button
                key={c}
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

        <div className="row-item">
          <div className="row-copy">
            <strong>{t.safety.monitorLabel}</strong>
          </div>
          <select
            className="select"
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

        <div className="row-item">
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

        <div className="row-item">
          <div className="row-copy">
            <strong>{t.safety.antiForget}</strong>
          </div>
          <div className="chip-picker">
            {[0, 60, 120, 180, 240].map((m) => (
              <button
                key={m}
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
      </section>

      {/* Smart Guards & Windows Reliability */}
      <section className="panel-tight">
        <div className="row-item">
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

        <div className="row-item">
          <div className="row-copy">
            <strong>{t.safety.batteryGuard}</strong>
            <span>{t.safety.batteryGuardDesc}</span>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 10, flexShrink: 0 }}>
            {config.pause_on_low_battery && (
              <select
                className="select tabular"
                style={{ minWidth: 74 }}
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

        <div className="row-item">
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

        <div className="row-item">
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

        <div className="row-item">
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

        <div className="row-item">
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

        <div className="row-item">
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

        <div className="row-item">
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
      </section>

      {/* Tier 2 #24: JSON Export / Import */}
      <section className="panel-tight">
        <div className="row-item" style={{ flexWrap: "wrap", gap: 10 }}>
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
        {showImport && (
          <div className="profile-box">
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
      </section>
    </div>
  );
}
