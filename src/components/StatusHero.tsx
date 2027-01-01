import {
  AlertTriangle,
  Battery,
  Eye,
  Pause,
  Play,
  Sparkles,
  Timer,
  Video,
} from "lucide-react";
import { getCopy } from "../i18n";
import type { DryRunResult, EngineSnapshot, Language } from "../types";
import { AppIcon } from "./AppIcon";

interface Props {
  snapshot: EngineSnapshot;
  meetingGuardEnabled: boolean;
  language: Language;
  dryRun: DryRunResult | null;
  onTogglePause: () => void;
  onTestNudge: () => void;
  onDryRun: () => void;
  onSetPresentation: (minutes: number) => void;
}

function fmtMMSS(totalSecs: number): string {
  const m = Math.floor(totalSecs / 60);
  const s = totalSecs % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function StatusHero({
  snapshot,
  meetingGuardEnabled,
  language,
  dryRun,
  onTogglePause,
  onTestNudge,
  onDryRun,
  onSetPresentation,
}: Props) {
  const t = getCopy(language);
  const phaseInfo = t.phases[snapshot.phase];

  const tone =
    snapshot.phase === "armed" || snapshot.phase === "presentation_override"
      ? "green"
      : snapshot.phase === "acting"
        ? "blue"
        : snapshot.phase === "session_limit_reached"
          ? "rose"
          : snapshot.phase === "dormant"
            ? ""
            : "amber";

  const isArmed = snapshot.phase === "armed" || snapshot.phase === "acting";
  const pct = isArmed
    ? Math.min(100, Math.round((snapshot.idle_secs / Math.max(1, snapshot.next_action_at_secs)) * 100))
    : 0;

  const profileText =
    snapshot.active_profile_label === "Global"
      ? t.overview.global
      : snapshot.active_profile_label;

  const maxNudges = Math.max(1, ...snapshot.weekly_stats.map((d) => d.nudges));

  return (
    <div className="view">
      <div className="view-head">
        <div>
          <h1>{t.nav.overview}</h1>
          <p>{phaseInfo.desc}</p>
        </div>
        <span className={`badge ${tone}`}>
          <span className="dot" />
          {phaseInfo.label}
        </span>
      </div>

      {/* Pre-cap warning & Meeting guard alerts */}
      {snapshot.pre_cap_warning_mins !== null && (
        <div className="notice amber">
          <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
            <AlertTriangle size={14} />
            {t.overview.preCapWarnPrefix} {snapshot.pre_cap_warning_mins} {t.overview.preCapWarnSuffix}
          </span>
        </div>
      )}

      {/* QA-01: Only claim clicks are suppressed when Meeting Guard is actually enabled */}
      {snapshot.meeting_detected && meetingGuardEnabled && (
        <div className="notice blue">
          <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
            <Video size={14} />
            {t.overview.meetingActive}
          </span>
        </div>
      )}

      {/* Compact Desktop Status Card */}
      <section className="panel">
        <div className="status-top">
          <div className="status-left">
            <div>
              <div className="status-time tabular">
                {snapshot.phase === "presentation_override"
                  ? fmtMMSS(snapshot.presentation_remaining_secs)
                  : isArmed
                    ? fmtMMSS(snapshot.remaining_secs)
                    : fmtMMSS(snapshot.idle_secs)}
              </div>
              <div style={{ fontSize: 11.5, color: "var(--text-muted)", marginTop: 2 }}>
                {isArmed
                  ? `${t.overview.nextIn} • ${t.overview.idleLabel} ${fmtMMSS(snapshot.idle_secs)} • ${t.overview.profile}: ${profileText}`
                  : `${t.overview.idleLabel} • ${t.overview.todayPulses}: ${snapshot.nudges_today} ${t.overview.nudgesUnit}`}
              </div>
            </div>
          </div>

          <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
            <button
              className={`btn ${snapshot.manual_paused ? "btn-primary" : ""}`}
              onClick={onTogglePause}
            >
              {snapshot.manual_paused ? <Play size={13} /> : <Pause size={13} />}
              {snapshot.manual_paused ? t.actions.resume : t.actions.pause}
            </button>
            <button className="btn" onClick={onDryRun}>
              <Eye size={13} />
              {t.actions.dryRun}
            </button>
            <button className="btn" onClick={onTestNudge}>
              <Sparkles size={13} />
              {t.actions.testNudge}
            </button>
          </div>
        </div>

        <div className="progress-line">
          <div className="progress-bar" style={{ width: `${pct}%` }} />
        </div>

        <div className="active-apps-strip">
          <span style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
            {t.overview.activeNow}:
          </span>
          {snapshot.active_trigger_items.length > 0 ? (
            snapshot.active_trigger_items.map((item) => (
              <span className="app-chip" key={item.process_name}>
                <AppIcon iconDataUrl={item.icon_data_url} name={item.name} size={20} />
                {item.name}
              </span>
            ))
          ) : (
            <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
              {t.overview.noActiveApps}
            </span>
          )}
        </div>

        {/* QA-11: Distinct green vs amber badge tone based on whether dryRun.would_click is true */}
        {dryRun && (
          <div className={`notice ${dryRun.would_click ? "" : "amber"}`} style={{ marginTop: 10 }}>
            <span dir="ltr">{dryRun.summary}</span>
            {dryRun.target_x !== null && dryRun.target_y !== null && (
              <span className={`badge ${dryRun.would_click ? "green" : "amber"} tabular`} dir="ltr">
                ({dryRun.target_x}, {dryRun.target_y}) • {dryRun.control_type}
              </span>
            )}
          </div>
        )}
      </section>

      {/* Quick Presentation Keep-Awake Override (Tier 2 #28) */}
      <section className="panel-tight">
        <div className="row-item" style={{ flexWrap: "wrap", gap: 10 }}>
          <div className="row-copy" style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <Timer size={15} color="var(--text-muted)" style={{ flexShrink: 0 }} />
            <div>
              <strong>{t.overview.presentationTitle}</strong>
              {snapshot.presentation_remaining_secs > 0 && (
                <span className="tabular">{fmtMMSS(snapshot.presentation_remaining_secs)}</span>
              )}
            </div>
          </div>
          <div className="seg-group">
            {[0, 30, 60, 120].map((mins) => {
              const isOn =
                (mins === 0 && snapshot.presentation_remaining_secs === 0) ||
                (mins > 0 &&
                  snapshot.presentation_remaining_secs > 0 &&
                  Math.ceil(snapshot.presentation_remaining_secs / 60) <= mins &&
                  Math.ceil(snapshot.presentation_remaining_secs / 60) >
                    (mins === 30 ? 0 : mins === 60 ? 30 : 60));
              return (
                <button
                  key={mins}
                  className={`seg-item ${isOn ? "active" : ""}`}
                  onClick={() => onSetPresentation(mins)}
                >
                  {mins === 0 ? t.overview.presentationOff : `${mins}${t.overview.minsUnit}`}
                </button>
              );
            })}
          </div>
        </div>
      </section>

      {/* Weekly Local Insights (Tier 2 #25) */}
      <section className="panel">
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <span className="section-label" style={{ marginBottom: 0 }}>
            {t.overview.weeklyTitle}
          </span>
          <span style={{ fontSize: 11.5, color: "var(--text-muted)" }} className="tabular">
            {t.overview.todayPulses}: {snapshot.nudges_today} {t.overview.nudgesUnit}
          </span>
        </div>

        <div className="chart-bars" dir="ltr">
          {snapshot.weekly_stats.map((day) => {
            const hPct = day.nudges > 0 ? Math.max(14, Math.round((day.nudges / maxNudges) * 100)) : 5;
            const shortDay = day.date.slice(5);
            return (
              <div
                className="chart-col"
                key={day.date}
                title={`${day.date}: ${day.nudges} ${t.overview.nudgesUnit}, ${day.armed_mins}${t.overview.minsUnit}`}
              >
                <div className="chart-bar-wrap">
                  <div
                    className={`chart-bar ${day.nudges === 0 ? "zero" : ""}`}
                    style={{ height: `${hPct}%` }}
                  />
                </div>
                <span className="chart-lbl tabular">{shortDay}</span>
              </div>
            );
          })}
        </div>
      </section>

      {/* Compact OS Reliability Strip */}
      <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
        <span className={`badge ${snapshot.os_eco_qos_disabled ? "green" : ""}`}>
          {t.overview.ecoQos}
        </span>
        <span className={`badge ${snapshot.os_keep_awake_active ? "green" : ""}`}>
          {t.overview.keepAwake}
        </span>
        {snapshot.battery_percent !== null && (
          <span className={`badge ${snapshot.on_battery ? "amber" : ""}`}>
            <Battery size={12} />
            {snapshot.battery_percent}%
          </span>
        )}
        <span className="badge">{t.overview.tray}</span>
        <span className="badge">Ctrl+Alt+P</span>
      </div>
    </div>
  );
}
