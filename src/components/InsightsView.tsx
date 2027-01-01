import { Copy, FileText, RotateCcw } from "lucide-react";
import { useState } from "react";
import { getCopy } from "../i18n";
import type { AnalyticsReport, Language, TriggerApp } from "../types";
import { AppIcon } from "./AppIcon";

interface Props {
  report: AnalyticsReport;
  rangeDays: number;
  language: Language;
  triggerApps: TriggerApp[];
  onRangeChange: (days: number) => void;
  onExportCsv: () => void;
  onExportMarkdown: () => void;
  onReset: () => void;
}

type InsightsTab = "summary" | "breakdown";

function fmtHoursMins(totalMins: number, lang: Language): string {
  const h = Math.floor(totalMins / 60);
  const m = totalMins % 60;
  if (h === 0) return lang === "ar" ? `${m}د` : `${m}m`;
  if (m === 0) return lang === "ar" ? `${h}س` : `${h}h`;
  return lang === "ar" ? `${h}س ${String(m).padStart(2, "0")}د` : `${h}h ${String(m).padStart(2, "0")}m`;
}

const PALETTE = ["#22C55E", "#C96428", "#3B82F6", "#A855F7", "#F59E0B", "#06B6D4"];

const MODE_COLORS: Record<string, string> = {
  auto_empty_space: "#22C55E",
  pinned_safe_spot: "#3B82F6",
  micro_scroll: "#A855F7",
  move_only: "#F59E0B",
  power_only: "#06B6D4",
};

