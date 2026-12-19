import React, { Suspense } from "react";
import { useI18n } from "../../i18n/I18nContext";
import { AboutModal } from "../organisms/AboutModal";
import { HeaderBar } from "../organisms/HeaderBar";
import { FileQueuePanel } from "../organisms/FileQueuePanel";
import { InspectorPanel } from "../organisms/InspectorPanel";
import { PlateSelectorStrip } from "../organisms/PlateSelectorStrip";
import { DropZone } from "../molecules/DropZone";
import { BusyOverlay } from "../molecules/BusyOverlay";
import { CameraControlBar } from "../molecules/CameraControlBar";
import { UpdateBanner } from "../molecules/UpdateBanner";
import { WarningBanner } from "../molecules/WarningBanner";
import { AppLogo } from "../atoms/AppLogo";
import { Spinner } from "../atoms/Spinner";
import type {
  BusyState,
  CameraPreset,
  ConversionOptions,
  DesignerOverrides,
  FilamentOverride,
  PlateExportMode,
  PlateMeshPayload,
  PrinterProfileInfo,
  QueueItem,
  UpdateState,
} from "../../types/converter";

const PlateViewport3D = React.lazy(() =>
  import("../organisms/PlateViewport3D").then((m) => ({
    default: m.PlateViewport3D,
  }))
);

interface ConverterWorkspaceTemplateProps {
  items: QueueItem[];
  selectedItem: QueueItem | null;
  activePlateId: number;
  meshPayload: PlateMeshPayload | null;
  initializingCatalog: boolean;
  busyState: BusyState | null;
  loadingMesh: boolean;
  isBatchConverting: boolean;
  isDragging: boolean;
  globalError: string | null;
  statusBanner: string | null;
  catalog: PrinterProfileInfo | null;
  options: ConversionOptions;
  cameraPreset: CameraPreset;
  autoRotate: boolean;
  updateState: UpdateState;
  appVersion: string;
  aboutOpen: boolean;
  onAddFiles: () => void;
  onPickOutputDir: () => void;
  onClearOutputDir: () => void;
  onClearQueue: () => void;
  onImportLocale: () => void;
  onCheckUpdates: () => void;
  onInstallUpdate: () => void;
  onDismissUpdate: () => void;
  onOpenReleasesPage: () => void;
  onOpenAbout: () => void;
  onCloseAbout: () => void;
  onOpenExternalUrl: (url: string) => void;
  onSelectQueueItem: (id: string) => void;
  onRemoveQueueItem: (id: string) => void;
  onSelectPlate: (plateId: number) => void;
  onTogglePlateSelected: (plateId: number) => void;
  onSelectAllPlates: () => void;
  onSelectOnlyActivePlate: () => void;
  onChangePlateExportMode: (mode: PlateExportMode) => void;
  onChangeOptions: (patch: Partial<ConversionOptions>) => void;
  onChangeItemOverrides: (patch: Partial<DesignerOverrides>) => void;
  onResetItemOverrides: () => void;
  onChangeFilamentOverride: (
    slotIndex: number,
    patch: Partial<FilamentOverride>
  ) => void;
  onResetFilamentOverrides: () => void;
  filamentColorOverrides?: Record<number, string>;
  onConvertCurrent: () => void;
  onConvertAll: () => void;
  onRevealInFileManager: (path: string) => void;
  onOpenInSlicer: (path: string) => void;
  onSelectCameraPreset: (preset: CameraPreset) => void;
  onToggleAutoRotate: () => void;
}

export const ConverterWorkspaceTemplate: React.FC<
  ConverterWorkspaceTemplateProps
