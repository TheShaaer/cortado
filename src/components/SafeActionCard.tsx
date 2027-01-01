import { Crosshair, MousePointerClick } from "lucide-react";
import { useState } from "react";
import type { ActionMode, AppConfig, SafeSpotInspection } from "../types";

interface Props {
  config: AppConfig;
  onChange: (patch: Partial<AppConfig>) => void;
  onCaptureSafeSpot: () => Promise<SafeSpotInspection | null>;
}

export function SafeActionCard({ config, onChange, onCaptureSafeSpot }: Props) {
  const [capturing, setCapturing] = useState(false);
  const [lastInspection, setLastInspection] = useState<SafeSpotInspection | null>(null);

  const modes: { id: ActionMode; title: string; desc: string }[] = [
    {
      id: "auto_empty_space",
      title: "Auto Empty Space",
      desc: "Inspects taskbar/desktop via Windows UI Automation to click only verified empty areas. Falls back to move-only if unsafe.",
    },
    {
      id: "pinned_safe_spot",
      title: "Pinned Safe Spot",
      desc: "Moves smoothly to your chosen safe coordinate, clicks gently, and glides back without touching your open work.",
    },
    {
      id: "move_only",
      title: "Move Only (No Clicks)",
      desc: "Smooth human-like Bezier cursor arc and return with zero click risk.",
    },
  ];

  const handleCapture = async () => {
    setCapturing(true);
    try {
      const inspected = await onCaptureSafeSpot();
      setLastInspection(inspected);
    } finally {
      setCapturing(false);
    }
  };

  return (
    <section className="card">
      <div className="card-header">
        <div>
          <div className="card-title">
            <MousePointerClick size={16} color="#10b981" />
            Safe Movement & Empty-Space Clicking
          </div>
          <p className="card-sub">
            Instant Yield aborts immediately if you physically move your mouse mid-action.
          </p>
        </div>
      </div>

      <div className="mode-grid">
        {modes.map((m) => (
          <button
            key={m.id}
            type="button"
            className={`mode-card ${config.action_mode === m.id ? "selected" : ""}`}
            onClick={() => onChange({ action_mode: m.id })}
          >
            <strong>{m.title}</strong>
            <span>{m.desc}</span>
          </button>
        ))}
      </div>

      {config.action_mode === "pinned_safe_spot" && (
        <div className="spot-panel">
          <div>
            <div style={{ fontSize: 13, fontWeight: 600 }}>
              {config.safe_point
                ? `Pinned Spot: (${config.safe_point.x}, ${config.safe_point.y}) — ${config.safe_point.label}`
                : "No safe spot pinned yet"}
            </div>
            <p className="card-sub">
              Click Capture, then hover your mouse over an empty spot (like blank taskbar or desktop)
              for 3 seconds.
            </p>
            {lastInspection && (
              <p
                style={{
                  fontSize: 12,
                  marginTop: 4,
                  color: lastInspection.is_safe ? "#6ee7b7" : "#fcd34d",
                }}
              >
                UIA Check: {lastInspection.reason} ({lastInspection.window_class})
              </p>
            )}
          </div>
          <button className="btn btn-primary btn-sm" onClick={handleCapture} disabled={capturing}>
            <Crosshair size={14} />
            {capturing ? "Hover empty spot (3s)..." : "Capture Safe Spot (3s)"}
          </button>
        </div>
      )}

      <div
        style={{
          display: "grid",
          gridTemplateColumns: "1fr 1fr",
          gap: 14,
          marginTop: 14,
          alignItems: "center",
        }}
      >
        <div className="field">
          <div className="field-label">
            <span>Gentle Clicks per Pulse</span>
            <span className="field-value">
              {config.action_mode === "move_only" ? "0 (Move only)" : `${config.click_count} click(s)`}
            </span>
          </div>
          <input
            type="range"
            className="range"
            min={1}
            max={5}
            disabled={config.action_mode === "move_only"}
            value={config.click_count}
            onChange={(e) => onChange({ click_count: Number(e.target.value) })}
          />
        </div>

        <label className="toggle-row">
          <span>
            Return Cursor After Pulse
            <small>Glides smoothly back to where you left it</small>
          </span>
          <input
            type="checkbox"
            className="switch"
            checked={config.return_cursor}
            onChange={(e) => onChange({ return_cursor: e.target.checked })}
          />
        </label>
      </div>
    </section>
  );
}
