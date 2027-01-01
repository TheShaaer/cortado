import { Trash2 } from "lucide-react";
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
    <div className="view">
      <div className="view-head">
        <div>
          <h1>{t.logs.title}</h1>
          <p>{t.logs.subtitle}</p>
        </div>
        <button className="btn btn-xs" onClick={onClear}>
          <Trash2 size={12} />
          {t.actions.clear}
        </button>
      </div>

      <section className="panel-tight log-box">
        {entries.length === 0 ? (
          <div className="empty-box">{t.logs.empty}</div>
        ) : (
          entries.map((entry, idx) => (
            <div className={`log-item ${entry.level}`} key={`${entry.timestamp}-${idx}`}>
              <span className="log-ts">{entry.timestamp}</span>
              <span className="log-txt">{entry.message}</span>
            </div>
          ))
        )}
      </section>
    </div>
  );
}
