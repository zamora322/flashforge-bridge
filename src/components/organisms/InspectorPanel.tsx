import React from "react";
import {
  CheckCircle2,
  ExternalLink,
  FolderSearch,
  Play,
  RotateCcw,
  Upload,
} from "lucide-react";
import { useI18n } from "../../i18n/I18nContext";
import { Badge } from "../atoms/Badge";
import { Button } from "../atoms/Button";
import { SelectControl } from "../atoms/SelectControl";
import { Spinner } from "../atoms/Spinner";
import { ToggleSwitch } from "../atoms/ToggleSwitch";
import { DesignerSummaryGrid } from "../molecules/DesignerSummaryGrid";
import { FilamentChip } from "../molecules/FilamentChip";
import { SettingRow } from "../molecules/SettingRow";
import { WarningBanner } from "../molecules/WarningBanner";
import type {
  BedType,
  ConversionOptions,
  DesignerOverrides,
  FilamentBrand,
  FilamentOverride,
  PlateInfo,
  PrinterProfileInfo,
  QueueItem,
} from "../../types/converter";

interface InspectorPanelProps {
  item: QueueItem;
  activePlate: PlateInfo | undefined;
  catalog: PrinterProfileInfo | null;
  options: ConversionOptions;
  onChangeOptions: (patch: Partial<ConversionOptions>) => void;
  onChangeItemOverrides: (patch: Partial<DesignerOverrides>) => void;
  onResetItemOverrides: () => void;
  onChangeFilamentOverride: (
    slotIndex: number,
    patch: Partial<FilamentOverride>
  ) => void;
  onResetFilamentOverrides: () => void;
  onConvertCurrent: () => void;
  onPickAnotherFile: () => void;
  onRevealInFileManager: (path: string) => void;
  onOpenInSlicer: (path: string) => void;
}

