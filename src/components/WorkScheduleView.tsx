import { CalendarClock } from "lucide-react";
import { getCopy } from "../i18n";
import type { Language, WorkSchedule } from "../types";

interface Props {
  schedule: WorkSchedule;
  language: Language;
  onChange: (next: WorkSchedule) => void;
}

function toTimeInput(hour: number, minute: number): string {
  return `${String(hour).padStart(2, "0")}:${String(minute).padStart(2, "0")}`;
}

export function WorkScheduleView({ schedule, language, onChange }: Props) {
  const t = getCopy(language);
  // Display Sunday first in Arabic (index 6 -> Sun, 0 -> Mon, ... 5 -> Sat), Monday first in English
  const dayOrder = language === "ar" ? [6, 0, 1, 2, 3, 4, 5] : [0, 1, 2, 3, 4, 5, 6];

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

  const handleTime = (which: "start" | "end", value: string) => {
    const [hStr, mStr] = value.split(":");
    const h = Math.max(0, Math.min(23, Number(hStr) || 0));
    const m = Math.max(0, Math.min(59, Number(mStr) || 0));
    if (which === "start") {
      onChange({ ...schedule, start_hour: h, start_minute: m });
    } else {
      onChange({ ...schedule, end_hour: h, end_minute: m });
    }
  };

  const startTotal = schedule.start_hour * 60 + schedule.start_minute;
  const endTotal = schedule.end_hour * 60 + schedule.end_minute;
  const isOvernight = startTotal > endTotal;

  return (
    <div className="page-wrap">
      <div className="page-header">
        <div>
          <h1>{t.schedule.title}</h1>
          <p>{t.schedule.subtitle}</p>
        </div>
      </div>

      <section className="card field-stack">
        <div className="settings-group">
          <div className="setting-row">
            <div className="setting-copy">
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
        </div>

        <div className="field">
          <span className="field-label">{t.schedule.presets}</span>
          <div className="preset-row">
            <button className="btn btn-sm" onClick={() => applyPreset("sun_thu")}>
              {t.schedule.presetSunThu}
            </button>
            <button className="btn btn-sm" onClick={() => applyPreset("mon_fri")}>
              {t.schedule.presetMonFri}
            </button>
            <button className="btn btn-sm" onClick={() => applyPreset("all")}>
              {t.schedule.presetAllDays}
            </button>
          </div>
        </div>

        <div className="field" style={{ opacity: schedule.enabled ? 1 : 0.55 }}>
          <span className="field-label">{t.schedule.activeDays}</span>
          <div className="day-pills">
            {dayOrder.map((dayIdx) => (
              <button
                key={dayIdx}
                type="button"
                className={`day-pill ${schedule.days[dayIdx] ? "on" : ""}`}
                onClick={() => toggleDay(dayIdx)}
              >
                {t.schedule.daysShort[dayIdx]}
              </button>
            ))}
          </div>
        </div>

        <div className="field" style={{ opacity: schedule.enabled ? 1 : 0.55 }}>
          <span className="field-label">
            <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
              <CalendarClock size={15} color="var(--accent)" />
              {t.schedule.hoursRange}
            </span>
          </span>
          <div className="time-grid">
            <div className="field">
              <span className="card-sub">{t.schedule.from}</span>
              <input
                type="time"
                className="input tabular"
                value={toTimeInput(schedule.start_hour, schedule.start_minute)}
                onChange={(e) => handleTime("start", e.target.value)}
              />
            </div>
            <div className="field">
              <span className="card-sub">{t.schedule.to}</span>
              <input
                type="time"
                className="input tabular"
                value={toTimeInput(schedule.end_hour, schedule.end_minute)}
                onChange={(e) => handleTime("end", e.target.value)}
              />
            </div>
          </div>
        </div>

        {schedule.enabled && isOvernight && <div className="callout">{t.schedule.overnightHint}</div>}

        <div className="callout">
          {schedule.enabled ? t.schedule.summaryActive : t.schedule.summaryOff}
        </div>
      </section>
    </div>
  );
}
