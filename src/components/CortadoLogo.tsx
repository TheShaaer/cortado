import { useId } from "react";

interface Props {
  size?: number;
  active?: boolean;
}

export function CortadoLogo({ size = 24, active = false }: Props) {
  const uid = useId();
  const clipId = `cortado-glass-${uid}`;
  const maskId = `cortado-cut-${uid}`;

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-label="Cortado"
      style={{ display: "block", flexShrink: 0 }}
    >
      <defs>
        <clipPath id={clipId}>
          <path d="M 18 15 L 46 15 Q 47.6 15 47.4 16.6 L 43.6 45.4 Q 43 49.6 38.8 49.6 L 25.2 49.6 Q 21 49.6 20.4 45.4 L 16.6 16.6 Q 16.4 15 18 15 Z" />
        </clipPath>
        <mask id={maskId}>
          <rect width="64" height="64" fill="#FFFFFF" />
          <path
            d="M 12 34 C 22 29.6 30 36 36.8 34 C 42 32.4 46.2 29.8 52 31.2"
            fill="none"
            stroke="#000000"
            strokeWidth="3.5"
          />
          <circle cx="46.2" cy="16.2" r="5.8" fill="#000000" />
        </mask>
      </defs>
      <rect x="1" y="1" width="62" height="62" rx="14.5" fill="#141312" />
      <g clipPath={`url(#${clipId})`} mask={`url(#${maskId})`}>
        <path
          d="M 10 10 L 54 10 L 54 31.2 C 46.2 29.8 42 32.4 36.8 34 C 30 36 22 29.6 12 34 L 10 34 Z"
          fill="#F4EFE6"
        />
        <path
          d="M 10 34 L 12 34 C 22 29.6 30 36 36.8 34 C 42 32.4 46.2 29.8 52 31.2 L 54 31.2 L 54 54 L 10 54 Z"
          fill="#C96428"
        />
      </g>
      <circle cx="46.2" cy="16.2" r="3.8" fill={active ? "#22C55E" : "#9CA3AF"} />
    </svg>
  );
}
