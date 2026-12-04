import React from "react";

interface ColorSwatchProps {
  color: string;
  label?: string;
  size?: "sm" | "md";
}

export const ColorSwatch: React.FC<ColorSwatchProps> = ({
  color,
  label,
  size = "md",
}) => {
  const dim = size === "sm" ? "h-3.5 w-3.5" : "h-4.5 w-4.5";
  return (
    <span
      title={label ?? color}
      className={`inline-block shrink-0 rounded-full border border-white/25 shadow-inner ${dim}`}
      style={{ backgroundColor: color || "#888888" }}
    />
  );
};
