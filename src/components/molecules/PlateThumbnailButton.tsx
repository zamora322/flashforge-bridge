import React from "react";
import { useI18n } from "../../i18n/I18nContext";
import type { PlateInfo } from "../../types/converter";

interface PlateThumbnailButtonProps {
  plate: PlateInfo;
  index: number;
  active: boolean;
  onSelect: (plateId: number) => void;
}

export const PlateThumbnailButton: React.FC<PlateThumbnailButtonProps> = ({
  plate,
  index,
  active,
  onSelect,
}) => {
  const { t } = useI18n();
  const pieceLabel =
    plate.objectCount === 1
      ? t("plates.pieceSingular")
      : t("plates.piecePlural", { count: plate.objectCount });

  return (
    <button
      type="button"
      onClick={() => onSelect(plate.plateId)}
      className="group flex flex-col items-center gap-1.5 cursor-pointer focus:outline-none"
    >
      <div
        className={`relative h-14 w-14 overflow-hidden rounded-xl border bg-[#111319] transition-all ${
          active
            ? "border-[#38bdf8] ring-2 ring-[#3b82f6]/35 shadow-[0_0_20px_rgba(59,130,246,0.25)]"
            : "border-[#252a36] opacity-80 group-hover:border-[#3b82f6]/55 group-hover:opacity-100"
        }`}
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
      </div>
      <span
        className={`text-[11px] font-medium ${
          active ? "text-[#f1f5f9]" : "text-[#94a3b8]"
        }`}
      >
        {pieceLabel}
      </span>
    </button>
  );
};
