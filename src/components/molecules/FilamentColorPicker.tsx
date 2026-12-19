import React, { useEffect, useRef, useState } from "react";
import { RotateCcw } from "lucide-react";
import { useI18n } from "../../i18n/I18nContext";
import { ColorSwatch } from "../atoms/ColorSwatch";

const FILAMENT_PRESET_COLORS = [
  "#FFFFFF",
  "#F5F0E1",
  "#1A1A1A",
  "#6B7280",
  "#CBD5E1",
  "#DC2626",
  "#F97316",
  "#EAB308",
  "#22C55E",
  "#15803D",
  "#0D9488",
  "#2563EB",
  "#1E3A8A",
  "#9333EA",
  "#EC4899",
  "#78350F",
];

function normalizeHex(raw: string): string | null {
  const trimmed = raw.trim();
  const body = trimmed.startsWith("#") ? trimmed.slice(1) : trimmed;
  if (/^[0-9a-fA-F]{6}$/.test(body)) {
    return `#${body.toUpperCase()}`;
  }
  return null;
}

interface FilamentColorPickerProps {
  color: string;
  originalColor: string;
  isOverridden: boolean;
  ariaLabel: string;
  onChangeColor: (hex: string | undefined) => void;
}

export const FilamentColorPicker: React.FC<FilamentColorPickerProps> = ({
  color,
  originalColor,
  isOverridden,
  ariaLabel,
  onChangeColor,
}) => {
  const { t } = useI18n();
  const [open, setOpen] = useState(false);
  const normalizedCurrent = normalizeHex(color) ?? "#FFFFFF";
  const [hexDraft, setHexDraft] = useState(normalizedCurrent);
  const containerRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    setHexDraft(normalizedCurrent);
  }, [normalizedCurrent, open]);

  useEffect(() => {
    if (!open) return;

    const handlePointerDown = (event: MouseEvent) => {
      if (
        containerRef.current &&
        !containerRef.current.contains(event.target as Node)
      ) {
        setOpen(false);
      }
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpen(false);
      }
    };

    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);

  const applyColor = (raw: string) => {
    const normalized = normalizeHex(raw);
    if (!normalized) return;
    const origNorm = normalizeHex(originalColor);
    if (origNorm && normalized === origNorm) {
      onChangeColor(undefined);
    } else {
      onChangeColor(normalized);
    }
  };

  return (
    <div ref={containerRef} className="relative flex shrink-0 items-center">
      <button
        type="button"
        aria-label={ariaLabel}
        aria-expanded={open}
        title={ariaLabel}
        onClick={() => setOpen((prev) => !prev)}
        className={`flex cursor-pointer items-center justify-center rounded-full p-0.5 transition-all focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#38bdf8] ${
          isOverridden
            ? "ring-1 ring-[#38bdf8]"
            : "hover:ring-1 hover:ring-white/40"
        }`}
      >
        <ColorSwatch color={normalizedCurrent} label={normalizedCurrent} size="sm" />
      </button>

      {open && (
        <div
          role="dialog"
          aria-label={ariaLabel}
          className="absolute left-0 top-7 z-40 w-52 rounded-xl border border-[#2d3444] bg-[#161922] p-2.5 shadow-2xl"
        >
          <div className="grid grid-cols-8 gap-1.5">
            {FILAMENT_PRESET_COLORS.map((preset) => {
              const selected = normalizedCurrent === preset;
              return (
                <button
                  key={preset}
                  type="button"
                  title={preset}
                  aria-label={preset}
                  onClick={() => {
                    applyColor(preset);
                    setOpen(false);
                  }}
                  className={`h-5 w-5 cursor-pointer rounded-full border transition-transform hover:scale-110 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#38bdf8] ${
                    selected
                      ? "border-[#38bdf8] ring-2 ring-[#38bdf8]/50"
                      : "border-white/25"
                  }`}
                  style={{ backgroundColor: preset }}
                />
              );
            })}
          </div>

          <div className="mt-2.5 flex items-center gap-2 border-t border-[#252a36] pt-2">
            <label
              className="relative h-7 w-8 shrink-0 cursor-pointer overflow-hidden rounded-md border border-[#2d3444]"
              title={t("inspector.customColorLabel")}
            >
              <input
                type="color"
                aria-label={t("inspector.customColorLabel")}
                value={normalizedCurrent}
                onChange={(e) => applyColor(e.target.value)}
                className="absolute -inset-2 h-11 w-12 cursor-pointer border-0 bg-transparent p-0"
              />
            </label>
            <input
              type="text"
              aria-label={t("inspector.customColorLabel")}
              value={hexDraft}
              maxLength={7}
              onChange={(e) => {
                const next = e.target.value;
                setHexDraft(next);
                if (normalizeHex(next)) {
                  applyColor(next);
                }
              }}
              onBlur={() => {
                if (!normalizeHex(hexDraft)) {
                  setHexDraft(normalizedCurrent);
                }
              }}
              className="w-full rounded-md border border-[#2d3444] bg-[#0e1015] px-2 py-1 font-mono text-[11px] uppercase text-[#f1f5f9] focus:border-[#38bdf8] focus:outline-none"
            />
          </div>

          {isOverridden && (
            <button
              type="button"
              onClick={() => {
                onChangeColor(undefined);
                setOpen(false);
              }}
              className="mt-2 inline-flex w-full cursor-pointer items-center justify-center gap-1 rounded-md border border-[#2d3444] bg-[#111319] px-2 py-1 text-[11px] font-medium text-[#38bdf8] transition-colors hover:bg-[#1e2330]"
            >
              <RotateCcw className="h-3 w-3" />
              {t("inspector.resetColorButton")}
            </button>
          )}
        </div>
      )}
    </div>
  );
};
