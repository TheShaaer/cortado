import { Plus, Trash2 } from "lucide-react";
import { getCopy } from "../i18n";
import type { BreakWindow, Language, WorkSchedule } from "../types";

interface Props {
  schedule: WorkSchedule;
  language: Language;
  onChange: (next: WorkSchedule) => void;
}

function toTime(hour: number, minute: number): string {
  return `${String(hour).padStart(2, "0")}:${String(minute).padStart(2, "0")}`;
}

function parseTime(val: string): [number, number] {
  const [hStr, mStr] = val.split(":");
  return [
    Math.max(0, Math.min(23, Number(hStr) || 0)),
    Math.max(0, Math.min(59, Number(mStr) || 0)),
  ];
}

export function WorkScheduleView({ schedule, language, onChange }: Props) {
  const t = getCopy(language);
  const dayOrder = language === "ar" ? [6, 0, 1, 2, 3, 4, 5] : [0, 1, 2, 3, 4, 5, 6];
  const breaks = schedule.breaks ?? [];

  const toggleDay = (idx: number) => {
    const nextDays = [...schedule.days];
    nextDays[idx] = !nextDays[idx];
    onChange({ ...schedule, days: nextDays });
  };

  const applyPreset = (preset: "sun_thu" | "mon_fri" | "all") => {
    const days =
      preset === "sun_thu"
        ? [true, true, true, true, false, false, true]
        : preset === "mon_fri"
          ? [true, true, true, true, true, false, false]
          : [true, true, true, true, true, true, true];
    onChange({ ...schedule, enabled: true, days });
  };

  const addBreak = () => {
    const nextBreak: BreakWindow = {
      id: `brk-${Date.now()}`,
      label: t.schedule.breakDefaultLabel,
      start_hour: 13,
      start_minute: 0,
      end_hour: 14,
      end_minute: 0,
    };
    onChange({ ...schedule, enabled: true, breaks: [...breaks, nextBreak] });
  };

  const updateBreak = (id: string, patch: Partial<BreakWindow>) => {
    onChange({
      ...schedule,
      breaks: breaks.map((b) => (b.id === id ? { ...b, ...patch } : b)),
    });
  };

  const removeBreak = (id: string) => {
    onChange({ ...schedule, breaks: breaks.filter((b) => b.id !== id) });
  };

  const isOvernight =
    schedule.start_hour * 60 + schedule.start_minute >
    schedule.end_hour * 60 + schedule.end_minute;

  return (
    <div className="view">
      <div className="view-head">
        <div>
          <h1>{t.schedule.title}</h1>
          <p>{t.schedule.subtitle}</p>
        </div>
      </div>

      <section className="panel-tight">
        <div className="row-item">
          <div className="row-copy">
            <strong>{t.schedule.enableLabel}</strong>
            <span>{t.schedule.enableDesc}</span>
          </div>
          <input
            type="checkbox"
            className="switch"
            checked={schedule.enabled}
            onChange={(e) => onChange({ ...schedule, enabled: e.target.checked })}
          />
        </div>

        <div className="row-item" style={{ flexDirection: "column", alignItems: "stretch", gap: 10 }}>
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: 8 }}>
            <span style={{ fontSize: 12.5, fontWeight: 500 }}>{t.schedule.daysLabel}</span>
            <div className="chip-picker">
              <button className="chip-opt" onClick={() => applyPreset("sun_thu")}>
                {t.schedule.presetSunThu}
              </button>
              <button className="chip-opt" onClick={() => applyPreset("mon_fri")}>
                {t.schedule.presetMonFri}
              </button>
              <button className="chip-opt" onClick={() => applyPreset("all")}>
                {t.schedule.presetAll}
              </button>
            </div>
          </div>

          <div className="day-row" style={{ opacity: schedule.enabled ? 1 : 0.5 }}>
            {dayOrder.map((idx) => (
              <button
                key={idx}
                type="button"
                className={`day-btn ${schedule.days[idx] ? "on" : ""}`}
                onClick={() => toggleDay(idx)}
              >
                {t.schedule.daysShort[idx]}
              </button>
            ))}
          </div>
        </div>

        <div className="row-item" style={{ opacity: schedule.enabled ? 1 : 0.5, flexWrap: "wrap", gap: 10 }}>
          <div className="row-copy">
            <strong>{t.schedule.hoursLabel}</strong>
            {isOvernight && schedule.enabled && <span>{t.schedule.overnightHint}</span>}
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
            <span style={{ fontSize: 12, color: "var(--text-muted)" }}>{t.schedule.from}</span>
            <input
              type="time"
              className="input time-input tabular"
              value={toTime(schedule.start_hour, schedule.start_minute)}
              onChange={(e) => {
                const [h, m] = parseTime(e.target.value);
                onChange({ ...schedule, start_hour: h, start_minute: m });
              }}
            />
            <span style={{ fontSize: 12, color: "var(--text-muted)" }}>{t.schedule.to}</span>
            <input
              type="time"
              className="input time-input tabular"
              value={toTime(schedule.end_hour, schedule.end_minute)}
              onChange={(e) => {
                const [h, m] = parseTime(e.target.value);
                onChange({ ...schedule, end_hour: h, end_minute: m });
              }}
            />
          </div>
        </div>
      </section>

      {/* Tier 2 #17: Blackout Breaks inside Work Hours */}
      <section className="panel-tight">
        <div className="row-item">
          <div className="row-copy">
            <strong>{t.schedule.breaksTitle}</strong>
            <span>{t.schedule.breaksSubtitle}</span>
          </div>
          <button className="btn btn-xs" onClick={addBreak}>
            <Plus size={12} />
            {t.actions.addBreak}
          </button>
        </div>

        {breaks.length === 0 ? (
          <div className="empty-box" style={{ padding: 16 }}>
            {t.schedule.noBreaks}
          </div>
        ) : (
          breaks.map((brk) => (
            <div className="row-item" key={brk.id} style={{ flexWrap: "wrap", gap: 8 }}>
              <input
                className="input"
                style={{ width: 150 }}
                value={brk.label}
                onChange={(e) => updateBreak(brk.id, { label: e.target.value })}
              />
              <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                <input
                  type="time"
                  className="input time-input tabular"
                  value={toTime(brk.start_hour, brk.start_minute)}
                  onChange={(e) => {
                    const [h, m] = parseTime(e.target.value);
                    updateBreak(brk.id, { start_hour: h, start_minute: m });
                  }}
                />
                <span style={{ color: "var(--text-muted)" }}>—</span>
                <input
                  type="time"
                  className="input time-input tabular"
                  value={toTime(brk.end_hour, brk.end_minute)}
                  onChange={(e) => {
                    const [h, m] = parseTime(e.target.value);
                    updateBreak(brk.id, { end_hour: h, end_minute: m });
                  }}
                />
                <button className="btn btn-ghost btn-xs" onClick={() => removeBreak(brk.id)}>
                  <Trash2 size={13} />
                </button>
              </div>
            </div>
          ))
        )}
      </section>
    </div>
  );
}
