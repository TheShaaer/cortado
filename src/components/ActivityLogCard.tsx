import { ScrollText, Trash2 } from "lucide-react";
import { getCopy } from "../i18n";
import type { ActivityEntry, Language } from "../types";

interface Props {
  entries: ActivityEntry[];
  language: Language;
  onClear: () => void;
}

export function ActivityLogCard({ entries, language, onClear }: Props) {
  const t = getCopy(language);
  return (
    <div className="page-wrap">
      <div className="page-header">
        <div>
          <h1>{t.logs.title}</h1>
          <p>{t.logs.subtitle}</p>
        </div>
        <button className="btn btn-sm" onClick={onClear}>
          <Trash2 size={13} />
          {t.actions.clear}
        </button>
      </div>

      <section className="card">
        <div className="card-title-row">
          <div className="card-title">
            <ScrollText size={16} color="var(--accent)" />
            {t.logs.title} ({entries.length})
          </div>
        </div>

        <div className="log-list">
          {entries.length === 0 ? (
            <div className="empty-state">{t.logs.empty}</div>
          ) : (
            entries.map((entry, idx) => (
              <div className={`log-row ${entry.level}`} key={`${entry.timestamp}-${idx}`}>
                <span className="log-time">{entry.timestamp}</span>
                <span className="log-msg">{entry.message}</span>
              </div>
            ))
          )}
        </div>
      </section>
    </div>
  );
}
