import { BarChart3, Clock, Copy, FileText, Flame, Hand, MousePointerClick, RotateCcw } from "lucide-react";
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

function fmtHoursMins(totalMins: number, lang: Language): string {
  const h = Math.floor(totalMins / 60);
  const m = totalMins % 60;
  if (h === 0) return lang === "ar" ? `${m} د` : `${m}m`;
  return lang === "ar" ? `${h} س ${String(m).padStart(2, "0")} د` : `${h}h ${String(m).padStart(2, "0")}m`;
}

const MODE_COLORS: Record<string, string> = {
  auto_empty_space: "#10B981",
  pinned_safe_spot: "#3B82F6",
  micro_scroll: "#8B5CF6",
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
  const [chartMetric, setChartMetric] = useState<"armed_mins" | "nudges">("armed_mins");
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);

  const series = report.daily;
  const maxVal = Math.max(
    1,
    ...series.map((d) => (chartMetric === "armed_mins" ? d.armed_mins : d.nudges)),
  );

  // Build smooth SVG polyline + area points
  const chartW = 600;
  const chartH = 132;
  const padX = 16;
  const padY = 14;
  const innerW = chartW - padX * 2;
  const innerH = chartH - padY * 2;

  const points = series.map((d, idx) => {
    const val = chartMetric === "armed_mins" ? d.armed_mins : d.nudges;
    const x =
      series.length > 1 ? padX + (idx / (series.length - 1)) * innerW : padX + innerW / 2;
    const y = padY + innerH - (val / maxVal) * innerH;
    return { x, y, val, d };
  });

  const linePath = points
    .map((p, i) => `${i === 0 ? "M" : "L"} ${p.x.toFixed(1)} ${p.y.toFixed(1)}`)
    .join(" ");
  const areaPath =
    points.length > 0
      ? `${linePath} L ${points[points.length - 1].x.toFixed(1)} ${(padY + innerH).toFixed(1)} L ${points[0].x.toFixed(1)} ${(padY + innerH).toFixed(1)} Z`
      : "";

  const hourly = report.hourly_totals.length === 24 ? report.hourly_totals : Array(24).fill(0);
  const maxHourly = Math.max(1, ...hourly);

  const modeLabel = (mode: string) => {
    const modes = t.safety.modes as Record<string, { title: string }>;
    return modes[mode]?.title ?? mode;
  };

  const iconForApp = (name: string) =>
    triggerApps.find((a) => a.name.toLowerCase() === name.toLowerCase())?.icon_data_url ?? null;

  const hovered = hoveredIdx !== null ? points[hoveredIdx] : null;

  return (
    <div className="view">
      <div className="view-head">
        <div>
          <h1>{t.insights.title}</h1>
          <p>{t.insights.subtitle}</p>
        </div>

        <div className="seg-group">
          {[7, 14, 30].map((d) => (
            <button
              key={d}
              className={`seg-item ${rangeDays === d ? "active" : ""}`}
              onClick={() => onRangeChange(d)}
            >
              {d === 7 ? t.insights.days7 : d === 14 ? t.insights.days14 : t.insights.days30}
            </button>
          ))}
        </div>
      </div>

      {/* 4 Crisp KPI Stat Cards */}
      <div className="kpi-grid">
        <div className="kpi-card">
          <span className="kpi-head">
            <Clock size={13} />
            {t.insights.kpiArmed}
          </span>
          <strong className="kpi-num tabular">
            {fmtHoursMins(report.total_armed_mins, language)}
          </strong>
          <span className="kpi-sub tabular">
            {t.insights.kpiAvg}: {fmtHoursMins(report.avg_daily_armed_mins, language)}
          </span>
        </div>

        <div className="kpi-card">
          <span className="kpi-head">
            <MousePointerClick size={13} />
            {t.insights.kpiPulses}
          </span>
          <strong className="kpi-num tabular">{report.total_nudges}</strong>
          <span className="kpi-sub tabular">
            {report.total_clicks} {t.insights.clicksUnit}
          </span>
        </div>

        <div className="kpi-card">
          <span className="kpi-head">
            <Hand size={13} />
            {t.insights.kpiYields}
          </span>
          <strong className="kpi-num tabular">{report.total_yields}</strong>
          <span className="kpi-sub tabular">
            {t.insights.kpiPeak}:{" "}
            {report.peak_hour !== null ? `${String(report.peak_hour).padStart(2, "0")}:00` : "—"}
          </span>
        </div>

        <div className="kpi-card">
          <span className="kpi-head">
            <Flame size={13} />
            {t.insights.kpiStreak}
          </span>
          <strong className="kpi-num tabular">
            {report.current_streak_days} {t.insights.daysUnit}
          </strong>
          <span className="kpi-sub" style={{ whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
            {t.insights.kpiTopApp}: {report.top_app ?? "—"}
          </span>
        </div>
      </div>

      {/* Smooth SVG Area + Points Trend Chart */}
      <section className="panel">
        <div
          style={{
            display: "flex",
            justifyContent: "space-between",
            alignItems: "center",
            flexWrap: "wrap",
            gap: 8,
            marginBottom: 10,
          }}
        >
          <div>
            <span className="section-label" style={{ marginBottom: 0 }}>
              {t.insights.dailyChartTitle}
            </span>
            {hovered && (
              <div style={{ fontSize: 11.5, color: "var(--green-text)", marginTop: 2 }} className="tabular">
                {hovered.d.date}: {fmtHoursMins(hovered.d.armed_mins, language)} • {hovered.d.nudges}{" "}
                {t.insights.pulsesUnit}
              </div>
            )}
          </div>
          <div className="seg-group">
            <button
              className={`seg-item ${chartMetric === "armed_mins" ? "active" : ""}`}
              onClick={() => setChartMetric("armed_mins")}
            >
              {t.insights.metricMins}
            </button>
            <button
              className={`seg-item ${chartMetric === "nudges" ? "active" : ""}`}
              onClick={() => setChartMetric("nudges")}
            >
              {t.insights.metricPulses}
            </button>
          </div>
        </div>

        <div className="svg-chart-wrap" dir="ltr">
          <svg viewBox={`0 0 ${chartW} ${chartH}`} className="trend-svg">
            <defs>
              <linearGradient id="cortadoAreaGrad" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor="#10B981" stopOpacity="0.28" />
                <stop offset="100%" stopColor="#10B981" stopOpacity="0.01" />
              </linearGradient>
            </defs>
            {[0, 0.5, 1].map((frac) => {
              const gy = padY + innerH * frac;
              return (
                <line
                  key={frac}
                  x1={padX}
                  x2={chartW - padX}
                  y1={gy}
                  y2={gy}
                  stroke="var(--border)"
                  strokeDasharray="3 3"
                />
              );
            })}
            {areaPath && <path d={areaPath} fill="url(#cortadoAreaGrad)" />}
            {linePath && (
              <path
                d={linePath}
                fill="none"
                stroke="#10B981"
                strokeWidth="2.2"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            )}
            {points.map((p, idx) => (
              <g
                key={p.d.date}
                onMouseEnter={() => setHoveredIdx(idx)}
                onMouseLeave={() => setHoveredIdx(null)}
                style={{ cursor: "pointer" }}
              >
                <circle cx={p.x} cy={p.y} r="9" fill="transparent" />
                <circle
                  cx={p.x}
                  cy={p.y}
                  r={hoveredIdx === idx ? 4.5 : 2.8}
                  fill={p.val > 0 ? "#10B981" : "var(--border-strong)"}
                />
              </g>
            ))}
          </svg>
          <div className="trend-axis tabular">
            <span>{series[0]?.date.slice(5) ?? ""}</span>
            <span>{series[Math.floor(series.length / 2)]?.date.slice(5) ?? ""}</span>
            <span>{series[series.length - 1]?.date.slice(5) ?? ""}</span>
          </div>
        </div>
      </section>

      {/* Two-Column Breakdown: Per-App Time + Action Mode Mix */}
      <div className="insights-split">
        <section className="panel">
          <div className="section-label">{t.insights.appsTitle}</div>
          {report.app_breakdown.length === 0 ? (
            <div className="empty-box" style={{ padding: 14 }}>
              {t.insights.appsEmpty}
            </div>
          ) : (
            <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
              {report.app_breakdown.slice(0, 6).map((item) => (
                <div key={item.name} style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                    <span style={{ display: "inline-flex", alignItems: "center", gap: 7, fontSize: 12.5, fontWeight: 500, minWidth: 0 }}>
                      <AppIcon iconDataUrl={iconForApp(item.name)} name={item.name} size={22} />
                      <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                        {item.name}
                      </span>
                    </span>
                    <span className="tabular" style={{ fontSize: 11.5, color: "var(--text-muted)", flexShrink: 0 }}>
                      {fmtHoursMins(item.armed_mins, language)} ({item.share_pct}%)
                    </span>
                  </div>
                  <div className="mini-bar-track">
                    <div className="mini-bar-fill" style={{ width: `${Math.max(4, item.share_pct)}%` }} />
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>

        <section className="panel">
          <div className="section-label">{t.insights.modesTitle}</div>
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
                      backgroundColor: MODE_COLORS[m.mode] || "#10B981",
                    }}
                    title={`${modeLabel(m.mode)}: ${m.count} (${m.share_pct}%)`}
                  />
                ))}
              </div>
              <div style={{ display: "flex", flexDirection: "column", gap: 7 }}>
                {report.mode_breakdown.map((m) => (
                  <div
                    key={m.mode}
                    style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: 12 }}
                  >
                    <span style={{ display: "inline-flex", alignItems: "center", gap: 7 }}>
                      <span
                        className="dot"
                        style={{ backgroundColor: MODE_COLORS[m.mode] || "#10B981" }}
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

      {/* 24-Hour Activity Distribution */}
      <section className="panel">
        <div className="section-label" style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <BarChart3 size={13} />
          {t.insights.hourlyTitle}
        </div>
        <div className="hourly-bars" dir="ltr">
          {hourly.map((cnt, hr) => {
            const pct = cnt > 0 ? Math.max(12, Math.round((cnt / maxHourly) * 100)) : 5;
            return (
              <div
                className="hourly-col"
                key={hr}
                title={`${String(hr).padStart(2, "0")}:00 — ${cnt} ${t.insights.pulsesUnit}`}
              >
                <div className="hourly-bar-wrap">
                  <div
                    className={`hourly-bar ${cnt === 0 ? "zero" : ""}`}
                    style={{ height: `${pct}%` }}
                  />
                </div>
                <span className="hourly-lbl tabular">{hr % 4 === 0 ? String(hr).padStart(2, "0") : ""}</span>
              </div>
            );
          })}
        </div>
      </section>

      {/* Export & Reset Bar */}
      <section className="panel-tight">
        <div className="row-item" style={{ flexWrap: "wrap", gap: 8 }}>
          <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
            <button className="btn btn-xs" onClick={onExportCsv}>
              <Copy size={12} />
              {t.insights.exportCsv}
            </button>
            <button className="btn btn-xs" onClick={onExportMarkdown}>
              <FileText size={12} />
              {t.insights.exportMd}
            </button>
          </div>
          <button className="btn btn-ghost btn-xs" onClick={onReset}>
            <RotateCcw size={12} />
            {t.insights.reset}
          </button>
        </div>
      </section>
    </div>
  );
}
