import React from "react";
import { useI18n } from "../../i18n/I18nContext";
import { PlateThumbnailButton } from "../molecules/PlateThumbnailButton";
import type { PlateInfo } from "../../types/converter";

interface PlateSelectorStripProps {
  plates: PlateInfo[];
  activePlateId: number;
  onSelectPlate: (plateId: number) => void;
}

export const PlateSelectorStrip: React.FC<PlateSelectorStripProps> = ({
  plates,
  activePlateId,
  onSelectPlate,
}) => {
  const { t } = useI18n();
  const activeIdx = Math.max(
    0,
    plates.findIndex((p) => p.plateId === activePlateId)
  );

  return (
    <div className="flex flex-col items-center gap-2.5">
      <div className="text-xs font-medium text-[#94a3b8]">
        {t("plates.indicator", {
          current: activeIdx + 1,
          total: plates.length,
        })}
      </div>
      <div className="flex flex-wrap items-center justify-center gap-2.5">
        {plates.map((plate, idx) => (
          <PlateThumbnailButton
            key={plate.plateId}
            plate={plate}
            index={idx}
            active={plate.plateId === activePlateId}
            onSelect={onSelectPlate}
          />
        ))}
      </div>
    </div>
  );
};
