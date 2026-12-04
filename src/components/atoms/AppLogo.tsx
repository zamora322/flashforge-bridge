import React from "react";

interface AppLogoProps {
  size?: number;
  className?: string;
}

export const AppLogo: React.FC<AppLogoProps> = ({
  size = 32,
  className = "",
}) => {
  const gradId = React.useId();

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={className}
      aria-label="Flashforge Bridge"
    >
      <defs>
        <linearGradient
          id={gradId}
          x1="32"
          y1="10"
          x2="32"
          y2="42"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stopColor="#38bdf8" />
          <stop offset="100%" stopColor="#2563eb" />
        </linearGradient>
      </defs>
      <rect
        x="2"
        y="2"
        width="60"
        height="60"
        rx="14"
        fill="#111319"
        stroke="#38bdf8"
        strokeOpacity="0.35"
        strokeWidth="2"
      />
      <path
        d="M21 13H43V20H39V30L34 40H30L25 30V20H21V13Z"
        fill={`url(#${gradId})`}
      />
      <rect x="15" y="45" width="26" height="3.5" rx="1.75" fill="#3b82f6" />
      <path d="M15 52H42V49.5L49 53.75L42 58V55.5H15V52Z" fill="#38bdf8" />
    </svg>
  );
};
