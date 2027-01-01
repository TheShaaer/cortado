import { Clock, Shield } from "lucide-react";
import type { AppConfig } from "../types";

interface Props {
  config: AppConfig;
  onChange: (patch: Partial<AppConfig>) => void;
}

function fmtMinSec(secs: number): string {
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return `${m}m ${String(s).padStart(2, "0")}s`;
}

export function IdleSafetyCard({ config, onChange }: Props) {
  const thresholdMins = Math.max(1, Math.round(config.idle_threshold_secs / 60));
  const maxTrigger = Math.max(15, config.idle_threshold_secs - config.pre_trigger_buffer_secs);
  const minTrigger = Math.max(15, maxTrigger - config.random_jitter_secs);

  return (
    <section className="card">
      <div className="card-header">
        <div>
          <div className="card-title">
            <Clock size={16} color="#38bdf8" />
            Idle Timing & OS Protection
          </div>
          <p className="card-sub">
            Intervenes right before your work tracker marks you idle/freezed.
          </p>
        </div>
      </div>

      <div className="field-stack">
        <div className="field">
          <div className="field-label">
            <span>Tracker Idle Timeout</span>
            <span className="field-value">{thresholdMins} minutes</span>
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
            <span>Pre-Idle Safety Buffer</span>
            <span className="field-value">{config.pre_trigger_buffer_secs}s before timeout</span>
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
            <span>Natural Random Jitter</span>
            <span className="field-value">0–{config.random_jitter_secs}s variance</span>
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

        <div className="callout">
          With current settings, Cortado nudges between{" "}
          <strong>{fmtMinSec(minTrigger)}</strong> and <strong>{fmtMinSec(maxTrigger)}</strong> —
          always before the <strong>{thresholdMins}m</strong> tracker cutoff.
        </div>

        <div className="field">
          <div className="field-label">
            <span>Anti-Forget Session Cap (0 = Off)</span>
            <span className="field-value">
              {config.max_auto_session_mins === 0
                ? "Disabled"
                : `${config.max_auto_session_mins} mins`}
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

        <div className="card-title" style={{ marginTop: 4, fontSize: 13 }}>
          <Shield size={14} color="#10b981" />
          Windows Background Reliability
        </div>

        <div className="toggle-list">
          <label className="toggle-row">
            <span>
              Prevent OS Sleep While Armed
              <small>Uses SetThreadExecutionState so Windows never suspends the watcher</small>
            </span>
            <input
              type="checkbox"
              className="switch"
              checked={config.keep_system_awake_when_armed}
              onChange={(e) => onChange({ keep_system_awake_when_armed: e.target.checked })}
            />
          </label>

          <label className="toggle-row">
            <span>
              Pause on Lock Screen / UAC
              <small>Never sends input while desktop is locked</small>
            </span>
            <input
              type="checkbox"
              className="switch"
              checked={config.pause_on_lock_screen}
              onChange={(e) => onChange({ pause_on_lock_screen: e.target.checked })}
            />
          </label>

          <label className="toggle-row">
            <span>
              Launch on Windows Startup
              <small>Starts silently ready in the background</small>
            </span>
            <input
              type="checkbox"
              className="switch"
              checked={config.start_with_windows}
              onChange={(e) => onChange({ start_with_windows: e.target.checked })}
            />
          </label>

          <label className="toggle-row">
            <span>
              Start Minimized to System Tray
              <small>No window pop-up on login</small>
            </span>
            <input
              type="checkbox"
              className="switch"
              checked={config.start_minimized_to_tray}
              onChange={(e) => onChange({ start_minimized_to_tray: e.target.checked })}
            />
          </label>
        </div>
      </div>
    </section>
  );
}
