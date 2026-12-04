import React from "react";
import { Files, Layers } from "lucide-react";
import { useI18n } from "../../i18n/I18nContext";
import { PlateThumbnailButton } from "../molecules/PlateThumbnailButton";
import type { PlateExportMode, PlateInfo } from "../../types/converter";

interface PlateSelectorStripProps {
  plates: PlateInfo[];
  activePlateId: number;
  selectedPlateIds: number[];
  plateExportMode: PlateExportMode;
  onSelectPlate: (plateId: number) => void;
  onTogglePlateSelected: (plateId: number) => void;
  onSelectAllPlates: () => void;
  onSelectOnlyActivePlate: () => void;
  onChangePlateExportMode: (mode: PlateExportMode) => void;
}

export const PlateSelectorStrip: React.FC<PlateSelectorStripProps> = ({
  plates,
  activePlateId,
  selectedPlateIds,
  plateExportMode,
  onSelectPlate,
  onTogglePlateSelected,
  onSelectAllPlates,
  onSelectOnlyActivePlate,
  onChangePlateExportMode,
}) => {
  const { t } = useI18n();
  const activeIdx = Math.max(
    0,
    plates.findIndex((p) => p.plateId === activePlateId)
  );
  const isMultiPlate = plates.length > 1;
  const selectedSet = new Set(selectedPlateIds);
  const selectedCount = plates.filter((p) => selectedSet.has(p.plateId)).length;

  return (
    <div className="flex flex-col items-center gap-2.5">
      <div className="flex flex-wrap items-center justify-center gap-2.5 text-xs font-medium text-[#94a3b8]">
        <span>
          {t("plates.indicator", {
            current: activeIdx + 1,
            total: plates.length,
          })}
        </span>

        {isMultiPlate && (
          <>
            <span className="text-[#334155]">•</span>
            <span className="text-[11px] text-[#38bdf8]">
              {t("plates.selectedCount", {
                selected: selectedCount,
                total: plates.length,
              })}
            </span>
            <div className="flex items-center gap-1">
              <button
                type="button"
                onClick={onSelectAllPlates}
                className={`cursor-pointer rounded-md px-2 py-0.5 text-[11px] transition-colors ${
                  selectedCount === plates.length
                    ? "bg-[#1e293b] text-[#f1f5f9]"
                    : "text-[#94a3b8] hover:bg-[#171a22] hover:text-[#f1f5f9]"
                }`}
              >
                {t("plates.selectAll")}
              </button>
              <button
                type="button"
                onClick={onSelectOnlyActivePlate}
                className={`cursor-pointer rounded-md px-2 py-0.5 text-[11px] transition-colors ${
                  selectedCount === 1 && selectedSet.has(activePlateId)
                    ? "bg-[#1e293b] text-[#f1f5f9]"
                    : "text-[#94a3b8] hover:bg-[#171a22] hover:text-[#f1f5f9]"
                }`}
              >
                {t("plates.onlyActive")}
              </button>
            </div>

            <div className="inline-flex items-center rounded-lg border border-[#252a36] bg-[#111319] p-0.5 text-[11px]">
              <button
                type="button"
                onClick={() => onChangePlateExportMode("single_file")}
                className={`inline-flex cursor-pointer items-center gap-1 rounded-md px-2 py-0.5 transition-colors ${
                  plateExportMode === "single_file"
                    ? "bg-[#3b82f6] font-semibold text-white"
                    : "text-[#94a3b8] hover:text-[#f1f5f9]"
                }`}
              >
                <Layers className="h-3 w-3" />
                {t("plates.modeSingle")}
              </button>
              <button
                type="button"
                onClick={() => onChangePlateExportMode("split_by_plate")}
                className={`inline-flex cursor-pointer items-center gap-1 rounded-md px-2 py-0.5 transition-colors ${
                  plateExportMode === "split_by_plate"
                    ? "bg-[#3b82f6] font-semibold text-white"
                    : "text-[#94a3b8] hover:text-[#f1f5f9]"
                }`}
              >
                <Files className="h-3 w-3" />
                {t("plates.modeSplit")}
              </button>
            </div>
          </>
        )}
      </div>

      <div className="flex flex-wrap items-center justify-center gap-2.5">
        {plates.map((plate, idx) => {
          const isSelected = selectedSet.has(plate.plateId);
          return (
            <PlateThumbnailButton
              key={plate.plateId}
              plate={plate}
              index={idx}
              active={plate.plateId === activePlateId}
              selectable={isMultiPlate}
              selected={isSelected}
              disableUncheck={isSelected && selectedCount <= 1}
              checkboxAriaLabel={t("plates.togglePlateAria", {
                number: idx + 1,
              })}
              onSelect={onSelectPlate}
              onToggleSelected={onTogglePlateSelected}
            />
          );
        })}
      </div>
    </div>
  );
};
