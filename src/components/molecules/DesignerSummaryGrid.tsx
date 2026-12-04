import React from "react";
import { useI18n } from "../../i18n/I18nContext";
import { SelectControl } from "../atoms/SelectControl";
import { ToggleSwitch } from "../atoms/ToggleSwitch";
import type {
  DesignerOverrides,
  DesignerSettingsSummary,
} from "../../types/converter";

interface DesignerSummaryGridProps {
  summary: DesignerSettingsSummary;
  overrides: DesignerOverrides;
  onChangeOverrides: (patch: Partial<DesignerOverrides>) => void;
}

const LAYER_HEIGHT_PRESETS = ["0.08", "0.12", "0.16", "0.20", "0.24", "0.28"];
const WALL_PRESETS = ["1", "2", "3", "4", "5", "6", "8", "10"];
const INFILL_DENSITY_PRESETS = [
  "0%",
  "5%",
  "10%",
  "15%",
  "20%",
  "25%",
  "30%",
  "40%",
  "50%",
  "75%",
  "100%",
];
const INFILL_PATTERN_PRESETS = [
  "gyroid",
  "grid",
  "rectilinear",
  "cubic",
  "adaptivecubic",
  "lightning",
  "triangles",
  "honeycomb",
];
const SUPPORT_TYPE_PRESETS = [
  "normal(auto)",
  "tree(auto)",
  "normal(manual)",
  "tree(manual)",
];
const BRIM_PRESETS = ["auto_brim", "no_brim", "outer_only", "outer_and_inner"];

function ensureOption(
  list: string[],
  current: string,
  formatLabel?: (v: string) => string
) {
  const clean = current.trim();
  const merged = clean && !list.includes(clean) ? [clean, ...list] : list;
  return merged.map((v) => ({
    value: v,
    label: formatLabel ? formatLabel(v) : v,
  }));
}

