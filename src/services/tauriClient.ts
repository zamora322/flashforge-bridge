import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  ConversionOptions,
  ConversionResult,
  InspectResult,
  MeshPartData,
  PlateDimensions,
  PlateMeshPayload,
  PrinterProfileInfo,
} from "../types/converter";

interface BinaryMeshHeaderPart {
  partName: string;
  colorHex: string;
  extruderIndex: number;
  positionFloatCount: number;
  indexCount: number;
}

interface BinaryMeshHeader {
  plateId: number;
  dimensions: PlateDimensions;
  bedSize: [number, number, number];
  isSimplified: boolean;
  originalTriangleCount: number;
  renderedTriangleCount: number;
  parts: BinaryMeshHeaderPart[];
}

function decodeBinaryPlateMesh(raw: unknown): PlateMeshPayload {
  const buffer =
    raw instanceof ArrayBuffer
      ? raw
      : ArrayBuffer.isView(raw)
        ? (raw.byteOffset === 0 && raw.byteLength === raw.buffer.byteLength
            ? (raw.buffer as ArrayBuffer)
            : (raw.buffer.slice(raw.byteOffset, raw.byteOffset + raw.byteLength) as ArrayBuffer))
        : new Uint8Array(raw as ArrayLike<number>).buffer;

  const view = new DataView(buffer);
  const magic = String.fromCharCode(
    view.getUint8(0),
    view.getUint8(1),
    view.getUint8(2),
    view.getUint8(3)
  );
  if (magic !== "FFM1") {
    throw new Error(`Invalid binary mesh magic: ${magic}`);
  }

  const headerLen = view.getUint32(4, true);
  const headerBytes = new Uint8Array(buffer, 8, headerLen);
  const header = JSON.parse(new TextDecoder().decode(headerBytes)) as BinaryMeshHeader;

  const padLen = (4 - ((8 + headerLen) % 4)) % 4;
  let offset = 8 + headerLen + padLen;

  const parts: MeshPartData[] = header.parts.map((meta) => {
    const positions = new Float32Array(buffer, offset, meta.positionFloatCount);
    offset += meta.positionFloatCount * 4;
    const indices = new Uint32Array(buffer, offset, meta.indexCount);
    offset += meta.indexCount * 4;
    return {
      partName: meta.partName,
      colorHex: meta.colorHex,
      extruderIndex: meta.extruderIndex,
      positions,
      indices,
    };
  });

  return {
    plateId: header.plateId,
    dimensions: header.dimensions,
    bedSize: header.bedSize,
    isSimplified: header.isSimplified,
    originalTriangleCount: header.originalTriangleCount,
    renderedTriangleCount: header.renderedTriangleCount,
    parts,
  };
}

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
    const raw = await invoke<ArrayBuffer>("get_plate_mesh", {
      filePath,
      plateId,
      options,
    });
    return decodeBinaryPlateMesh(raw);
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
