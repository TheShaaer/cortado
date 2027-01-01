import { Clock, Crosshair, MousePointerClick, Shield } from "lucide-react";
import { useState } from "react";
import { getCopy } from "../i18n";
import type { ActionMode, AppConfig, Language, SafeSpotInspection } from "../types";

interface Props {
  config: AppConfig;
  language: Language;
  onChange: (patch: Partial<AppConfig>) => void;
  onCaptureSafeSpot: () => Promise<SafeSpotInspection | null>;
}

function fmtMinSec(secs: number): string {
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
}

export function SafeActionCard({ config, language, onChange, onCaptureSafeSpot }: Props) {
  const t = getCopy(language);
  const [capturing, setCapturing] = useState(false);
  const [lastInspection, setLastInspection] = useState<SafeSpotInspection | null>(null);

  const modes: ActionMode[] = ["auto_empty_space", "pinned_safe_spot", "move_only"];
  const thresholdMins = Math.max(1, Math.round(config.idle_threshold_secs / 60));
  const maxTrigger = Math.max(15, config.idle_threshold_secs - config.pre_trigger_buffer_secs);
  const minTrigger = Math.max(15, maxTrigger - config.random_jitter_secs);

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
    <div className="page-wrap">
      <div className="page-header">
        <div>
          <h1>{t.safety.title}</h1>
          <p>{t.safety.subtitle}</p>
        </div>
      </div>

      {/* Mode Selection */}
      <section className="card">
        <div className="card-title-row">
          <div className="card-title">
            <MousePointerClick size={16} color="var(--accent)" />
            {t.safety.modeSection}
          </div>
        </div>

        <div className="mode-grid">
          {modes.map((id) => (
            <button
              key={id}
              type="button"
              className={`mode-card ${config.action_mode === id ? "selected" : ""}`}
              onClick={() => onChange({ action_mode: id })}
            >
              <strong>{t.safety.modes[id].title}</strong>
              <span>{t.safety.modes[id].desc}</span>
            </button>
          ))}
        </div>

        {config.action_mode === "pinned_safe_spot" && (
          <div className="spot-panel">
            <div>
              <div style={{ fontSize: 13.5, fontWeight: 600 }}>
                {config.safe_point
                  ? `${t.safety.pinnedTitle}: (${config.safe_point.x}, ${config.safe_point.y}) — ${config.safe_point.label}`
                  : t.safety.noSpot}
              </div>
              <p className="card-sub">{t.safety.pinnedHint}</p>
              {lastInspection && (
                <p
                  style={{
                    fontSize: 12,
                    marginTop: 4,
                    color: lastInspection.is_safe ? "var(--emerald-text)" : "var(--amber-text)",
                  }}
                >
                  UIA: {lastInspection.reason} ({lastInspection.window_class})
                </p>
              )}
            </div>
            <button className="btn btn-primary btn-sm" onClick={handleCapture} disabled={capturing}>
              <Crosshair size={14} />
              {capturing ? t.actions.capturingSpot : t.actions.captureSpot}
            </button>
          </div>
        )}

        <div className="settings-group" style={{ marginTop: 14 }}>
          <div className="setting-row">
            <div className="setting-copy" style={{ flex: 1 }}>
              <strong>{t.safety.clicksPerPulse}</strong>
              <span className="tabular">
                {config.action_mode === "move_only" ? "0" : config.click_count}
              </span>
            </div>
            <input
              type="range"
              className="range"
              style={{ maxWidth: 200 }}
              min={1}
              max={5}
              disabled={config.action_mode === "move_only"}
              value={config.click_count}
              onChange={(e) => onChange({ click_count: Number(e.target.value) })}
            />
          </div>

          <div className="setting-row">
            <div className="setting-copy">
              <strong>{t.safety.returnCursor}</strong>
              <span>{t.safety.returnCursorDesc}</span>
            </div>
            <input
              type="checkbox"
              className="switch"
              checked={config.return_cursor}
              onChange={(e) => onChange({ return_cursor: e.target.checked })}
            />
          </div>
        </div>
      </section>

      {/* Pre-Idle Timing */}
      <section className="card field-stack">
        <div className="card-title">
          <Clock size={16} color="var(--sky)" />
          {t.safety.timingSection}
        </div>

        <div className="field">
          <div className="field-label">
            <span>{t.safety.trackerTimeout}</span>
            <span className="field-value tabular">
              {thresholdMins} {t.triggers.minutes}
            </span>
          </div>
          <input
            type="range"
            className="range"
            min={1}
            max={30}
            value={thresholdMins}
            onChange={(e) => onChange({ idle_threshold_secs: Number(e.target.value) * 60 })}
          />
        </div>

        <div className="field">
          <div className="field-label">
            <span>{t.safety.preBuffer}</span>
            <span className="field-value tabular">
              {config.pre_trigger_buffer_secs} {t.triggers.seconds}
            </span>
          </div>
          <input
            type="range"
            className="range"
            min={10}
            max={Math.min(180, Math.max(15, config.idle_threshold_secs - 20))}
            step={5}
            value={config.pre_trigger_buffer_secs}
            onChange={(e) => onChange({ pre_trigger_buffer_secs: Number(e.target.value) })}
          />
        </div>

        <div className="field">
          <div className="field-label">
            <span>{t.safety.jitter}</span>
            <span className="field-value tabular">
              0–{config.random_jitter_secs} {t.triggers.seconds}
            </span>
          </div>
          <input
            type="range"
            className="range"
            min={0}
            max={45}
            step={5}
            value={config.random_jitter_secs}
            onChange={(e) => onChange({ random_jitter_secs: Number(e.target.value) })}
          />
        </div>

        <div className="callout tabular">
          {t.safety.timingCalloutPrefix} <strong>{fmtMinSec(minTrigger)}</strong>{" "}
          {t.safety.timingCalloutAnd} <strong>{fmtMinSec(maxTrigger)}</strong> —{" "}
          {t.safety.timingCalloutBefore} <strong>{thresholdMins} {t.triggers.minutes}</strong>.
        </div>

        <div className="field">
          <div className="field-label">
            <span>{t.safety.antiForget}</span>
            <span className="field-value tabular">
              {config.max_auto_session_mins === 0
                ? t.safety.disabled
                : `${config.max_auto_session_mins} ${t.triggers.minutes}`}
            </span>
          </div>
          <input
            type="range"
            className="range"
            min={0}
            max={360}
            step={15}
            value={config.max_auto_session_mins}
            onChange={(e) => onChange({ max_auto_session_mins: Number(e.target.value) })}
          />
        </div>
      </section>

      {/* Windows Background Reliability */}
      <section className="card">
        <div className="card-title-row">
          <div className="card-title">
            <Shield size={16} color="var(--emerald)" />
            {t.safety.systemSection}
          </div>
        </div>

        <div className="settings-group">
          <div className="setting-row">
            <div className="setting-copy">
              <strong>{t.safety.keepAwake}</strong>
              <span>{t.safety.keepAwakeDesc}</span>
            </div>
            <input
              type="checkbox"
              className="switch"
              checked={config.keep_system_awake_when_armed}
              onChange={(e) => onChange({ keep_system_awake_when_armed: e.target.checked })}
            />
          </div>

          <div className="setting-row">
            <div className="setting-copy">
              <strong>{t.safety.keepDisplay}</strong>
              <span>{t.safety.keepDisplayDesc}</span>
            </div>
            <input
              type="checkbox"
              className="switch"
              checked={config.keep_display_awake_when_armed}
              onChange={(e) => onChange({ keep_display_awake_when_armed: e.target.checked })}
            />
          </div>

          <div className="setting-row">
            <div className="setting-copy">
              <strong>{t.safety.pauseLock}</strong>
              <span>{t.safety.pauseLockDesc}</span>
            </div>
            <input
              type="checkbox"
              className="switch"
              checked={config.pause_on_lock_screen}
              onChange={(e) => onChange({ pause_on_lock_screen: e.target.checked })}
            />
          </div>

          <div className="setting-row">
            <div className="setting-copy">
              <strong>{t.safety.autostart}</strong>
              <span>{t.safety.autostartDesc}</span>
            </div>
            <input
              type="checkbox"
              className="switch"
              checked={config.start_with_windows}
              onChange={(e) => onChange({ start_with_windows: e.target.checked })}
            />
          </div>

          <div className="setting-row">
            <div className="setting-copy">
              <strong>{t.safety.startMin}</strong>
              <span>{t.safety.startMinDesc}</span>
            </div>
            <input
              type="checkbox"
              className="switch"
              checked={config.start_minimized_to_tray}
              onChange={(e) => onChange({ start_minimized_to_tray: e.target.checked })}
            />
          </div>
        </div>
      </section>
    </div>
  );
}
