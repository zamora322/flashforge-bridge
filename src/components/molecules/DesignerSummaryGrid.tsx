import React from "react";
import { useI18n } from "../../i18n/I18nContext";
import type { DesignerSettingsSummary } from "../../types/converter";

interface DesignerSummaryGridProps {
  summary: DesignerSettingsSummary;
}

export const DesignerSummaryGrid: React.FC<DesignerSummaryGridProps> = ({
  summary,
}) => {
  const { t } = useI18n();

  const items = [
    { label: t("designerSummary.layerHeight"), value: `${summary.layerHeight} mm` },
    {
      label: t("designerSummary.walls"),
      value: t("designerSummary.wallsValue", { count: summary.wallLoops }),
    },
    {
      label: t("designerSummary.infill"),
      value: `${summary.sparseInfillDensity} (${summary.sparseInfillPattern})`,
    },
    {
      label: t("designerSummary.supports"),
      value: summary.enableSupport
        ? `${summary.supportType}`
        : t("designerSummary.supportsDisabled"),
    },
  ];

  return (
    <div className="grid grid-cols-2 gap-2">
      {items.map((item) => (
        <div
          key={item.label}
          className="rounded-lg border border-[#252a36] bg-[#111319] px-2.5 py-2"
        >
          <div className="text-[10px] uppercase tracking-wider text-[#64748b]">
            {item.label}
          </div>
          <div className="mt-0.5 truncate text-xs font-medium text-[#f1f5f9]">
            {item.value}
          </div>
        </div>
      ))}
    </div>
  );
};
