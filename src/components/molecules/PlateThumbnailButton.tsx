import React from "react";
import { Check } from "lucide-react";
import { useI18n } from "../../i18n/I18nContext";
import type { PlateInfo } from "../../types/converter";

interface PlateThumbnailButtonProps {
  plate: PlateInfo;
  index: number;
  active: boolean;
  selectable?: boolean;
  selected?: boolean;
  disableUncheck?: boolean;
  checkboxAriaLabel?: string;
  onSelect: (plateId: number) => void;
  onToggleSelected?: (plateId: number) => void;
}

export const PlateThumbnailButton: React.FC<PlateThumbnailButtonProps> = ({
  plate,
  index,
  active,
  selectable = false,
  selected = true,
  disableUncheck = false,
  checkboxAriaLabel,
  onSelect,
  onToggleSelected,
}) => {
  const { t } = useI18n();
  const pieceLabel =
    plate.objectCount === 1
      ? t("plates.pieceSingular")
      : t("plates.piecePlural", { count: plate.objectCount });

  return (
    <div className="group relative flex flex-col items-center gap-1.5">
      <div
        className={`relative h-14 w-14 overflow-hidden rounded-xl border bg-[#111319] transition-all ${
          active
            ? "border-[#38bdf8] ring-2 ring-[#3b82f6]/35 shadow-[0_0_20px_rgba(59,130,246,0.25)]"
            : selected
              ? "border-[#252a36] opacity-85 group-hover:border-[#3b82f6]/55 group-hover:opacity-100"
              : "border-[#1e222d] opacity-40 group-hover:opacity-70"
        }`}
      >
        <button
          type="button"
          onClick={() => onSelect(plate.plateId)}
          className="h-full w-full cursor-pointer focus:outline-none"
        >
          <span
            className={`absolute left-1 top-1 z-10 flex h-4 min-w-4 items-center justify-center rounded px-1 text-[10px] font-bold ${
              active
                ? "bg-[#38bdf8] text-[#0b0c10]"
                : "bg-[#171a22]/90 text-[#94a3b8]"
            }`}
          >
            {index + 1}
          </span>
          {plate.thumbnailDataUrl ? (
            <img
              src={plate.thumbnailDataUrl}
              alt={plate.name}
              className="h-full w-full object-contain p-1.5"
            />
          ) : (
            <div className="flex h-full w-full items-center justify-center text-[10px] text-[#64748b]">
              3D
            </div>
          )}
        </button>

        {selectable && onToggleSelected && (
          <button
            type="button"
            aria-label={checkboxAriaLabel}
            aria-pressed={selected}
            disabled={selected && disableUncheck}
            onClick={(e) => {
              e.stopPropagation();
              onToggleSelected(plate.plateId);
            }}
            className={`absolute right-1 top-1 z-20 flex h-4 w-4 items-center justify-center rounded border transition-colors ${
              selected
                ? "border-[#38bdf8] bg-[#3b82f6] text-white"
                : "border-[#475569] bg-[#0b0c10]/85 text-transparent hover:border-[#38bdf8]"
            } ${selected && disableUncheck ? "cursor-default opacity-80" : "cursor-pointer"}`}
          >
            <Check className="h-2.5 w-2.5 stroke-[3]" />
          </button>
        )}
      </div>
      <button
        type="button"
        onClick={() => onSelect(plate.plateId)}
        className={`cursor-pointer text-[11px] font-medium focus:outline-none ${
          active ? "text-[#f1f5f9]" : selected ? "text-[#94a3b8]" : "text-[#64748b] line-through"
        }`}
      >
        {pieceLabel}
      </button>
    </div>
  );
};
