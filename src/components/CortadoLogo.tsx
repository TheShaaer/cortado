interface Props {
  size?: number;
  active?: boolean;
}

export function CortadoLogo({ size = 24, active = false }: Props) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-label="Cortado"
      style={{ display: "block", flexShrink: 0 }}
    >
      <rect width="32" height="32" rx="8.5" fill="#141417" />
      <rect
        x="0.75"
        y="0.75"
        width="30.5"
        height="30.5"
        rx="7.75"
        stroke="rgba(255,255,255,0.12)"
        strokeWidth="1.2"
      />
      {/* Cortado glass silhouette */}
      <path
        d="M8.5 11.5C8.5 10.6716 9.17157 10 10 10H22C22.8284 10 23.5 10.6716 23.5 11.5L21.9 21.8C21.65 23.35 20.32 24.5 18.75 24.5H13.25C11.68 24.5 10.35 23.35 10.1 21.8L8.5 11.5Z"
        fill="#222126"
        stroke="#F5EFE6"
        strokeWidth="1.45"
        strokeLinejoin="round"
      />
      {/* Steamed milk upper layer */}
      <path
        d="M10.4 13.4H21.6L21.1 17H10.9L10.4 13.4Z"
        fill="#F5EFE6"
        fillOpacity="0.92"
      />
      {/* Warm espresso crema lower layer */}
      <path
        d="M11.1 17.7H20.9L20.35 21.5C20.22 22.36 19.48 23 18.61 23H13.39C12.52 23 11.78 22.36 11.65 21.5L11.1 17.7Z"
        fill="#D99B52"
      />
      {/* Live subtle emerald pulse dot */}
      <circle cx="24.5" cy="7.5" r="2.7" fill={active ? "#10B981" : "#D99B52"} />
    </svg>
  );
}
