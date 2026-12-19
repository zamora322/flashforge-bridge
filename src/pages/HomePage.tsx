import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { Update } from "@tauri-apps/plugin-updater";
import { useI18n } from "../i18n/I18nContext";
import { ConverterWorkspaceTemplate } from "../components/templates/ConverterWorkspaceTemplate";
import { tauriClient } from "../services/tauriClient";
import {
  checkForUpdate,
  installUpdate,
  openExternalUrl,
  openReleasesPage,
} from "../services/updaterClient";
import type {
  BusyState,
  CameraPreset,
  ConversionOptions,
  DesignerOverrides,
  FilamentOverride,
  FilamentOverridePayload,
  InspectResult,
  PlateExportMode,
  PlateMeshPayload,
  PrinterProfileInfo,
  QueueItem,
  UpdateState,
} from "../types/converter";

function buildItemConversionOptions(
  baseOptions: ConversionOptions,
  item: QueueItem
): ConversionOptions {
  const hasOverrides = Object.values(item.designerOverrides).some(
    (v) => v !== undefined
  );
  const filamentOverrides: FilamentOverridePayload[] = [];
  for (const [key, ov] of Object.entries(item.filamentOverrides)) {
    const index = Number(key);
    if (!Number.isInteger(index) || index < 1) continue;
    if (ov.color !== undefined || ov.material !== undefined) {
      filamentOverrides.push({
        index,
        ...(ov.color !== undefined ? { color: ov.color } : {}),
        ...(ov.material !== undefined ? { material: ov.material } : {}),
      });
    }
  }
  filamentOverrides.sort((a, b) => a.index - b.index);
  return {
    ...baseOptions,
    selectedPlateIds:
      item.selectedPlateIds.length > 0 ? item.selectedPlateIds : undefined,
    plateExportMode: item.plateExportMode,
    designerOverrides: hasOverrides ? item.designerOverrides : undefined,
    filamentOverrides:
      filamentOverrides.length > 0 ? filamentOverrides : undefined,
  };
}

const STORAGE_PRINTER_KEY = "ffbridge_printer_id";

function getInitialPrinterId(): string {
  try {
    return localStorage.getItem(STORAGE_PRINTER_KEY) || "creator5";
  } catch {
    return "creator5";
  }
}

function extractFileName(filePath: string): string {
  const parts = filePath.split(/[/\\]/);
  return parts[parts.length - 1] || filePath;
}

const DEFAULT_OPTIONS: ConversionOptions = {
  targetPrinterId: getInitialPrinterId(),
  nozzleDiameter: "0.4",
  bedType: "textured_pei",
  filamentBrand: "generic",
  recenterIfDifferentBed: true,
  outputDir: null,
};