export const DesignerSummaryGrid: React.FC<DesignerSummaryGridProps> = ({
  summary,
  overrides,
  onChangeOverrides,
}) => {
  const { t } = useI18n();

  const effectiveLayerHeight = overrides.layerHeight ?? summary.layerHeight;
  const effectiveWalls = overrides.wallLoops ?? summary.wallLoops;
  const normalizedBaseDensity = summary.sparseInfillDensity.endsWith("%")
    ? summary.sparseInfillDensity
    : `${summary.sparseInfillDensity}%`;
  const effectiveDensity =
    overrides.sparseInfillDensity ?? normalizedBaseDensity;
  const effectivePattern =
    overrides.sparseInfillPattern ?? summary.sparseInfillPattern;
  const effectiveSupportEnabled =
    overrides.enableSupport ?? summary.enableSupport;
  const effectiveSupportType = overrides.supportType ?? summary.supportType;
  const effectiveBrim = overrides.brimType ?? summary.brimType;

  const isLayerModified =
    overrides.layerHeight !== undefined &&
    overrides.layerHeight !== summary.layerHeight;
  const isWallsModified =
    overrides.wallLoops !== undefined &&
    overrides.wallLoops !== summary.wallLoops;
  const isInfillModified =
    (overrides.sparseInfillDensity !== undefined &&
      overrides.sparseInfillDensity !== normalizedBaseDensity) ||
    (overrides.sparseInfillPattern !== undefined &&
      overrides.sparseInfillPattern !== summary.sparseInfillPattern);
  const isSupportModified =
    (overrides.enableSupport !== undefined &&
      overrides.enableSupport !== summary.enableSupport) ||
    (overrides.supportType !== undefined &&
      overrides.supportType !== summary.supportType);
  const isBrimModified =
    overrides.brimType !== undefined && overrides.brimType !== summary.brimType;

  const brimLabel = (v: string) => {
    const key = `designerSummary.brimOptions.${v}`;
    const tr = t(key);
    return tr === key ? v : tr;
  };

  const cardClass = (modified: boolean) =>
    `rounded-lg border px-2.5 py-2 transition-colors ${
      modified
        ? "border-[#38bdf8]/55 bg-[#0f172a]"
        : "border-[#252a36] bg-[#111319]"
    }`;

  return (
    <div className="grid grid-cols-2 gap-2">
      <div className={cardClass(isLayerModified)}>
        <div className="mb-1 flex items-center justify-between text-[10px] uppercase tracking-wider text-[#64748b]">
          <span>{t("designerSummary.layerHeight")}</span>
          {isLayerModified && (
            <span className="h-1.5 w-1.5 rounded-full bg-[#38bdf8]" />
          )}
        </div>
        <SelectControl
          ariaLabel={t("designerSummary.layerHeight")}
          value={effectiveLayerHeight}
          options={ensureOption(
            LAYER_HEIGHT_PRESETS,
            effectiveLayerHeight,
            (v) => `${v} mm`
          )}
          onChange={(val) =>
            onChangeOverrides({
              layerHeight: val === summary.layerHeight ? undefined : val,
            })
          }
          className="w-full py-1 text-xs"
        />
      </div>

      <div className={cardClass(isWallsModified)}>
        <div className="mb-1 flex items-center justify-between text-[10px] uppercase tracking-wider text-[#64748b]">
          <span>{t("designerSummary.walls")}</span>
          {isWallsModified && (
            <span className="h-1.5 w-1.5 rounded-full bg-[#38bdf8]" />
          )}
        </div>
        <SelectControl
          ariaLabel={t("designerSummary.walls")}
          value={effectiveWalls}
          options={ensureOption(WALL_PRESETS, effectiveWalls, (v) =>
            t("designerSummary.wallsValue", { count: v })
          )}
          onChange={(val) =>
            onChangeOverrides({
              wallLoops: val === summary.wallLoops ? undefined : val,
            })
          }
          className="w-full py-1 text-xs"
        />
      </div>

      <div className={`col-span-2 ${cardClass(isInfillModified)}`}>
        <div className="mb-1 flex items-center justify-between text-[10px] uppercase tracking-wider text-[#64748b]">
          <span>{t("designerSummary.infill")}</span>
          {isInfillModified && (
            <span className="h-1.5 w-1.5 rounded-full bg-[#38bdf8]" />
          )}
        </div>
        <div className="grid grid-cols-2 gap-1.5">
          <SelectControl
            ariaLabel={t("designerSummary.infillDensityAria")}
            value={effectiveDensity}
            options={ensureOption(INFILL_DENSITY_PRESETS, effectiveDensity)}
            onChange={(val) =>
              onChangeOverrides({
                sparseInfillDensity:
                  val === normalizedBaseDensity ? undefined : val,
              })
            }
            className="w-full py-1 text-xs"
          />
          <SelectControl
            ariaLabel={t("designerSummary.infillPatternAria")}
            value={effectivePattern}
            options={ensureOption(INFILL_PATTERN_PRESETS, effectivePattern)}
            onChange={(val) =>
              onChangeOverrides({
                sparseInfillPattern:
                  val === summary.sparseInfillPattern ? undefined : val,
              })
            }
            className="w-full py-1 text-xs"
          />
        </div>
      </div>

      <div className={cardClass(isSupportModified)}>
        <div className="mb-1 flex items-center justify-between text-[10px] uppercase tracking-wider text-[#64748b]">
          <span>{t("designerSummary.supports")}</span>
          <ToggleSwitch
            ariaLabel={t("designerSummary.supports")}
            checked={effectiveSupportEnabled}
            onChange={(checked) =>
              onChangeOverrides({
                enableSupport:
                  checked === summary.enableSupport ? undefined : checked,
              })
            }
          />
        </div>
        {effectiveSupportEnabled ? (
          <SelectControl
            ariaLabel={t("designerSummary.supportTypeAria")}
            value={effectiveSupportType}
            options={ensureOption(SUPPORT_TYPE_PRESETS, effectiveSupportType)}
            onChange={(val) =>
              onChangeOverrides({
                supportType: val === summary.supportType ? undefined : val,
              })
            }
            className="w-full py-1 text-xs"
          />
        ) : (
          <div className="py-1 text-xs text-[#64748b]">
            {t("designerSummary.supportsDisabled")}
          </div>
        )}
      </div>

      <div className={cardClass(isBrimModified)}>
        <div className="mb-1 flex items-center justify-between text-[10px] uppercase tracking-wider text-[#64748b]">
          <span>{t("designerSummary.brim")}</span>
          {isBrimModified && (
            <span className="h-1.5 w-1.5 rounded-full bg-[#38bdf8]" />
          )}
        </div>
        <SelectControl
          ariaLabel={t("designerSummary.brim")}
          value={effectiveBrim}
          options={ensureOption(BRIM_PRESETS, effectiveBrim, brimLabel)}
          onChange={(val) =>
            onChangeOverrides({
              brimType: val === summary.brimType ? undefined : val,
            })
          }
          className="w-full py-1 text-xs"
        />
      </div>
    </div>
  );
};
