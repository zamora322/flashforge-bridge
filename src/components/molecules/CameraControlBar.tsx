import React from "react";
import { RotateCw } from "lucide-react";
import { useI18n } from "../../i18n/I18nContext";
import type { CameraPreset } from "../../types/converter";

interface CameraControlBarProps {
  activePreset: CameraPreset;
  autoRotate: boolean;
  onSelectPreset: (preset: CameraPreset) => void;
  onToggleAutoRotate: () => void;
}

export const CameraControlBar: React.FC<CameraControlBarProps> = ({
  activePreset,
  autoRotate,
  onSelectPreset,
  onToggleAutoRotate,
}) => {
  const { t } = useI18n();

  const presets: { id: CameraPreset; label: string }[] = [
    { id: "perspective", label: t("viewport.perspective") },
    { id: "top", label: t("viewport.top") },
    { id: "front", label: t("viewport.front") },
  ];

  return (
    <div className="inline-flex items-center gap-1 rounded-xl border border-[#252a36] bg-[#111319]/95 p-1 shadow-[0_8px_30px_rgba(0,0,0,0.45)] backdrop-blur">
      {presets.map((p) => {
        const active = activePreset === p.id;
        return (
          <button
            key={p.id}
            type="button"
            onClick={() => onSelectPreset(p.id)}
            className={`cursor-pointer rounded-lg px-3 py-1.5 text-xs font-medium transition-all ${
              active
                ? "bg-[#3b82f6] text-white font-semibold"
                : "text-[#94a3b8] hover:text-[#f1f5f9]"
            }`}
          >
            {p.label}
          </button>
        );
      })}
      <div className="mx-1 h-4 w-px bg-[#252a36]" />
      <button
        type="button"
        onClick={onToggleAutoRotate}
        className={`inline-flex cursor-pointer items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition-all ${
          autoRotate
            ? "bg-[#3b82f6]/20 text-[#38bdf8]"
            : "text-[#94a3b8] hover:text-[#f1f5f9]"
        }`}
      >
        <RotateCw
          className={`h-3.5 w-3.5 ${autoRotate ? "animate-spin" : ""}`}
        />
        {t("viewport.autoRotate")}
      </button>
    </div>
  );
};