export const InspectorPanel: React.FC<InspectorPanelProps> = ({
  item,
  activePlate,
  catalog,
  options,
  onChangeOptions,
  onChangeItemOverrides,
  onResetItemOverrides,
  onChangeFilamentOverride,
  onResetFilamentOverrides,
  onConvertCurrent,
  onPickAnotherFile,
  onRevealInFileManager,
  onOpenInSlicer,
}) => {
  const { t } = useI18n();
  const { inspect, status, result, errorMessage } = item;
  const dims = activePlate?.dimensions;
  const rawMinMargin = dims ? Math.min(dims.marginXMm, dims.marginYMm) : 0;
  const minMargin = Number.isFinite(rawMinMargin)
    ? rawMinMargin.toFixed(1)
    : "0.0";

  const plateDisplayName = activePlate
    ? /^Plate \d+$/i.test(activePlate.name)
      ? t("plates.plateNumber", { number: activePlate.plateId })
      : activePlate.name
    : t("plates.plateNumber", { number: 1 });

  const printerSpec =
    catalog?.printers.find((p) => p.id === options.targetPrinterId) ??
    catalog?.printers[0];

  const printerName = printerSpec?.name ?? "Flashforge Creator 5";
  const shortPrinterName = printerName.replace(/^Flashforge\s+/i, "");

  const printerOptions = (
    catalog?.printers ?? [
      {
        id: "creator5",
        name: "Flashforge Creator 5",
      },
    ]
  ).map((p) => ({
    value: p.id,
    label: p.name.replace(/^Flashforge\s+/i, ""),
  }));

  const nozzleOptions = (
    printerSpec?.nozzles ?? ["0.25", "0.4", "0.6", "0.8"]
  ).map((n) => ({
    value: n,
    label: `${n} mm`,
  }));

  const bedIds: BedType[] = ["textured_pei", "smooth_pei", "cool_plate"];
  const bedOptions = (
    catalog?.bedTypes ?? bedIds.map((id) => ({ id, label: id, slicerName: "" }))
  ).map((b) => {
    const key = `bedTypes.${b.id}`;
    const translated = t(key);
    return {
      value: b.id,
      label: translated === key ? b.label : translated,
    };
  });

  const brandOptions = [
    { value: "generic", label: t("inspector.filamentBrandGeneric") },
    { value: "flashforge", label: t("inspector.filamentBrandFlashforge") },
  ];

  const isConverting = status === "converting";
  const supportsMultiColor = printerSpec?.supportsMultiColorHardware ?? true;

  return (
    <aside className="flex h-full w-full flex-col gap-4 overflow-y-auto border-r border-[#252a36] bg-[#0e1015] p-5 lg:w-[370px] lg:shrink-0">
      <div>
        <div className="flex items-center justify-between gap-2">
          <Badge tone="accent">{t("inspector.previewBadge")}</Badge>
          <span className="text-[11px] text-[#64748b]">
            {t("inspector.sourceLabel", {
              printer: inspect.sourcePrinter,
              nozzle: inspect.sourceNozzle,
            })}
          </span>
        </div>

        <h1 className="mt-2.5 text-xl font-bold leading-snug text-[#f1f5f9]">
          {inspect.modelTitle}
        </h1>
        <p className="mt-0.5 text-xs text-[#94a3b8]">
          {t("inspector.designerLabel", {
            designer: inspect.designer,
            fileName: inspect.fileName,
          })}
        </p>

        {dims && (
          <div className="mt-3 flex items-start gap-2 text-xs leading-relaxed">
            <span
              className={`mt-1.5 h-2 w-2 shrink-0 rounded-full ${
                dims.fitsBed ? "bg-[#34d399]" : "bg-[#f87171]"
              }`}
            />
            <span className={dims.fitsBed ? "text-[#cbd5e1]" : "text-[#fca5a5]"}>
              {dims.fitsBed
                ? t("inspector.fitsBed", {
                    plateName: plateDisplayName,
                    printer: shortPrinterName,
                    margin: minMargin,
                  })
                : t("inspector.exceedsBed", {
                    plateName: plateDisplayName,
                    printer: shortPrinterName,
                    width: dims.widthMm.toFixed(1),
                    depth: dims.depthMm.toFixed(1),
                    height: dims.heightMm.toFixed(1),
                  })}
            </span>
          </div>
        )}
      </div>

      <Button
        size="lg"
        className="w-full"
        disabled={isConverting}
        onClick={onConvertCurrent}
      >
        {isConverting ? (
          <>
            <Spinner size="sm" ariaLabel={t("viewport.loadingAria")} />
            {t("inspector.convertingButton", { printer: shortPrinterName })}
          </>
        ) : (
          <>
            <Play className="h-4 w-4 fill-current" />
            {t("inspector.convertButton", { printer: shortPrinterName })}
          </>
        )}
      </Button>

      {result && status === "done" && (
        <div className="rounded-xl border border-[#34d399]/35 bg-[#34d399]/10 p-3">
          <div className="flex items-center gap-2 text-xs font-semibold text-[#34d399]">
            <CheckCircle2 className="h-4 w-4 shrink-0" />
            {result.outputPaths.length > 1
              ? t("inspector.conversionDoneSplitTitle", {
                  count: result.outputPaths.length,
                })
              : t("inspector.conversionDoneTitle", {
                  fileName: result.outputFileName,
                })}
          </div>
          <p className="mt-1 text-[11px] text-[#c7efe0]">
            {t("inspector.conversionDoneSummary", {
              profile: result.appliedProcessProfile,
              filaments: result.filamentCountFinal,
              settings: result.preservedSettingsCount,
            })}
            {result.recentered ? t("inspector.recenteredTag") : ""}
          </p>
          {result.outputPaths.length > 1 && (
            <div className="mt-1.5 flex flex-wrap gap-1">
              {result.outputPaths.map((p) => {
                const name = p.split(/[/\\]/).pop() ?? p;
                return (
                  <span
                    key={p}
                    className="rounded bg-[#0b0c10]/60 px-1.5 py-0.5 text-[10px] text-[#a7f3d0]"
                  >
                    {name}
                  </span>
                );
              })}
            </div>
          )}
          <div className="mt-2.5 flex gap-2">
            <Button
              variant="secondary"
              size="sm"
              className="flex-1"
              onClick={() => onRevealInFileManager(result.outputPath)}
            >
              <FolderSearch className="h-3.5 w-3.5" />
              {t("inspector.showInFolder")}
            </Button>
            <Button
              variant="primary"
              size="sm"
              className="flex-1"
              onClick={() => onOpenInSlicer(result.outputPath)}
            >
              <ExternalLink className="h-3.5 w-3.5" />
              {t("inspector.openInSlicer")}
            </Button>
          </div>
        </div>
      )}

      {errorMessage && status === "error" && (
        <WarningBanner
          warning={{
            level: "error",
            code: "CONVERSION_ERROR",
            message: errorMessage,
          }}
        />
      )}

      <div className="rounded-xl border border-[#252a36] bg-[#111319] px-3.5 py-1">
        <SettingRow
          label={t("inspector.printerLabel")}
          control={
            <SelectControl
              ariaLabel={t("inspector.printerLabel")}
              value={options.targetPrinterId}
              options={printerOptions}
              onChange={(val) => onChangeOptions({ targetPrinterId: val })}
            />
          }
        />
        <SettingRow
          label={t("inspector.nozzleLabel")}
          control={
            <SelectControl
              ariaLabel={t("inspector.nozzleLabel")}
              value={options.nozzleDiameter}
              options={nozzleOptions}
              onChange={(val) => onChangeOptions({ nozzleDiameter: val })}
            />
          }
        />
        <SettingRow
          label={t("inspector.bedSurfaceLabel")}
          control={
            <SelectControl
              ariaLabel={t("inspector.bedSurfaceLabel")}
              value={options.bedType}
              options={bedOptions}
              onChange={(val) => onChangeOptions({ bedType: val as BedType })}
            />
          }
        />
        <SettingRow
          label={t("inspector.filamentProfileLabel")}
          control={
            <SelectControl
              ariaLabel={t("inspector.filamentProfileLabel")}
              value={options.filamentBrand}
              options={brandOptions}
              onChange={(val) =>
                onChangeOptions({ filamentBrand: val as FilamentBrand })
              }
            />
          }
        />
        <SettingRow
          label={t("inspector.recenterLabel")}
          hint={t("inspector.recenterHint")}
          control={
            <ToggleSwitch
              ariaLabel={t("inspector.recenterLabel")}
              checked={options.recenterIfDifferentBed}
              onChange={(checked) =>
                onChangeOptions({ recenterIfDifferentBed: checked })
              }
            />
          }
        />
      </div>

      <div>
        <div className="mb-2 flex items-center justify-between gap-2">
          <span className="text-xs font-semibold text-[#f1f5f9]">
            {t("inspector.colorsHeading", { count: inspect.filaments.length })}
          </span>
          <div className="flex items-center gap-1.5">
            {Object.values(item.filamentOverrides).some(
              (ov) => ov.color !== undefined || ov.material !== undefined
            ) && (
              <button
                type="button"
                onClick={onResetFilamentOverrides}
                className="inline-flex cursor-pointer items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] font-medium text-[#38bdf8] transition-colors hover:bg-[#171a22]"
              >
                <RotateCcw className="h-3 w-3" />
                {t("inspector.resetFilamentsButton")}
              </button>
            )}
            {supportsMultiColor && inspect.hasMultiColorOverflow && (
              <Badge tone="accent">{t("inspector.filamentChangeBadge")}</Badge>
            )}
            {!supportsMultiColor && inspect.filaments.length > 1 && (
              <Badge tone="warning">{t("inspector.singleExtruderBadge")}</Badge>
            )}
          </div>
        </div>
        <div className="flex flex-col gap-1.5">
          {inspect.filaments.map((f) => (
            <FilamentChip
              key={f.index}
              filament={f}
              isVirtualChangeSlot={supportsMultiColor && f.index > 4}
              override={item.filamentOverrides[f.index]}
              availableMaterials={printerSpec?.supportedMaterials}
              onChangeColor={(hex) =>
                onChangeFilamentOverride(f.index, { color: hex })
              }
              onChangeMaterial={(material) =>
                onChangeFilamentOverride(f.index, { material })
              }
            />
          ))}
        </div>
      </div>

      <div>
        <div className="mb-2 flex items-center justify-between gap-2">
          <span className="text-xs font-semibold text-[#f1f5f9]">
            {t("inspector.designerSettingsHeading")}
          </span>
          {Object.values(item.designerOverrides).some(
            (v) => v !== undefined
          ) && (
            <button
              type="button"
              onClick={onResetItemOverrides}
              className="inline-flex cursor-pointer items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] font-medium text-[#38bdf8] transition-colors hover:bg-[#171a22]"
            >
              <RotateCcw className="h-3 w-3" />
              {t("designerSummary.resetButton")}
            </button>
          )}
        </div>
        <DesignerSummaryGrid
          summary={inspect.designerSettings}
          overrides={item.designerOverrides}
          onChangeOverrides={onChangeItemOverrides}
        />
      </div>

      {inspect.warnings.length > 0 && (
        <div className="flex flex-col gap-2">
          {inspect.warnings.map((w, idx) => (
            <WarningBanner key={`${w.code}-${idx}`} warning={w} />
          ))}
        </div>
      )}

      <div className="mt-auto pt-2">
        <Button
          variant="ghost"
          size="sm"
          className="w-full justify-center"
          onClick={onPickAnotherFile}
        >
          <Upload className="h-3.5 w-3.5" />
          {t("inspector.pickAnotherFile")}
        </Button>
      </div>
    </aside>
  );
};
