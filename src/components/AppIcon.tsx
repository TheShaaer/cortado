import { useEffect, useState } from "react";

interface Props {
  iconDataUrl?: string | null;
  name: string;
  color?: string;
  abbr?: string;
  size?: number;
}

const FALLBACK_COLORS = [
  "#3B82F6",
  "#10B981",
  "#6366F1",
  "#F59E0B",
  "#EC4899",
  "#14B8A6",
  "#8B5CF6",
  "#0EA5E9",
];

function pickColor(seed: string): string {
  let h = 0;
  for (let i = 0; i < seed.length; i++) {
    h = (h * 31 + seed.charCodeAt(i)) >>> 0;
  }
  return FALLBACK_COLORS[h % FALLBACK_COLORS.length];
}

export function AppIcon({ iconDataUrl, name, color, abbr, size = 32 }: Props) {
  // QA-10: Recover cleanly to initials badge if a non-empty icon URL fails to decode
  const [imgFailed, setImgFailed] = useState(false);

  useEffect(() => {
    setImgFailed(false);
  }, [iconDataUrl]);

  const boxStyle = { width: size, height: size, borderRadius: Math.round(size * 0.25) };

  if (iconDataUrl && !imgFailed) {
    return (
      <span className="app-icon-box" style={boxStyle}>
        <img
          src={iconDataUrl}
          alt={name}
          width={Math.round(size * 0.72)}
          height={Math.round(size * 0.72)}
          style={{ display: "block", objectFit: "contain" }}
          onError={() => setImgFailed(true)}
        />
      </span>
    );
  }

  const initials =
    abbr ||
    name
      .replace(/\.exe$/i, "")
      .trim()
      .slice(0, 2)
      .toUpperCase();
  const bg = color || pickColor(name);

  return (
    <span
      className="app-icon-box app-icon-fallback"
      style={{ ...boxStyle, backgroundColor: `${bg}1F`, color: bg, borderColor: `${bg}40` }}
    >
      {initials}
    </span>
  );
}
