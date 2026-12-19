import React from "react";
import { useI18n } from "../../i18n/I18nContext";
import { ColorSwatch } from "../atoms/ColorSwatch";
import { FilamentColorPicker } from "./FilamentColorPicker";
import type { FilamentInfo, FilamentOverride } from "../../types/converter";

interface FilamentChipProps {
  filament: FilamentInfo;
  isVirtualChangeSlot?: boolean;
  override?: FilamentOverride;
  availableMaterials?: string[];
  onChangeColor?: (hex: string | undefined) => void;
  onChangeMaterial?: (material: string | undefined) => void;
}

export const FilamentChip: React.FC<FilamentChipProps> = ({
  filament,
  isVirtualChangeSlot = false,
  override,
  availableMaterials,
  onChangeColor,
  onChangeMaterial,
}) => {
  const { t } = useI18n();

  const effectiveColor = override?.color ?? filament.color;
  const effectiveMaterial = override?.material ?? filament.material;
  const isColorOverridden =
    Boolean(override?.color) &&
    override!.color!.toUpperCase() !== filament.color.toUpperCase();
  const isMaterialOverridden =
    Boolean(override?.material) &&
    override!.material!.toUpperCase() !== filament.material.toUpperCase();

  const materialOptions: string[] = [];
  if (availableMaterials && availableMaterials.length > 0) {
    if (
      !availableMaterials.some(
        (m) => m.toUpperCase() === filament.material.toUpperCase()
      )
    ) {
      materialOptions.push(filament.material);
    }
    for (const m of availableMaterials) {
      if (!materialOptions.some((x) => x.toUpperCase() === m.toUpperCase())) {
        materialOptions.push(m);
      }
    }
  } else {
    materialOptions.push(filament.material);
  }

  return (
    <div
      title={
        isMaterialOverridden
          ? t("inspector.materialOverriddenHint", {
              material: effectiveMaterial,
            })
          : `${filament.sourceProfile} -> ${filament.mappedProfile}`
      }
      className={`flex items-center justify-between gap-2 rounded-lg border px-2.5 py-1.5 text-xs transition-colors ${
        isColorOverridden || isMaterialOverridden
          ? "border-[#38bdf8]/45 bg-[#111722]"
          : "border-[#252a36] bg-[#111319]"
      }`}
    >
      <div className="flex min-w-0 items-center gap-2">
        {onChangeColor ? (
          <FilamentColorPicker
            color={effectiveColor}
            originalColor={filament.color}
            isOverridden={isColorOverridden}
            ariaLabel={t("inspector.changeColorAria", { index: filament.index })}
            onChangeColor={onChangeColor}
          />
        ) : (
          <ColorSwatch color={effectiveColor} label={effectiveColor} size="sm" />
        )}
        <span className="shrink-0 font-semibold text-[#f1f5f9]">
          #{filament.index}
        </span>
        {onChangeMaterial ? (
          <select
            aria-label={t("inspector.changeMaterialAria", {
              index: filament.index,
            })}
            value={
              materialOptions.find(
                (m) => m.toUpperCase() === effectiveMaterial.toUpperCase()
              ) ?? effectiveMaterial
            }
            onChange={(e) => {
              const next = e.target.value;
              if (next.toUpperCase() === filament.material.toUpperCase()) {
                onChangeMaterial(undefined);
              } else {
                onChangeMaterial(next);
              }
            }}
            className={`cursor-pointer rounded border px-1.5 py-0.5 text-[11px] font-semibold transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[#38bdf8] ${
              isMaterialOverridden
                ? "border-[#38bdf8]/50 bg-[#0c1a2e] text-[#7dd3fc]"
                : "border-[#252a36] bg-[#0e1015] text-[#f1f5f9] hover:border-[#3b4459]"
            }`}
          >
            {materialOptions.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
        ) : (
          <span className="font-semibold text-[#f1f5f9]">
            {effectiveMaterial}
          </span>
        )}
        {isVirtualChangeSlot && (
          <span className="shrink-0 rounded bg-[#3b82f6]/18 px-1.5 py-0.5 text-[10px] font-medium text-[#60a5fa]">
            {t("inspector.swapSlotTag")}
          </span>
        )}
      </div>
      <span
        className={`truncate text-[11px] ${
          isMaterialOverridden ? "text-[#7dd3fc]" : "text-[#94a3b8]"
        }`}
      >
        {isMaterialOverridden
          ? t("inspector.materialOverriddenHint", {
              material: effectiveMaterial,
            })
          : filament.mappedProfile}
      </span>
    </div>
  );
};
