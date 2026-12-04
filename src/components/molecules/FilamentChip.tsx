import React from "react";
import { useI18n } from "../../i18n/I18nContext";
import { ColorSwatch } from "../atoms/ColorSwatch";
import type { FilamentInfo } from "../../types/converter";

interface FilamentChipProps {
  filament: FilamentInfo;
  isVirtualChangeSlot?: boolean;
}

export const FilamentChip: React.FC<FilamentChipProps> = ({
  filament,
  isVirtualChangeSlot = false,
}) => {
  const { t } = useI18n();

  return (
    <div
      title={`${filament.sourceProfile} -> ${filament.mappedProfile}`}
      className="flex items-center justify-between gap-2 rounded-lg border border-[#252a36] bg-[#111319] px-2.5 py-1.5 text-xs"
    >
      <div className="flex min-w-0 items-center gap-2">
        <ColorSwatch color={filament.color} label={filament.color} size="sm" />
        <span className="font-semibold text-[#f1f5f9]">
          #{filament.index} {filament.material}
        </span>
        {isVirtualChangeSlot && (
          <span className="rounded bg-[#3b82f6]/18 px-1.5 py-0.5 text-[10px] font-medium text-[#60a5fa]">
            {t("inspector.swapSlotTag")}
          </span>
        )}
      </div>
      <span className="truncate text-[11px] text-[#94a3b8]">
        {filament.mappedProfile}
      </span>
    </div>
  );
};
