import React from "react";

interface SettingRowProps {
  label: string;
  control: React.ReactNode;
  hint?: string;
}

export const SettingRow: React.FC<SettingRowProps> = ({
  label,
  control,
  hint,
}) => {
  return (
    <div className="flex items-center justify-between gap-3 border-b border-[#252a36]/80 py-2.5 last:border-b-0">
      <div className="min-w-0">
        <div className="text-xs font-medium text-[#94a3b8]">{label}</div>
        {hint && <div className="text-[11px] text-[#64748b]">{hint}</div>}
      </div>
      <div className="shrink-0">{control}</div>
    </div>
  );
};