> = ({
  items,
  selectedItem,
  activePlateId,
  meshPayload,
  initializingCatalog,
  busyState,
  loadingMesh,
  isBatchConverting,
  isDragging,
  globalError,
  statusBanner,
  catalog,
  options,
  cameraPreset,
  autoRotate,
  updateState,
  appVersion,
  aboutOpen,
  onAddFiles,
  onPickOutputDir,
  onClearOutputDir,
  onClearQueue,
  onImportLocale,
  onCheckUpdates,
  onInstallUpdate,
  onDismissUpdate,
  onOpenReleasesPage,
  onOpenAbout,
  onCloseAbout,
  onOpenExternalUrl,
  onSelectQueueItem,
  onRemoveQueueItem,
  onSelectPlate,
  onTogglePlateSelected,
  onSelectAllPlates,
  onSelectOnlyActivePlate,
  onChangePlateExportMode,
  onChangeOptions,
  onChangeItemOverrides,
  onResetItemOverrides,
  onChangeFilamentOverride,
  onResetFilamentOverrides,
  filamentColorOverrides,
  onConvertCurrent,
  onConvertAll,
  onRevealInFileManager,
  onOpenInSlicer,
  onSelectCameraPreset,
  onToggleAutoRotate,
}) => {
  const { t } = useI18n();
  const activePlate = selectedItem?.inspect.plates.find(
    (p) => p.plateId === activePlateId
  );

  const selectedPrinter =
    catalog?.printers.find((p) => p.id === options.targetPrinterId) ??
    catalog?.printers[0];
  const printerName = selectedPrinter?.name ?? "Flashforge Creator 5";

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-[#0b0c10] text-[#f1f5f9]">
      <HeaderBar
        hasFiles={items.length > 0}
        outputDir={options.outputDir}
        checkingUpdates={updateState.status === "checking"}
        hasAvailableUpdate={
          updateState.status === "available" && Boolean(updateState.dismissed)
        }
        onAddFiles={onAddFiles}
        onPickOutputDir={onPickOutputDir}
        onClearOutputDir={onClearOutputDir}
        onClearQueue={onClearQueue}
        onImportLocale={onImportLocale}
        onCheckUpdates={onCheckUpdates}
        onOpenAbout={onOpenAbout}
      />

      <UpdateBanner
        updateState={updateState}
        onInstall={onInstallUpdate}
        onDismiss={onDismissUpdate}
        onRetry={onCheckUpdates}
        onOpenReleases={onOpenReleasesPage}
      />

      {globalError && (
        <div className="shrink-0 border-b border-[#252a36] bg-[#111319] px-5 py-2">
          <WarningBanner
            warning={{
              level: "error",
              code: "GLOBAL_ERROR",
              message: globalError,
            }}
          />
        </div>
      )}

      {statusBanner && (
        <div className="shrink-0 border-b border-[#252a36] bg-[#111319] px-5 py-2">
          <WarningBanner
            warning={{
              level: "info",
              code: "STATUS_INFO",
              message: statusBanner,
            }}
          />
        </div>
      )}

      {initializingCatalog ? (
        <main className="relative flex flex-1 flex-col items-center justify-center gap-4 p-8">
          <div
            className="pointer-events-none absolute inset-0"
            style={{
              background:
                "radial-gradient(circle at 50% 45%, rgba(59,130,246,0.12) 0%, rgba(11,12,16,0) 65%)",
            }}
          />
          <AppLogo size={52} />
          <div className="flex items-center gap-2.5 text-sm text-[#94a3b8]">
            <Spinner size="sm" ariaLabel={t("viewport.loadingAria")} />
            <span>{t("app.loadingProfiles")}</span>
          </div>
        </main>
      ) : !selectedItem ? (
        <main className="relative flex flex-1 items-center justify-center overflow-y-auto p-8">
          <div
            className="pointer-events-none absolute inset-0"
            style={{
              background:
                "radial-gradient(circle at 50% 45%, rgba(59,130,246,0.1) 0%, rgba(11,12,16,0) 65%)",
            }}
          />
          <div className="relative z-10 w-full max-w-2xl">
            <div className="mb-7 text-center">
              <h1 className="text-3xl font-bold tracking-tight text-[#f1f5f9] sm:text-4xl">
                {t("app.heroTitlePrefix")}{" "}
                <span className="text-[#38bdf8]">
                  {t("app.heroTitleHighlight", { printer: printerName })}
                </span>
              </h1>
              <p className="mt-3 text-sm leading-relaxed text-[#94a3b8]">
                {t("app.heroSubtitle", { printer: printerName })}
              </p>
            </div>

            {catalog && catalog.printers.length > 0 && (
              <div className="mb-5 flex flex-col items-center gap-2">
                <span className="text-xs font-medium text-[#94a3b8]">
                  {t("app.selectPrinterPrompt")}
                </span>
                <div className="inline-flex flex-wrap items-center justify-center gap-1 rounded-xl border border-[#252a36] bg-[#111319] p-1">
                  {catalog.printers.map((p) => {
                    const active = p.id === options.targetPrinterId;
                    const shortLabel = p.name.replace(/^Flashforge\s+/i, "");
                    return (
                      <button
                        key={p.id}
                        type="button"
                        onClick={() =>
                          void onChangeOptions({ targetPrinterId: p.id })
                        }
                        className={`cursor-pointer rounded-lg px-3 py-1.5 text-xs font-medium transition-all ${
                          active
                            ? "bg-[#3b82f6] font-semibold text-white shadow-[0_2px_10px_rgba(59,130,246,0.35)]"
                            : "text-[#94a3b8] hover:bg-[#171a22] hover:text-[#f1f5f9]"
                        }`}
                      >
                        {shortLabel}
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            <DropZone isDragging={isDragging} onSelectFiles={onAddFiles} />
          </div>
        </main>
      ) : (
        <div className="flex min-h-0 flex-1 flex-col">
          <FileQueuePanel
            items={items}
            selectedId={selectedItem.id}
            isBatchConverting={isBatchConverting}
            onSelect={onSelectQueueItem}
            onRemove={onRemoveQueueItem}
            onConvertAll={onConvertAll}
          />

          <div className="relative flex min-h-0 flex-1 flex-col lg:flex-row">
            <InspectorPanel
              item={selectedItem}
              activePlate={activePlate}
              catalog={catalog}
              options={options}
              onChangeOptions={onChangeOptions}
              onChangeItemOverrides={onChangeItemOverrides}
              onResetItemOverrides={onResetItemOverrides}
              onChangeFilamentOverride={onChangeFilamentOverride}
              onResetFilamentOverrides={onResetFilamentOverrides}
              onConvertCurrent={onConvertCurrent}
              onPickAnotherFile={onAddFiles}
              onRevealInFileManager={onRevealInFileManager}
              onOpenInSlicer={onOpenInSlicer}
            />

            <section className="relative flex min-h-0 flex-1 flex-col bg-[#0b0c10]">
              <div className="z-10 flex shrink-0 justify-center px-4 pt-4">
                <PlateSelectorStrip
                  plates={selectedItem.inspect.plates}
                  activePlateId={activePlateId}
                  selectedPlateIds={selectedItem.selectedPlateIds}
                  plateExportMode={selectedItem.plateExportMode}
                  onSelectPlate={onSelectPlate}
                  onTogglePlateSelected={onTogglePlateSelected}
                  onSelectAllPlates={onSelectAllPlates}
                  onSelectOnlyActivePlate={onSelectOnlyActivePlate}
                  onChangePlateExportMode={onChangePlateExportMode}
                />
              </div>

              <Suspense
                fallback={
                  <div className="flex flex-1 items-center justify-center">
                    <div className="flex items-center gap-2.5 rounded-xl border border-[#252a36] bg-[#111319] px-4 py-2.5 text-xs text-[#94a3b8]">
                      <Spinner
                        size="sm"
                        ariaLabel={t("viewport.loadingAria")}
                      />
                      {t("viewport.initializing")}
                    </div>
                  </div>
                }
              >
                <PlateViewport3D
                  meshPayload={meshPayload}
                  printerName={printerName}
                  loading={loadingMesh}
                  loadingLabel={t("viewport.loadingMesh")}
                  cameraPreset={cameraPreset}
                  autoRotate={autoRotate}
                  simplifiedBadgeLabel={t("viewport.optimizedPreview")}
                  filamentColorOverrides={filamentColorOverrides}
                  simplifiedBadgeTooltip={
                    meshPayload
                      ? t("viewport.optimizedPreviewTooltip", {
                          original:
                            meshPayload.originalTriangleCount.toLocaleString(),
                        })
                      : undefined
                  }
                />
              </Suspense>

              <div className="pointer-events-none absolute inset-x-0 bottom-5 z-10 flex justify-center">
                <div className="pointer-events-auto">
                  <CameraControlBar
                    activePreset={cameraPreset}
                    autoRotate={autoRotate}
                    onSelectPreset={onSelectCameraPreset}
                    onToggleAutoRotate={onToggleAutoRotate}
                  />
                </div>
              </div>
            </section>
          </div>

          {isDragging && (
            <div className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-[#0b0c10]/80 backdrop-blur-sm">
              <div className="rounded-2xl border-2 border-dashed border-[#38bdf8] bg-[#111319] px-10 py-8 text-center shadow-2xl">
                <div className="text-lg font-semibold text-[#38bdf8]">
                  {t("app.dropOverlayTitle")}
                </div>
                <div className="mt-1 text-xs text-[#94a3b8]">
                  {t("app.dropOverlaySubtitle")}
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      <BusyOverlay
        busy={busyState}
        stepLabel={
          busyState &&
          typeof busyState.total === "number" &&
          busyState.total > 1 &&
          typeof busyState.current === "number"
            ? t("busy.progressStep", {
                current: busyState.current,
                total: busyState.total,
              })
            : undefined
        }
        ariaLabel={t("viewport.loadingAria")}
      />

      <AboutModal
        open={aboutOpen}
        appVersion={appVersion}
        printers={catalog?.printers ?? []}
        checkingUpdates={updateState.status === "checking"}
        onClose={onCloseAbout}
        onCheckUpdates={onCheckUpdates}
        onOpenExternalUrl={onOpenExternalUrl}
      />
    </div>
  );
};