export function InsightsView({
  report,
  rangeDays,
  language,
  triggerApps,
  onRangeChange,
  onExportCsv,
  onExportMarkdown,
  onReset,
}: Props) {
  const t = getCopy(language);
  const [subTab, setSubTab] = useState<InsightsTab>("summary");
  const [chartMetric, setChartMetric] = useState<"armed_mins" | "nudges">("armed_mins");
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);

  const series = report.daily;
  const maxVal = Math.max(
    1,
    ...series.map((d) => (chartMetric === "armed_mins" ? d.armed_mins : d.nudges)),
  );
  const midVal = Math.round(maxVal / 2);

  const hourly = report.hourly_totals.length === 24 ? report.hourly_totals : Array(24).fill(0);
  const maxHourly = Math.max(1, ...hourly);

  const modeLabel = (mode: string) => {
    const modes = t.safety.modes as Record<string, { title: string }>;
    return modes[mode]?.title ?? mode;
  };

  const iconForApp = (name: string) =>
    triggerApps.find((a) => a.name.toLowerCase() === name.toLowerCase())?.icon_data_url ?? null;

  // Build Donut Chart segments (Toggl Track / Basedash pattern: Apps if present, else Action Modes)
  const useAppsForDonut = report.app_breakdown.length > 0;
  const donutItems = useAppsForDonut
    ? report.app_breakdown.slice(0, 4).map((a, i) => ({
        key: a.name,
        label: a.name,
        valueText: `${a.share_pct}%`,
        pct: Math.max(1, a.share_pct),
        color: PALETTE[i % PALETTE.length],
      }))
    : report.mode_breakdown.slice(0, 4).map((m) => ({
        key: m.mode,
        label: modeLabel(m.mode),
        valueText: `${m.share_pct}%`,
        pct: Math.max(1, m.share_pct),
        color: MODE_COLORS[m.mode] || "#22C55E",
      }));

  const radius = 44;
  const circumference = 2 * Math.PI * radius;
  const totalPct = donutItems.reduce((acc, item) => acc + item.pct, 0) || 100;
  let cumulative = 0;
  const donutArcs = donutItems.map((item) => {
    const frac = item.pct / totalPct;
    const length = Math.max(2, frac * circumference - (donutItems.length > 1 ? 3 : 0));
    const offset = -cumulative * circumference;
    cumulative += frac;
    return { ...item, length, offset };
  });

  const hoveredDay = hoveredIdx !== null ? series[hoveredIdx] : null;
  const formatAxis = (val: number) =>
    chartMetric === "armed_mins" ? fmtHoursMins(val, language) : String(val);

  return (
    <div className="view view-compact">
      {/* Header */}
      <div className="view-head">
        <div>
          <h1>{t.insights.title}</h1>
          <p>{t.insights.subtitle}</p>
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <button type="button" className="btn btn-xs" onClick={onExportCsv} title={t.insights.exportCsv}>
            <Copy size={12} />
            {t.insights.exportCsv}
          </button>
          <button type="button" className="btn btn-xs" onClick={onExportMarkdown} title={t.insights.exportMd}>
            <FileText size={12} />
            {t.insights.exportMd}
          </button>
          <button type="button" className="btn btn-ghost btn-xs" onClick={onReset} title={t.insights.reset}>
            <RotateCcw size={12} />
          </button>
        </div>
      </div>

      {/* Underline Sub-Tabs + Compact Range Switcher on One Line (Zero Scroll!) */}
      <div className="underline-tabs-bar">
        <div className="underline-tabs-group" role="tablist">
          <button
            type="button"
            role="tab"
            aria-selected={subTab === "summary"}
            className={`underline-tab ${subTab === "summary" ? "active" : ""}`}
            onClick={() => setSubTab("summary")}
          >
            {t.insights.tabSummary}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={subTab === "breakdown"}
            className={`underline-tab ${subTab === "breakdown" ? "active" : ""}`}
            onClick={() => setSubTab("breakdown")}
          >
            {t.insights.tabBreakdown}
          </button>
        </div>

        <div className="seg-group" style={{ marginBottom: 6 }}>
          {[7, 14, 30].map((d) => (
            <button
              key={d}
              type="button"
              className={`seg-item ${rangeDays === d ? "active" : ""}`}
              onClick={() => onRangeChange(d)}
            >
              {d === 7 ? t.insights.days7 : d === 14 ? t.insights.days14 : t.insights.days30}
            </button>
          ))}
        </div>
      </div>

      {/* TAB 1: SUMMARY — Toggl Track Unified KPI Strip + 65/35 Bar & Donut Bento (Fits 100% with zero scroll) */}
      {subTab === "summary" && (
        <div className="reports-stack">
          {/* Unified 4-column metric bar (No clunky 4 separate boxes, zero wrapped units) */}
          <div className="kpi-strip">
            <div className="kpi-cell">
              <span className="kpi-label">{t.insights.kpiArmed}</span>
              <strong className="kpi-value tabular">
                {fmtHoursMins(report.total_armed_mins, language)}
              </strong>
              <span className="kpi-meta tabular">
                {t.insights.kpiAvg}: {fmtHoursMins(report.avg_daily_armed_mins, language)}
              </span>
            </div>

            <div className="kpi-cell">
              <span className="kpi-label">{t.insights.kpiPulses}</span>
              <strong className="kpi-value tabular">{report.total_nudges}</strong>
              <span className="kpi-meta tabular">
                {report.total_clicks} {t.insights.clicksUnit}
              </span>
            </div>

            <div className="kpi-cell">
              <span className="kpi-label">{t.insights.kpiYields}</span>
              <strong className="kpi-value tabular">{report.total_yields}</strong>
              <span className="kpi-meta tabular">
                {t.insights.kpiPeak}:{" "}
                {report.peak_hour !== null ? `${String(report.peak_hour).padStart(2, "0")}:00` : "—"}
              </span>
            </div>

            <div className="kpi-cell">
              <span className="kpi-label">{t.insights.kpiStreak}</span>
              <strong className="kpi-value tabular">
                {report.current_streak_days} {t.insights.daysUnit}
              </strong>
              <span className="kpi-meta kpi-meta-clip" title={report.top_app ?? ""}>
                {t.insights.kpiTopApp}: <bdi>{report.top_app ?? "—"}</bdi>
              </span>
            </div>
          </div>

          {/* Toggl Track 65% / 35% Bento: Rounded Daily Bar Chart + Donut Ring */}
          <div className="reports-bento">
            <section className="panel reports-chart-card">
              <div className="card-head-row">
                <div>
                  <span className="card-title">{t.insights.dailyChartTitle}</span>
                  <span className="card-hover-readout tabular">
                    {hoveredDay
                      ? `${hoveredDay.date.slice(5)} • ${fmtHoursMins(hoveredDay.armed_mins, language)} • ${hoveredDay.nudges} ${t.insights.pulsesUnit}`
                      : ""}
                  </span>
                </div>
                <div className="seg-group">
                  <button
                    type="button"
                    className={`seg-item ${chartMetric === "armed_mins" ? "active" : ""}`}
                    onClick={() => setChartMetric("armed_mins")}
                  >
                    {t.insights.metricMins}
                  </button>
                  <button
                    type="button"
                    className={`seg-item ${chartMetric === "nudges" ? "active" : ""}`}
                    onClick={() => setChartMetric("nudges")}
                  >
                    {t.insights.metricPulses}
                  </button>
                </div>
              </div>

              <div className="bar-chart-shell" dir="ltr">
                <div className="bar-y-axis tabular">
                  <span dir={language === "ar" ? "rtl" : "ltr"}>{formatAxis(maxVal)}</span>
                  <span dir={language === "ar" ? "rtl" : "ltr"}>{formatAxis(midVal)}</span>
                  <span>0</span>
                </div>
                <div className="bar-plot-area">
                  <div className="bar-gridlines">
                    <span />
                    <span />
                    <span />
                  </div>
                  <div
                    className="bar-columns"
                    style={{ gridTemplateColumns: `repeat(${Math.max(1, series.length)}, minmax(0, 1fr))` }}
                  >
                    {series.map((d, idx) => {
                      const val = chartMetric === "armed_mins" ? d.armed_mins : d.nudges;
                      const pct = val > 0 ? Math.max(8, Math.round((val / maxVal) * 100)) : 3;
                      const showLabel =
                        series.length <= 7 ||
                        idx === 0 ||
                        idx === series.length - 1 ||
                        idx % Math.ceil(series.length / 6) === 0;
                      return (
                        <div
                          key={d.date}
                          className={`bar-col ${hoveredIdx === idx ? "hovered" : ""}`}
                          onMouseEnter={() => setHoveredIdx(idx)}
                          onMouseLeave={() => setHoveredIdx(null)}
                        >
                          <div className="bar-track">
                            <div
                              className={`bar-pill ${val === 0 ? "zero" : ""}`}
                              style={{ height: `${pct}%` }}
                            />
                          </div>
                          <span className="bar-x-lbl tabular">{showLabel ? d.date.slice(5) : ""}</span>
                        </div>
                      );
                    })}
                  </div>
                </div>
              </div>
            </section>

            {/* Donut Distribution Card (Toggl Track & Basedash craft) */}
            <section className="panel reports-donut-card">
              <div className="card-head-row" style={{ marginBottom: 6 }}>
                <span className="card-title">
                  {useAppsForDonut ? t.insights.donutTitle : t.insights.donutModesTitle}
                </span>
              </div>

              <div className="donut-wrap">
                <svg viewBox="0 0 120 120" className="donut-svg">
                  <circle
                    cx="60"
                    cy="60"
                    r={radius}
                    fill="none"
                    stroke="var(--border)"
                    strokeWidth="12"
                  />
                  {donutArcs.map((arc) => (
                    <circle
                      key={arc.key}
                      cx="60"
                      cy="60"
                      r={radius}
                      fill="none"
                      stroke={arc.color}
                      strokeWidth="12"
                      strokeDasharray={`${arc.length} ${circumference}`}
                      strokeDashoffset={arc.offset}
                      strokeLinecap="butt"
                      transform="rotate(-90 60 60)"
                    />
                  ))}
                </svg>
                <div className="donut-center">
                  <strong className="tabular">
                    {useAppsForDonut
                      ? fmtHoursMins(report.total_armed_mins, language)
                      : report.total_nudges}
                  </strong>
                  <span>{useAppsForDonut ? t.insights.kpiArmed : t.insights.kpiPulses}</span>
                </div>
              </div>

              <div className="donut-legend">
                {donutItems.length === 0 ? (
                  <span style={{ fontSize: 11.5, color: "var(--text-muted)", textAlign: "center" }}>
                    {t.insights.modesEmpty}
                  </span>
                ) : (
                  donutItems.slice(0, 3).map((item) => (
                    <div key={item.key} className="donut-legend-row">
                      <span className="donut-legend-name">
                        <span className="dot" style={{ backgroundColor: item.color }} />
                        <bdi className="ellipsis">{item.label}</bdi>
                      </span>
                      <span className="tabular" style={{ color: "var(--text-muted)", flexShrink: 0 }}>
                        {item.valueText}
                      </span>
                    </div>
                  ))
                )}
              </div>
            </section>
          </div>

          {/* Compact Top Apps Strip (No scroll) */}
          <section className="panel" style={{ padding: "11px 14px" }}>
            <div className="card-head-row" style={{ marginBottom: 8 }}>
              <span className="card-title">{t.insights.appsTitle}</span>
              {report.app_breakdown.length > 0 && (
                <button
                  type="button"
                  className="link-btn"
                  onClick={() => setSubTab("breakdown")}
                >
                  {t.insights.tabBreakdown}
                </button>
              )}
            </div>
            {report.app_breakdown.length === 0 ? (
              <div style={{ fontSize: 12, color: "var(--text-muted)", padding: "6px 0" }}>
                {t.insights.appsEmpty}
              </div>
            ) : (
              <div className="compact-app-rows">
                {report.app_breakdown.slice(0, 3).map((item, idx) => (
                  <div key={item.name} className="compact-app-row">
                    <span className="compact-app-name">
                      <AppIcon iconDataUrl={iconForApp(item.name)} name={item.name} size={20} />
                      <bdi className="ellipsis">{item.name}</bdi>
                    </span>
                    <div className="mini-bar-track" style={{ flex: 1 }}>
                      <div
                        className="mini-bar-fill"
                        style={{
                          width: `${Math.max(4, item.share_pct)}%`,
                          backgroundColor: PALETTE[idx % PALETTE.length],
                        }}
                      />
                    </div>
                    <span className="tabular compact-app-val">
                      {fmtHoursMins(item.armed_mins, language)} • {item.share_pct}%
                    </span>
                  </div>
                ))}
              </div>
            )}
          </section>
        </div>
      )}

      {/* TAB 2: BREAKDOWN & 24-HOUR DISTRIBUTION (Fits 100% in 640px with zero scroll) */}
      {subTab === "breakdown" && (
        <div className="reports-stack">
          <section className="panel" style={{ padding: "13px 15px" }}>
            <div className="card-head-row" style={{ marginBottom: 6 }}>
              <span className="card-title">{t.insights.hourlyTitle}</span>
              {report.peak_hour !== null && (
                <span className="badge green tabular">
                  {t.insights.kpiPeak}: {String(report.peak_hour).padStart(2, "0")}:00
                </span>
              )}
            </div>
            <div className="hourly-bars" dir="ltr">
              {hourly.map((cnt, hr) => {
                const pct = cnt > 0 ? Math.max(12, Math.round((cnt / maxHourly) * 100)) : 5;
                const isPeak = report.peak_hour === hr && cnt > 0;
                return (
                  <div
                    className="hourly-col"
                    key={hr}
                    title={`${String(hr).padStart(2, "0")}:00 — ${cnt} ${t.insights.pulsesUnit}`}
                  >
                    <div className="hourly-bar-wrap">
                      <div
                        className={`hourly-bar ${cnt === 0 ? "zero" : ""} ${isPeak ? "peak" : ""}`}
                        style={{ height: `${pct}%` }}
                      />
                    </div>
                    <span className="hourly-lbl tabular">
                      {hr % 4 === 0 ? String(hr).padStart(2, "0") : ""}
                    </span>
                  </div>
                );
              })}
            </div>
          </section>

          <div className="insights-split">
            <section className="panel" style={{ padding: "13px 15px" }}>
              <div className="card-head-row" style={{ marginBottom: 10 }}>
                <span className="card-title">{t.insights.appsTitle}</span>
              </div>
              {report.app_breakdown.length === 0 ? (
                <div className="empty-box" style={{ padding: 14 }}>
                  {t.insights.appsEmpty}
                </div>
              ) : (
                <div style={{ display: "flex", flexDirection: "column", gap: 9 }}>
                  {report.app_breakdown.slice(0, 5).map((item, idx) => (
                    <div key={item.name} style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                        <span style={{ display: "inline-flex", alignItems: "center", gap: 7, fontSize: 12.5, fontWeight: 500, minWidth: 0 }}>
                          <AppIcon iconDataUrl={iconForApp(item.name)} name={item.name} size={20} />
                          <bdi className="ellipsis">{item.name}</bdi>
                        </span>
                        <span className="tabular" style={{ fontSize: 11.5, color: "var(--text-muted)", flexShrink: 0 }}>
                          {fmtHoursMins(item.armed_mins, language)} ({item.share_pct}%)
                        </span>
                      </div>
                      <div className="mini-bar-track">
                        <div
                          className="mini-bar-fill"
                          style={{
                            width: `${Math.max(4, item.share_pct)}%`,
                            backgroundColor: PALETTE[idx % PALETTE.length],
                          }}
                        />
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </section>

            <section className="panel" style={{ padding: "13px 15px" }}>
              <div className="card-head-row" style={{ marginBottom: 10 }}>
                <span className="card-title">{t.insights.modesTitle}</span>
              </div>
              {report.mode_breakdown.length === 0 ? (
                <div className="empty-box" style={{ padding: 14 }}>
                  {t.insights.modesEmpty}
                </div>
              ) : (
                <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                  <div className="stacked-bar">
                    {report.mode_breakdown.map((m) => (
                      <div
                        key={m.mode}
                        style={{
                          width: `${Math.max(4, m.share_pct)}%`,
                          backgroundColor: MODE_COLORS[m.mode] || "#22C55E",
                        }}
                        title={`${modeLabel(m.mode)}: ${m.count} (${m.share_pct}%)`}
                      />
                    ))}
                  </div>
                  <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                    {report.mode_breakdown.map((m) => (
                      <div
                        key={m.mode}
                        style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: 12 }}
                      >
                        <span style={{ display: "inline-flex", alignItems: "center", gap: 7 }}>
                          <span
                            className="dot"
                            style={{ backgroundColor: MODE_COLORS[m.mode] || "#22C55E" }}
                          />
                          {modeLabel(m.mode)}
                        </span>
                        <span className="tabular" style={{ color: "var(--text-muted)" }}>
                          {m.count} ({m.share_pct}%)
                        </span>
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </section>
          </div>
        </div>
      )}
    </div>
  );
}
