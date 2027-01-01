import { AppWindow, Plus, RefreshCw, Search, Trash2 } from "lucide-react";
import { useState } from "react";
import type { RunningProcess, TriggerApp } from "../types";

interface Props {
  triggers: TriggerApp[];
  activeTriggers: string[];
  runningProcesses: RunningProcess[];
  onRefreshProcesses: () => Promise<void>;
  onAddTrigger: (name: string, processName: string) => void;
  onToggleTrigger: (id: string) => void;
  onRemoveTrigger: (id: string) => void;
}

export function TriggerAppsCard({
  triggers,
  activeTriggers,
  runningProcesses,
  onRefreshProcesses,
  onAddTrigger,
  onToggleTrigger,
  onRemoveTrigger,
}: Props) {
  const [showPicker, setShowPicker] = useState(false);
  const [search, setSearch] = useState("");
  const [manualProc, setManualProc] = useState("");
  const [loadingProcs, setLoadingProcs] = useState(false);

  const openPicker = async () => {
    const next = !showPicker;
    setShowPicker(next);
    if (next) {
      setLoadingProcs(true);
      await onRefreshProcesses();
      setLoadingProcs(false);
    }
  };

  const handleManualAdd = () => {
    const trimmed = manualProc.trim();
    if (!trimmed) return;
    const cleanName = trimmed.replace(/\.exe$/i, "");
    onAddTrigger(cleanName, trimmed);
    setManualProc("");
  };

  const filteredProcs = runningProcesses.filter((p) => {
    if (!search.trim()) return true;
    const q = search.toLowerCase();
    return (
      p.process_name.toLowerCase().includes(q) ||
      p.display_name.toLowerCase().includes(q)
    );
  });

  const existingSet = new Set(
    triggers.map((t) => t.process_name.toLowerCase().replace(/\.exe$/, "")),
  );

  return (
    <section className="card">
      <div className="card-header">
        <div>
          <div className="card-title">
            <AppWindow size={16} color="#10b981" />
            Trigger Applications
          </div>
          <p className="card-sub">
            Only activates when one or more of these apps are running.
          </p>
        </div>
        <button className="btn btn-primary btn-sm" onClick={openPicker}>
          <Plus size={14} />
          Pick Running App
        </button>
      </div>

      <div className="input-row">
        <input
          className="input"
          placeholder="Or type process name (e.g. HubstaffClient.exe, Upwork.exe)"
          value={manualProc}
          onChange={(e) => setManualProc(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && handleManualAdd()}
        />
        <button className="btn btn-sm" onClick={handleManualAdd}>
          Add
        </button>
      </div>

      {showPicker && (
        <div className="picker-box">
          <div className="input-row">
            <input
              className="input"
              placeholder="Search running Windows apps..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
            <button
              className="btn btn-sm"
              onClick={async () => {
                setLoadingProcs(true);
                await onRefreshProcesses();
                setLoadingProcs(false);
              }}
              disabled={loadingProcs}
            >
              <RefreshCw size={13} />
              Refresh
            </button>
          </div>
          <div className="picker-list">
            {filteredProcs.slice(0, 40).map((proc) => {
              const norm = proc.process_name.toLowerCase().replace(/\.exe$/, "");
              const alreadyAdded = existingSet.has(norm);
              return (
                <div className="picker-row" key={`${proc.process_name}-${proc.pid}`}>
                  <div className="trigger-info">
                    <span className="trigger-name">
                      {proc.display_name}{" "}
                      {proc.has_window && (
                        <span style={{ color: "#6ee7b7", fontSize: 11 }}>• Window</span>
                      )}
                    </span>
                    <span className="trigger-proc">{proc.process_name}</span>
                  </div>
                  <button
                    className="btn btn-sm"
                    disabled={alreadyAdded}
                    onClick={() => onAddTrigger(proc.display_name, proc.process_name)}
                  >
                    {alreadyAdded ? "Added" : "+ Add"}
                  </button>
                </div>
              );
            })}
            {filteredProcs.length === 0 && (
              <div className="empty-state">
                <Search size={14} style={{ marginRight: 6 }} />
                No matching processes found.
              </div>
            )}
          </div>
        </div>
      )}

      <div className="trigger-list">
        {triggers.length === 0 ? (
          <div className="empty-state">
            No trigger apps configured yet. Pick a running tracker app above — Cortado will stay
            completely dormant until that app opens.
          </div>
        ) : (
          triggers.map((app) => {
            const isActive = activeTriggers.includes(app.name) || activeTriggers.includes(app.process_name);
            return (
              <div
                className={`trigger-item ${isActive && app.enabled ? "active" : ""}`}
                key={app.id}
              >
                <div className="trigger-info">
                  <span className="trigger-name">
                    {app.name}{" "}
                    {isActive && app.enabled && (
                      <span style={{ color: "#6ee7b7", fontSize: 11, fontWeight: 600 }}>
                        • RUNNING
                      </span>
                    )}
                  </span>
                  <span className="trigger-proc">{app.process_name}</span>
                </div>

                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <input
                    type="checkbox"
                    className="switch"
                    checked={app.enabled}
                    onChange={() => onToggleTrigger(app.id)}
                    title="Enable or disable this trigger app"
                  />
                  <button
                    className="btn btn-ghost"
                    onClick={() => onRemoveTrigger(app.id)}
                    title="Remove trigger app"
                  >
                    <Trash2 size={14} />
                  </button>
                </div>
              </div>
            );
          })
        )}
      </div>
    </section>
  );
}
