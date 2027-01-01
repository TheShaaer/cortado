import { Pause, Play, ShieldCheck, Sparkles, Zap } from "lucide-react";
import { getCopy } from "../i18n";
import type { EngineSnapshot, Language } from "../types";

interface Props {
  snapshot: EngineSnapshot;
  language: Language;
  onTogglePause: () => void;
  onTestNudge: () => void;
}

function fmtMMSS(totalSecs: number): string {
  const m = Math.floor(totalSecs / 60);
  const s = totalSecs % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function StatusHero({ snapshot, language, onTogglePause, onTestNudge }: Props) {
  const t = getCopy(language);
  const phaseInfo = t.phases[snapshot.phase];

  const tone =
    snapshot.phase === "armed"
      ? "emerald"
      : snapshot.phase === "acting"
        ? "sky"
        : snapshot.phase === "session_limit_reached"
          ? "rose"
          : snapshot.phase === "paused" ||
              snapshot.phase === "locked" ||
              snapshot.phase === "outside_work_hours"
            ? "amber"
            : "";

  const isLive = snapshot.phase === "armed" || snapshot.phase === "acting";
  const progress = isLive
    ? Math.min(1, snapshot.idle_secs / Math.max(1, snapshot.next_action_at_secs))
    : 0;

  const radius = 78;
  const circumference = 2 * Math.PI * radius;
  const dashOffset = circumference * (1 - progress);
  const ringStroke =
    snapshot.phase === "armed"
      ? "var(--emerald)"
      : snapshot.phase === "acting"
        ? "var(--sky)"
        : "var(--accent)";

  const profileLabel =
    snapshot.active_profile_label === "Global"
      ? t.overview.globalProfile
      : snapshot.active_profile_label;

  return (
    <div className="page-wrap">
      <div className="page-header">
        <div>
          <h1>{t.nav.overview}</h1>
          <p>{phaseInfo.desc}</p>
        </div>
        <span className={`pill ${tone}`}>
          <span className={`dot ${isLive ? "pulse" : ""}`} />
          {phaseInfo.label}
        </span>
      </div>

      <section className="card overview-hero">
        <div className="ring-wrap">
          <svg className="ring-svg" viewBox="0 0 186 186">
            <circle className="ring-bg" cx="93" cy="93" r={radius} />
            <circle
              className="ring-fg"
              cx="93"
              cy="93"
              r={radius}
              stroke={ringStroke}
              strokeDasharray={circumference}
              strokeDashoffset={dashOffset}
            />
          </svg>
          <div className="ring-center">
            <span className="ring-time tabular">
              {isLive ? fmtMMSS(snapshot.remaining_secs) : fmtMMSS(snapshot.idle_secs)}
            </span>
            <span className="ring-caption">
              {isLive ? t.overview.nextTrigger : t.overview.idleNow}
            </span>
          </div>
        </div>

        <div className="hero-details">
          <div>
            <h2>
              {snapshot.phase === "armed"
                ? `${phaseInfo.title} ${fmtMMSS(snapshot.remaining_secs)}`
                : phaseInfo.title}
            </h2>
            <p className="card-sub" style={{ marginTop: 4 }}>
              {snapshot.active_triggers.length > 0
                ? `${t.overview.activeApps}: ${snapshot.active_triggers.join(" • ")}`
                : t.overview.noActiveApps}
            </p>
          </div>

          <div className="hero-actions">
            <button
              className={`btn ${snapshot.manual_paused ? "btn-primary" : "btn-amber"}`}
              onClick={onTogglePause}
            >
              {snapshot.manual_paused ? <Play size={15} /> : <Pause size={15} />}
              {snapshot.manual_paused ? t.actions.resume : t.actions.pause}
            </button>
            <button className="btn" onClick={onTestNudge}>
              <Sparkles size={15} />
              {t.actions.testNudge}
            </button>
          </div>

          {snapshot.last_action_summary && (
            <div className="callout">
              <strong>{t.overview.lastAction}:</strong> {snapshot.last_action_summary}
            </div>
          )}
        </div>
      </section>

      <div className="metrics-grid">
        <div className="metric-card">
          <span className="metric-label">{t.overview.idleNow}</span>
          <span className="metric-value tabular">{fmtMMSS(snapshot.idle_secs)}</span>
        </div>
        <div className="metric-card">
          <span className="metric-label">{t.overview.trackerLimit}</span>
          <span className="metric-value tabular">{fmtMMSS(snapshot.active_threshold_secs)}</span>
        </div>
        <div className="metric-card">
          <span className="metric-label">{t.overview.activeProfile}</span>
          <span className="metric-value" style={{ fontSize: 15 }}>
            {profileLabel}
          </span>
        </div>
        <div className="metric-card">
          <span className="metric-label">{t.overview.nudgesToday}</span>
          <span className="metric-value tabular">{snapshot.nudges_today}</span>
        </div>
      </div>

      <section className="card">
        <div className="card-title-row">
          <div className="card-title">
            <ShieldCheck size={16} color="var(--emerald)" />
            {t.overview.osProtection}
          </div>
        </div>
        <div className="chip-row">
          <span className={`pill ${snapshot.os_eco_qos_disabled ? "emerald" : ""}`}>
            <ShieldCheck size={13} />
            {snapshot.os_eco_qos_disabled ? t.overview.ecoQosOn : t.overview.ecoQosOff}
          </span>
          <span className={`pill ${snapshot.os_keep_awake_active ? "emerald" : ""}`}>
            <Zap size={13} />
            {snapshot.os_keep_awake_active ? t.overview.keepAwakeOn : t.overview.keepAwakeOff}
          </span>
          <span className="pill">{t.overview.trayGuard}</span>
          <span className="pill">{t.overview.hotkeyGuard}</span>
        </div>
      </section>
    </div>
  );
}