export const HomePage: React.FC = () => {
  const { t, importLocaleJson } = useI18n();
  const [catalog, setCatalog] = useState<PrinterProfileInfo | null>(null);
  const [initializingCatalog, setInitializingCatalog] = useState(true);
  const [options, setOptions] = useState<ConversionOptions>(DEFAULT_OPTIONS);
  const [items, setItems] = useState<QueueItem[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [activePlateId, setActivePlateId] = useState<number>(1);
  const [meshPayload, setMeshPayload] = useState<PlateMeshPayload | null>(null);

  const [busyState, setBusyState] = useState<BusyState | null>(null);
  const [loadingMesh, setLoadingMesh] = useState(false);
  const [isBatchConverting, setIsBatchConverting] = useState(false);
  const [isDragging, setIsDragging] = useState(false);
  const [globalError, setGlobalError] = useState<string | null>(null);
  const [statusBanner, setStatusBanner] = useState<string | null>(null);

  const [cameraPreset, setCameraPreset] = useState<CameraPreset>("perspective");
  const [autoRotate, setAutoRotate] = useState(false);
  const [updateState, setUpdateState] = useState<UpdateState>({ status: "idle" });
  const [aboutOpen, setAboutOpen] = useState(false);
  const [appVersion, setAppVersion] = useState("0.4.0");

  const meshCacheRef = useRef<Map<string, PlateMeshPayload>>(new Map());
  const optionsRef = useRef(options);
  optionsRef.current = options;
  const busyRef = useRef(false);
  const pendingUpdateRef = useRef<Update | null>(null);
  const updateBusyRef = useRef(false);
  const upToDateTimerRef = useRef<number | null>(null);

  const selectedItem = items.find((i) => i.id === selectedId) ?? null;

  const getShortPrinterName = useCallback(
    (printerId: string) => {
      const found = catalog?.printers.find((p) => p.id === printerId);
      return (found?.name ?? "Flashforge Creator 5").replace(
        /^Flashforge\s+/i,
        ""
      );
    },
    [catalog]
  );

  useEffect(() => {
    getVersion()
      .then((ver) => setAppVersion(ver))
      .catch(() => {});
  }, []);

  useEffect(() => {
    tauriClient
      .getProfileCatalog()
      .then((cat) => {
        setCatalog(cat);
        // Asegurar que el ID guardado exista en el catalogo
        if (
          cat.printers.length > 0 &&
          !cat.printers.some((p) => p.id === optionsRef.current.targetPrinterId)
        ) {
          setOptions((prev) => ({ ...prev, targetPrinterId: cat.printers[0].id }));
        }
      })
      .catch((err) => setGlobalError(String(err)))
      .finally(() => setInitializingCatalog(false));
  }, []);

  const handleCheckUpdates = useCallback(
    async (silent = false) => {
      if (updateBusyRef.current) return;

      if (!silent && pendingUpdateRef.current) {
        setUpdateState({
          status: "available",
          version: pendingUpdateRef.current.version,
          notes: pendingUpdateRef.current.body ?? undefined,
          dismissed: false,
        });
        return;
      }

      updateBusyRef.current = true;
      if (!silent) {
        setUpdateState({ status: "checking" });
      }

      try {
        const found = await checkForUpdate();
        if (found) {
          pendingUpdateRef.current = found;
          setUpdateState({
            status: "available",
            version: found.version,
            notes: found.body ?? undefined,
            dismissed: false,
          });
        } else {
          pendingUpdateRef.current = null;
          setUpdateState({ status: "idle" });
          if (!silent) {
            setStatusBanner(t("updater.upToDate"));
            if (upToDateTimerRef.current !== null) {
              window.clearTimeout(upToDateTimerRef.current);
            }
            upToDateTimerRef.current = window.setTimeout(() => {
              setStatusBanner(null);
              upToDateTimerRef.current = null;
            }, 4000);
          }
        }
      } catch (err) {
        if (silent) {
          setUpdateState({ status: "idle" });
        } else {
          setUpdateState({
            status: "error",
            errorMessage: err instanceof Error ? err.message : String(err),
            dismissed: false,
          });
        }
      } finally {
        updateBusyRef.current = false;
      }
    },
    [t]
  );

  const handleInstallUpdate = useCallback(async () => {
    const update = pendingUpdateRef.current;
    if (!update || updateBusyRef.current) return;

    updateBusyRef.current = true;
    setUpdateState({
      status: "downloading",
      version: update.version,
      downloadedBytes: 0,
    });

    try {
      await installUpdate(update, (info) => {
        setUpdateState({
          status: info.phase,
          version: update.version,
          downloadedBytes: info.downloadedBytes,
          totalBytes: info.totalBytes,
          progressPercent: info.progressPercent,
        });
      });
    } catch (err) {
      setUpdateState({
        status: "error",
        version: update.version,
        errorMessage: err instanceof Error ? err.message : String(err),
        dismissed: false,
      });
    } finally {
      updateBusyRef.current = false;
    }
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void handleCheckUpdates(true);
    }, 2500);
    return () => {
      window.clearTimeout(timer);
      if (upToDateTimerRef.current !== null) {
        window.clearTimeout(upToDateTimerRef.current);
      }
    };
  }, [handleCheckUpdates]);

  const loadFiles = useCallback(
    async (paths: string[]) => {
      if (busyRef.current) return;
      const valid = paths.filter((p) => p.toLowerCase().endsWith(".3mf"));
      if (valid.length === 0) {
        setGlobalError(t("errors.onlyThreeMf"));
        return;
      }

      busyRef.current = true;
      setGlobalError(null);
      setStatusBanner(null);
      try {
        const inspected: InspectResult[] = [];
        for (let i = 0; i < valid.length; i++) {
          const filePath = valid[i];
          setBusyState({
            kind: "inspecting",
            title:
              valid.length > 1
                ? t("busy.analyzingMultipleTitle")
                : t("busy.analyzingTitle"),
            fileName: extractFileName(filePath),
            subtitle: t("busy.pleaseWait"),
            current: i + 1,
            total: valid.length,
          });
          const batch = await tauriClient.inspectFiles(
            [filePath],
            optionsRef.current
          );
          inspected.push(...batch);
        }

        setItems((prev) => {
          const map = new Map(prev.map((it) => [it.filePath, it]));
          for (const res of inspected) {
            const existing = map.get(res.filePath);
            map.set(res.filePath, {
              id: res.filePath,
              filePath: res.filePath,
              status: "pending",
              inspect: res,
              selectedPlateIds:
                existing?.selectedPlateIds ??
                res.plates.map((p) => p.plateId),
              plateExportMode: existing?.plateExportMode ?? "single_file",
              designerOverrides: existing?.designerOverrides ?? {},
              filamentOverrides: existing?.filamentOverrides ?? {},
            });
          }
          return Array.from(map.values());
        });
        if (inspected.length > 0) {
          const first = inspected[0];
          setSelectedId(first.filePath);
          setActivePlateId(first.plates[0]?.plateId ?? 1);
        }
      } catch (err) {
        setGlobalError(t("errors.inspectFailed", { error: String(err) }));
      } finally {
        busyRef.current = false;
        setBusyState(null);
      }
    },
    [t]
  );

  // Escuchar Drag & Drop nativo de Tauri v2
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "over" || event.payload.type === "enter") {
          setIsDragging(true);
        } else if (event.payload.type === "leave") {
          setIsDragging(false);
        } else if (event.payload.type === "drop") {
          setIsDragging(false);
          if (event.payload.paths.length > 0) {
            void loadFiles(event.payload.paths);
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {
        // Ignorar si se ejecuta fuera de contexto Tauri (ej. preview web)
      });

    return () => {
      if (unlisten) unlisten();
    };
  }, [loadFiles]);

  // Cargar geometria 3D de la placa activa (con cache por impresora, placa y re-centrado)
  useEffect(() => {
    if (!selectedItem) {
      setMeshPayload(null);
      return;
    }
    const cacheKey = `${selectedItem.filePath}::${activePlateId}::${options.targetPrinterId}::${options.recenterIfDifferentBed}`;
    const cached = meshCacheRef.current.get(cacheKey);
    if (cached) {
      setMeshPayload(cached);
      return;
    }

    let cancelled = false;
    setLoadingMesh(true);
    tauriClient
      .getPlateMesh(selectedItem.filePath, activePlateId, options)
      .then((payload) => {
        if (cancelled) return;
        meshCacheRef.current.set(cacheKey, payload);
        setMeshPayload(payload);
      })
      .catch((err) => {
        if (!cancelled) {
          setGlobalError(t("errors.meshFailed", { error: String(err) }));
        }
      })
      .finally(() => {
        if (!cancelled) setLoadingMesh(false);
      });

    return () => {
      cancelled = true;
    };
  }, [
    selectedItem?.filePath,
    activePlateId,
    options.targetPrinterId,
    options.recenterIfDifferentBed,
    t,
  ]);

  const handleAddFiles = async () => {
    try {
      const picked = await tauriClient.pickThreeMfFiles();
      if (picked.length > 0) {
        await loadFiles(picked);
      }
    } catch (err) {
      setGlobalError(String(err));
    }
  };

  const handlePickOutputDir = async () => {
    try {
      const dir = await tauriClient.pickOutputDirectory();
      if (dir) {
        setOptions((prev) => ({ ...prev, outputDir: dir }));
      }
    } catch (err) {
      setGlobalError(String(err));
    }
  };

  const handleImportLocale = async () => {
    setGlobalError(null);
    setStatusBanner(null);
    try {
      const filePath = await tauriClient.pickLocaleFile();
      if (!filePath) return;
      const rawJson = await tauriClient.readLocaleFile(filePath);
      const imported = importLocaleJson(rawJson);
      setStatusBanner(
        t("language.importSuccess", { name: imported.nativeName })
      );
    } catch {
      setGlobalError(t("language.importErrorInvalid"));
    }
  };

  const handleChangeOptions = async (patch: Partial<ConversionOptions>) => {
    if (busyRef.current) return;
    const next = { ...options, ...patch };

    if (patch.targetPrinterId !== undefined) {
      try {
        localStorage.setItem(STORAGE_PRINTER_KEY, patch.targetPrinterId);
      } catch {
        // Ignorar si almacenamiento esta bloqueado
      }
      const targetSpec = catalog?.printers.find(
        (p) => p.id === patch.targetPrinterId
      );
      if (
        targetSpec &&
        !targetSpec.nozzles.includes(next.nozzleDiameter)
      ) {
        next.nozzleDiameter = targetSpec.nozzles.includes("0.4")
          ? "0.4"
          : (targetSpec.nozzles[0] ?? "0.4");
      }
    }

    setOptions(next);

    if (
      items.length > 0 &&
      (patch.targetPrinterId !== undefined ||
        patch.filamentBrand !== undefined ||
        patch.nozzleDiameter !== undefined ||
        patch.recenterIfDifferentBed !== undefined)
    ) {
      busyRef.current = true;
      try {
        const refreshed: InspectResult[] = [];
        for (let i = 0; i < items.length; i++) {
          const it = items[i];
          setBusyState({
            kind: "refreshing",
            title: t("busy.updatingTitle"),
            fileName: it.inspect.fileName,
            subtitle: t("busy.pleaseWait"),
            current: i + 1,
            total: items.length,
          });
          const res = await tauriClient.inspectFiles([it.filePath], next);
          refreshed.push(...res);
        }
        const byPath = new Map(refreshed.map((r) => [r.filePath, r]));
        setItems((prev) =>
          prev.map((it) => ({
            ...it,
            status:
              patch.targetPrinterId !== undefined ? "pending" : it.status,
            result:
              patch.targetPrinterId !== undefined ? undefined : it.result,
            inspect: byPath.get(it.filePath) ?? it.inspect,
          }))
        );
      } catch {
        // Mantener inspeccion actual si falla un refresco
      } finally {
        busyRef.current = false;
        setBusyState(null);
      }
    }
  };

  const handleConvertCurrent = async () => {
    if (!selectedItem || busyRef.current) return;
    busyRef.current = true;
    const targetId = selectedItem.id;
    const shortPrinter = getShortPrinterName(options.targetPrinterId);
    setBusyState({
      kind: "converting",
      title: t("busy.convertingTitle", { printer: shortPrinter }),
      fileName: selectedItem.inspect.fileName,
      subtitle: t("busy.pleaseWait"),
      current: 1,
      total: 1,
    });
    setItems((prev) =>
      prev.map((it) =>
        it.id === targetId
          ? { ...it, status: "converting", errorMessage: undefined }
          : it
      )
    );

    try {
      const res = await tauriClient.convertFile(
        selectedItem.filePath,
        buildItemConversionOptions(options, selectedItem)
      );
      setItems((prev) =>
        prev.map((it) =>
          it.id === targetId ? { ...it, status: "done", result: res } : it
        )
      );
    } catch (err) {
      setItems((prev) =>
        prev.map((it) =>
          it.id === targetId
            ? { ...it, status: "error", errorMessage: String(err) }
            : it
        )
      );
    } finally {
      busyRef.current = false;
      setBusyState(null);
    }
  };

  const handleConvertAll = async () => {
    if (items.length === 0 || busyRef.current) return;
    busyRef.current = true;
    setIsBatchConverting(true);
    const shortPrinter = getShortPrinterName(options.targetPrinterId);
    setItems((prev) =>
      prev.map((it) => ({
        ...it,
        status: "converting",
        errorMessage: undefined,
      }))
    );

    try {
      for (let i = 0; i < items.length; i++) {
        const item = items[i];
        setBusyState({
          kind: "converting",
          title: t("busy.convertingTitle", { printer: shortPrinter }),
          fileName: item.inspect.fileName,
          subtitle: t("busy.pleaseWait"),
          current: i + 1,
          total: items.length,
        });
        try {
          const res = await tauriClient.convertFile(
            item.filePath,
            buildItemConversionOptions(options, item)
          );
          setItems((prev) =>
            prev.map((it) =>
              it.id === item.id ? { ...it, status: "done", result: res } : it
            )
          );
        } catch (err) {
          setItems((prev) =>
            prev.map((it) =>
              it.id === item.id
                ? { ...it, status: "error", errorMessage: String(err) }
                : it
            )
          );
        }
      }
    } finally {
      busyRef.current = false;
      setBusyState(null);
      setIsBatchConverting(false);
    }
  };

  const handleTogglePlateSelected = (plateId: number) => {
    if (!selectedItem) return;
    const targetId = selectedItem.id;
    setItems((prev) =>
      prev.map((it) => {
        if (it.id !== targetId) return it;
        const exists = it.selectedPlateIds.includes(plateId);
        if (exists && it.selectedPlateIds.length <= 1) {
          return it;
        }
        const nextIds = exists
          ? it.selectedPlateIds.filter((id) => id !== plateId)
          : [...it.selectedPlateIds, plateId];
        return {
          ...it,
          status: "pending",
          result: undefined,
          selectedPlateIds: nextIds,
        };
      })
    );
  };

  const handleSelectAllPlates = () => {
    if (!selectedItem) return;
    const targetId = selectedItem.id;
    setItems((prev) =>
      prev.map((it) =>
        it.id === targetId
          ? {
              ...it,
              status: "pending",
              result: undefined,
              selectedPlateIds: it.inspect.plates.map((p) => p.plateId),
            }
          : it
      )
    );
  };

  const handleSelectOnlyActivePlate = () => {
    if (!selectedItem) return;
    const targetId = selectedItem.id;
    setItems((prev) =>
      prev.map((it) =>
        it.id === targetId
          ? {
              ...it,
              status: "pending",
              result: undefined,
              selectedPlateIds: [activePlateId],
            }
          : it
      )
    );
  };

  const handleChangePlateExportMode = (mode: PlateExportMode) => {
    if (!selectedItem) return;
    const targetId = selectedItem.id;
    setItems((prev) =>
      prev.map((it) =>
        it.id === targetId
          ? { ...it, status: "pending", result: undefined, plateExportMode: mode }
          : it
      )
    );
  };

  const handleChangeItemOverrides = (patch: Partial<DesignerOverrides>) => {
    if (!selectedItem) return;
    const targetId = selectedItem.id;
    setItems((prev) =>
      prev.map((it) => {
        if (it.id !== targetId) return it;
        const merged = { ...it.designerOverrides, ...patch };
        return {
          ...it,
          status: "pending",
          result: undefined,
          designerOverrides: merged,
        };
      })
    );
  };

  const handleResetItemOverrides = () => {
    if (!selectedItem) return;
    const targetId = selectedItem.id;
    setItems((prev) =>
      prev.map((it) =>
        it.id === targetId
          ? {
              ...it,
              status: "pending",
              result: undefined,
              designerOverrides: {},
            }
          : it
      )
    );
  };

  const handleChangeFilamentOverride = (
    slotIndex: number,
    patch: Partial<FilamentOverride>
  ) => {
    if (!selectedItem) return;
    const targetId = selectedItem.id;
    setItems((prev) =>
      prev.map((it) => {
        if (it.id !== targetId) return it;
        const current = it.filamentOverrides[slotIndex] ?? {};
        const merged: FilamentOverride = { ...current, ...patch };
        const nextMap = { ...it.filamentOverrides };
        if (merged.color === undefined && merged.material === undefined) {
          delete nextMap[slotIndex];
        } else {
          nextMap[slotIndex] = merged;
        }
        return {
          ...it,
          status: "pending",
          result: undefined,
          filamentOverrides: nextMap,
        };
      })
    );
  };

  const handleResetFilamentOverrides = () => {
    if (!selectedItem) return;
    const targetId = selectedItem.id;
    setItems((prev) =>
      prev.map((it) =>
        it.id === targetId
          ? {
              ...it,
              status: "pending",
              result: undefined,
              filamentOverrides: {},
            }
          : it
      )
    );
  };

  const activeFilamentColorOverrides = useMemo(() => {
    const map: Record<number, string> = {};
    if (!selectedItem) return map;
    for (const [key, ov] of Object.entries(selectedItem.filamentOverrides)) {
      if (ov.color) {
        map[Number(key)] = ov.color;
      }
    }
    return map;
  }, [selectedItem]);

  const handleSelectQueueItem = (id: string) => {
    setSelectedId(id);
    const target = items.find((i) => i.id === id);
    setActivePlateId(target?.inspect.plates[0]?.plateId ?? 1);
  };

  const handleRemoveQueueItem = (id: string) => {
    setItems((prev) => {
      const remaining = prev.filter((i) => i.id !== id);
      if (selectedId === id) {
        const next = remaining[0] ?? null;
        setSelectedId(next?.id ?? null);
        setActivePlateId(next?.inspect.plates[0]?.plateId ?? 1);
      }
      return remaining;
    });
  };

  return (
    <ConverterWorkspaceTemplate
      items={items}
      selectedItem={selectedItem}
      activePlateId={activePlateId}
      meshPayload={meshPayload}
      initializingCatalog={initializingCatalog}
      busyState={busyState}
      loadingMesh={loadingMesh}
      isBatchConverting={isBatchConverting}
      isDragging={isDragging}
      globalError={globalError}
      statusBanner={statusBanner}
      catalog={catalog}
      options={options}
      cameraPreset={cameraPreset}
      autoRotate={autoRotate}
      updateState={updateState}
      appVersion={appVersion}
      aboutOpen={aboutOpen}
      onAddFiles={handleAddFiles}
      onPickOutputDir={handlePickOutputDir}
      onClearOutputDir={() => setOptions((prev) => ({ ...prev, outputDir: null }))}
      onClearQueue={() => {
        setItems([]);
        setSelectedId(null);
        setMeshPayload(null);
      }}
      onImportLocale={() => void handleImportLocale()}
      onCheckUpdates={() => void handleCheckUpdates(false)}
      onInstallUpdate={() => void handleInstallUpdate()}
      onDismissUpdate={() =>
        setUpdateState((prev) => ({ ...prev, dismissed: true }))
      }
      onOpenReleasesPage={() => void openReleasesPage()}
      onOpenAbout={() => setAboutOpen(true)}
      onCloseAbout={() => setAboutOpen(false)}
      onOpenExternalUrl={(url) => void openExternalUrl(url)}
      onSelectQueueItem={handleSelectQueueItem}
      onRemoveQueueItem={handleRemoveQueueItem}
      onSelectPlate={setActivePlateId}
      onTogglePlateSelected={handleTogglePlateSelected}
      onSelectAllPlates={handleSelectAllPlates}
      onSelectOnlyActivePlate={handleSelectOnlyActivePlate}
      onChangePlateExportMode={handleChangePlateExportMode}
      onChangeOptions={handleChangeOptions}
      onChangeItemOverrides={handleChangeItemOverrides}
      onResetItemOverrides={handleResetItemOverrides}
      onChangeFilamentOverride={handleChangeFilamentOverride}
      onResetFilamentOverrides={handleResetFilamentOverrides}
      filamentColorOverrides={activeFilamentColorOverrides}
      onConvertCurrent={handleConvertCurrent}
      onConvertAll={handleConvertAll}
      onRevealInFileManager={(p) => void tauriClient.revealInFileManager(p)}
      onOpenInSlicer={(p) => void tauriClient.openInSlicer(p)}
      onSelectCameraPreset={setCameraPreset}
      onToggleAutoRotate={() => setAutoRotate((v) => !v)}
    />
  );
};
