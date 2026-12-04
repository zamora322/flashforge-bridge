import React from "react";
import { Spinner } from "../atoms/Spinner";
import type { BusyState } from "../../types/converter";

interface BusyOverlayProps {
  busy: BusyState | null;
  stepLabel?: string;
  ariaLabel: string;
}

export const BusyOverlay: React.FC<BusyOverlayProps> = ({
  busy,
  stepLabel,
  ariaLabel,
}) => {
  if (!busy) return null;

  const isDeterminate =
    typeof busy.total === "number" &&
    busy.total > 1 &&
    typeof busy.current === "number";
  const progressPct = isDeterminate
    ? Math.min(100, Math.max(4, Math.round((busy.current! / busy.total!) * 100)))
    : 0;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-[#0b0c10]/65 backdrop-blur-[2px]"
      role="dialog"
      aria-modal="true"
      aria-busy="true"
      aria-label={busy.title}
    >
      <div className="w-[90%] max-w-md rounded-2xl border border-[#252a36] bg-[#111319]/95 px-6 py-5 shadow-2xl">
        <div className="flex items-center justify-between gap-3">
          <div className="flex min-w-0 items-center gap-3">
            <Spinner size="md" ariaLabel={ariaLabel} />
            <h2 className="truncate text-sm font-semibold text-[#f1f5f9]">
              {busy.title}
            </h2>
          </div>
          {stepLabel && (
            <span className="shrink-0 rounded-full border border-[#38bdf8]/25 bg-[#38bdf8]/10 px-2 py-0.5 text-[11px] font-medium text-[#38bdf8]">
              {stepLabel}
            </span>
          )}
        </div>

        {busy.fileName && (
          <p className="mt-2.5 truncate text-xs font-medium text-[#cbd5e1]">
            {busy.fileName}
          </p>
        )}

        {busy.subtitle && (
          <p className="mt-1 text-[11px] text-[#64748b]">{busy.subtitle}</p>
        )}

        <div className="mt-4 h-1.5 w-full overflow-hidden rounded-full bg-[#1e2430]">
          {isDeterminate ? (
            <div
              className="h-full rounded-full bg-gradient-to-r from-[#38bdf8] to-[#3b82f6] transition-all duration-300"
              style={{ width: `${progressPct}%` }}
            />
          ) : (
            <div className="animate-ff-indeterminate h-full w-2/5 rounded-full bg-gradient-to-r from-[#38bdf8] to-[#3b82f6]" />
          )}
        </div>
      </div>
    </div>
  );
};
