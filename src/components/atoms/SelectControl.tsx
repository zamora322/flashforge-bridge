import React from "react";

export interface SelectOption {
  value: string;
  label: string;
}

interface SelectControlProps {
  value: string;
  options: SelectOption[];
  onChange: (value: string) => void;
  ariaLabel?: string;
  className?: string;
}

export const SelectControl: React.FC<SelectControlProps> = ({
  value,
  options,
  onChange,
  ariaLabel,
  className = "",
}) => {
  return (
    <select
      aria-label={ariaLabel}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      className={`rounded-md border border-[#252a36] bg-[#111319] px-2.5 py-1 text-xs font-medium text-[#f1f5f9] transition-colors hover:border-[#3b82f6]/60 focus:border-[#38bdf8] focus:outline-none ${className}`}
    >
      {options.map((opt) => (
        <option key={opt.value} value={opt.value} className="bg-[#111319]">
          {opt.label}
        </option>
      ))}
    </select>
  );
};
