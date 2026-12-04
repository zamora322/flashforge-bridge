import React from "react";

interface BadgeProps {
  tone?: "success" | "warning" | "error" | "neutral" | "accent";
  children: React.ReactNode;
  className?: string;
}

export const Badge: React.FC<BadgeProps> = ({
  tone = "neutral",
  children,
  className = "",
}) => {
  const tones: Record<NonNullable<BadgeProps["tone"]>, string> = {
    success: "bg-[#34d399]/15 text-[#34d399] border-[#34d399]/30",
    warning: "bg-[#fbbf24]/15 text-[#fbbf24] border-[#fbbf24]/30",
    error: "bg-[#f87171]/15 text-[#f87171] border-[#f87171]/30",
    accent: "bg-[#3b82f6]/18 text-[#60a5fa] border-[#3b82f6]/35",
    neutral: "bg-[#171a22] text-[#94a3b8] border-[#252a36]",
  };

  return (
    <span
      className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium ${tones[tone]} ${className}`}
    >
      {children}
    </span>
  );
};
