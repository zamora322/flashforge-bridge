import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  ConversionOptions,
  ConversionResult,
  InspectResult,
  PlateMeshPayload,
  PrinterProfileInfo,
} from "../types/converter";

export const tauriClient = {
  async getProfileCatalog(): Promise<PrinterProfileInfo> {
    return invoke<PrinterProfileInfo>("get_profile_catalog");
  },

  async inspectFiles(
    paths: string[],
    options: ConversionOptions
  ): Promise<InspectResult[]> {
    return invoke<InspectResult[]>("inspect_3mf_files", { paths, options });
  },

  async getPlateMesh(
    filePath: string,
    plateId: number,
    options: ConversionOptions
  ): Promise<PlateMeshPayload> {
    return invoke<PlateMeshPayload>("get_plate_mesh", {
      filePath,
      plateId,
      options,
    });
  },

  async convertFile(
    filePath: string,
    options: ConversionOptions
  ): Promise<ConversionResult> {
    return invoke<ConversionResult>("convert_3mf_file", { filePath, options });
  },

  async convertBatch(
    filePaths: string[],
    options: ConversionOptions
  ): Promise<ConversionResult[]> {
    return invoke<ConversionResult[]>("convert_3mf_batch", {
      filePaths,
      options,
    });
  },

  async revealInFileManager(path: string): Promise<void> {
    return invoke<void>("reveal_in_file_manager", { path });
  },

  async openInSlicer(path: string): Promise<void> {
    return invoke<void>("open_in_slicer", { path });
  },

  async pickThreeMfFiles(): Promise<string[]> {
    const selected = await open({
      multiple: true,
      filters: [{ name: "3MF Files", extensions: ["3mf", "3MF"] }],
      title: "Select .3mf files",
    });
    if (!selected) return [];
    return Array.isArray(selected) ? selected : [selected];
  },

  async pickOutputDirectory(): Promise<string | null> {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "Select output folder",
    });
    return typeof selected === "string" ? selected : null;
  },

  async pickLocaleFile(): Promise<string | null> {
    const selected = await open({
      multiple: false,
      filters: [{ name: "JSON", extensions: ["json"] }],
      title: "Import language file (.json)",
    });
    return typeof selected === "string" ? selected : null;
  },

  async readLocaleFile(path: string): Promise<string> {
    return invoke<string>("read_locale_file", { path });
  },
};
