import { ScrollText, Trash2 } from "lucide-react";
import type { ActivityEntry } from "../types";

interface Props {
  entries: ActivityEntry[];
  onClear: () => void;
}

export function ActivityLogCard({ entries, onClear }: Props) {
  return (
    <section className="card">
      <div className="card-header">
        <div>
          <div className="card-title">
            <ScrollText size={16} color="#94a3b8" />
            Local Activity Log
          </div>
          <p className="card-sub">100% local & private — zero network telemetry.</p>
        </div>
        <button className="btn btn-ghost btn-sm" onClick={onClear}>
          <Trash2 size={13} />
          Clear
        </button>
      </div>

      <div className="log-list">
        {entries.length === 0 ? (
          <div className="empty-state">No events recorded yet.</div>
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
  );
}
