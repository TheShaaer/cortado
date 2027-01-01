import { Pause, Play, ShieldCheck, Sparkles, Zap } from "lucide-react";
import type { AppConfig, EngineSnapshot } from "../types";

interface Props {
  snapshot: EngineSnapshot;
  config: AppConfig;
  onTogglePause: () => void;
  onTestNudge: () => void;
}

function formatDuration(totalSecs: number): string {
  const mins = Math.floor(totalSecs / 60);
  const secs = totalSecs % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

export function StatusHero({ snapshot, config, onTogglePause, onTestNudge }: Props) {
  const phaseMeta: Record<
    EngineSnapshot["phase"],
    { label: string; tone: string; desc: string; pulse?: boolean }
  > = {
    dormant: {
      label: "Dormant",
      tone: "",
      desc: "Sleeping quietly in background — waiting for a selected trigger app to open.",
    },
    armed: {
      label: "Armed & Monitoring",
      tone: "emerald",
      desc: `Active for: ${snapshot.active_triggers.join(", ")}. Watching real OS idle time.`,
      pulse: true,
    },
    acting: {
      label: "Pulsing Safely",
      tone: "sky",
      desc: "Executing smooth movement / safe empty-space click (instant yield active).",
      pulse: true,
    },
    paused: {
      label: "Paused",
      tone: "amber",
      desc: "Manually paused. Press Resume or Ctrl+Alt+P anytime.",
    },
    locked: {
      label: "Screen Locked",
      tone: "amber",
      desc: "Desktop is locked or UAC is open — paused safely until you return.",
    },
    session_limit_reached: {
      label: "Safety Cap Reached",
      tone: "rose",
      desc: `Reached ${config.max_auto_session_mins}m without real input. Touch mouse/keyboard to reset.`,
    },
  };

  const meta = phaseMeta[snapshot.phase];
  const progressPct =
    snapshot.phase === "armed" || snapshot.phase === "acting"
      ? Math.min(100, Math.round((snapshot.idle_secs / Math.max(1, snapshot.next_action_at_secs)) * 100))
      : 0;

  return (
    <section className="card hero">
      <div className="hero-top">
        <div className="hero-status">
          <div className="hero-headline">
            <span className={`pill ${meta.tone}`}>
              <span className={`dot ${meta.pulse ? "pulse" : ""}`} />
              {meta.label}
            </span>
            <h2>
              {snapshot.phase === "armed"
                ? `Next pulse in ${formatDuration(snapshot.remaining_secs)}`
                : snapshot.phase === "dormant"
                  ? "Zero activity until a trigger app opens"
                  : meta.label}
            </h2>
          </div>
          <p className="card-sub">{meta.desc}</p>
        </div>

        <div className="hero-buttons">
          <button
            className={`btn ${snapshot.manual_paused ? "btn-primary" : "btn-amber"}`}
            onClick={onTogglePause}
          >
            {snapshot.manual_paused ? <Play size={15} /> : <Pause size={15} />}
            {snapshot.manual_paused ? "Resume" : "Pause"}
          </button>
          <button className="btn" onClick={onTestNudge} title="Run one safe action right now">
            <Sparkles size={15} />
            Test Nudge
          </button>
        </div>
      </div>

      <div className="progress-wrap">
        <div className="progress-meta">
          <span>
            Real OS Idle: <strong>{formatDuration(snapshot.idle_secs)}</strong>
          </span>
          <span>
            Pre-idle trigger: <strong>{formatDuration(snapshot.next_action_at_secs)}</strong> (Tracker
            timeout: {formatDuration(config.idle_threshold_secs)})
          </span>
        </div>
        <div className="progress-track">
          <div className="progress-fill" style={{ width: `${progressPct}%` }} />
        </div>
      </div>

      <div className="guard-strip">
        <span className={`pill ${snapshot.os_eco_qos_disabled ? "emerald" : ""}`}>
          <ShieldCheck size={13} />
          {snapshot.os_eco_qos_disabled ? "EcoQoS Throttling Disabled" : "Standard OS Thread"}
        </span>
        <span className={`pill ${snapshot.os_keep_awake_active ? "emerald" : ""}`}>
          <Zap size={13} />
          {snapshot.os_keep_awake_active ? "OS Sleep Prevention Active" : "OS Keep-Awake Standby"}
        </span>
        <span className="pill">Tray Protected (Close → Hide)</span>
        <span className="pill">Hotkey: Ctrl+Alt+P</span>
        <span className="pill">Nudges today: {snapshot.nudges_today}</span>
      </div>
    </section>
  );
}
