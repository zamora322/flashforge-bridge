import React from "react";

interface SpinnerProps {
  size?: "sm" | "md" | "lg";
  ariaLabel?: string;
  className?: string;
}

export const Spinner: React.FC<SpinnerProps> = ({
  size = "md",
  ariaLabel = "Loading",
  className = "",
}) => {
  const sizes: Record<NonNullable<SpinnerProps["size"]>, string> = {
    sm: "h-3.5 w-3.5 border-2",
    md: "h-5 w-5 border-2",
    lg: "h-8 w-8 border-[3px]",
  };
  return (
    <span
      className={`inline-block animate-spin rounded-full border-[#38bdf8]/25 border-t-[#38bdf8] ${sizes[size]} ${className}`}
      role="status"
      aria-label={ariaLabel}
    />
  );
};
