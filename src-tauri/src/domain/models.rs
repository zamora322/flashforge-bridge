use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Tipo de superficie de cama soportada por la Flashforge Creator 5.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BedType {
    TexturedPei,
    SmoothPei,
    CoolPlate,
}

impl Default for BedType {
    fn default() -> Self {
        Self::TexturedPei
    }
}

impl BedType {
    /// Nombre exacto usado por Orca-Flashforge / OrcaSlicer en `curr_bed_type`.
    pub fn as_slicer_name(self) -> &'static str {
        match self {
            Self::TexturedPei => "Textured PEI Plate",
            Self::SmoothPei => "High Temp Plate",
            Self::CoolPlate => "Cool Plate",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::TexturedPei => "Textured PEI",
            Self::SmoothPei => "Smooth PEI / High Temp",
            Self::CoolPlate => "Cool Plate",
        }
    }
}

/// Familia de perfiles de filamento destino.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FilamentBrand {
    Generic,
    Flashforge,
}

impl Default for FilamentBrand {
    fn default() -> Self {
        Self::Generic
    }
}

/// Modo de exportacion de placas seleccionadas.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlateExportMode {
    #[default]
    SingleFile,
    SplitByPlate,
}

/// Ajustes rapidos del disenador editables por el usuario antes de convertir.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DesignerOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer_height: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_loops: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sparse_infill_density: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sparse_infill_pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enable_support: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brim_type: Option<String>,
}

/// Sobreescritura de color o material para un slot de filamento (1-based).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FilamentOverride {
    pub index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
}

/// Opciones configurables desde la interfaz para inspeccion y conversion.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionOptions {
    pub target_printer_id: String,
    pub nozzle_diameter: String,
    pub bed_type: BedType,
    pub filament_brand: FilamentBrand,
    pub recenter_if_different_bed: bool,
    pub output_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_plate_ids: Option<Vec<usize>>,
    #[serde(default)]
    pub plate_export_mode: PlateExportMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub designer_overrides: Option<DesignerOverrides>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filament_overrides: Option<Vec<FilamentOverride>>,
}

impl Default for ConversionOptions {
    fn default() -> Self {
        Self {
            target_printer_id: "creator5".to_string(),
            nozzle_diameter: "0.4".to_string(),
            bed_type: BedType::TexturedPei,
            filament_brand: FilamentBrand::Generic,
            recenter_if_different_bed: true,
            output_dir: None,
            selected_plate_ids: None,
            plate_export_mode: PlateExportMode::SingleFile,
            designer_overrides: None,
            filament_overrides: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WarningLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionWarning {
    pub level: WarningLevel,
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilamentInfo {
    pub index: usize,
    pub color: String,
    pub material: String,
    pub source_profile: String,
    pub mapped_profile: String,
    pub nozzle_temp: Option<String>,
    pub bed_temp: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignerSettingsSummary {
    pub layer_height: String,
    pub initial_layer_height: String,
    pub wall_loops: String,
    pub sparse_infill_density: String,
    pub sparse_infill_pattern: String,
    pub enable_support: bool,
    pub support_type: String,
    pub support_style: String,
    pub brim_type: String,
    pub seams_or_ironing: String,
    pub preserved_override_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlateDimensions {
    pub width_mm: f64,
    pub depth_mm: f64,
    pub height_mm: f64,
    pub margin_x_mm: f64,
    pub margin_y_mm: f64,
    pub fits_bed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlateInfo {
    pub plate_id: usize,
    pub name: String,
    pub object_count: usize,
    pub thumbnail_data_url: Option<String>,
    pub dimensions: PlateDimensions,
    pub object_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectResult {
    pub file_path: String,
    pub file_name: String,
    pub file_size_bytes: u64,
    pub model_title: String,
    pub designer: String,
    pub source_printer: String,
    pub source_nozzle: String,
    pub source_bed_size: (f64, f64),
    pub filaments: Vec<FilamentInfo>,
    pub plates: Vec<PlateInfo>,
    pub designer_settings: DesignerSettingsSummary,
    pub warnings: Vec<ConversionWarning>,
    pub has_multi_color_overflow: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeshPartData {
    pub part_name: String,
    pub color_hex: String,
    pub extruder_index: usize,
    pub positions: Vec<f32>,
    pub indices: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlateMeshPayload {
    pub plate_id: usize,
    pub dimensions: PlateDimensions,
    pub bed_size: [f64; 3],
    pub is_simplified: bool,
    pub original_triangle_count: usize,
    pub rendered_triangle_count: usize,
    pub parts: Vec<MeshPartData>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlateMeshBinaryPartMeta<'a> {
    part_name: &'a str,
    color_hex: &'a str,
    extruder_index: usize,
    position_float_count: usize,
    index_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlateMeshBinaryHeader<'a> {
    plate_id: usize,
    dimensions: &'a PlateDimensions,
    bed_size: [f64; 3],
    is_simplified: bool,
    original_triangle_count: usize,
    rendered_triangle_count: usize,
    parts: Vec<PlateMeshBinaryPartMeta<'a>>,
}

impl PlateMeshPayload {
    /// Serializa la malla en formato binario compacto `FFM1` (header JSON + buffers Float32/Uint32 alineados a 4 bytes).
    pub fn encode_binary_ipc(&self) -> Result<Vec<u8>, crate::domain::errors::ConverterError> {
        let parts_meta: Vec<PlateMeshBinaryPartMeta<'_>> = self
            .parts
            .iter()
            .map(|p| PlateMeshBinaryPartMeta {
                part_name: &p.part_name,
                color_hex: &p.color_hex,
                extruder_index: p.extruder_index,
                position_float_count: p.positions.len(),
                index_count: p.indices.len(),
            })
            .collect();

        let header = PlateMeshBinaryHeader {
            plate_id: self.plate_id,
            dimensions: &self.dimensions,
            bed_size: self.bed_size,
            is_simplified: self.is_simplified,
            original_triangle_count: self.original_triangle_count,
            rendered_triangle_count: self.rendered_triangle_count,
            parts: parts_meta,
        };

        let header_bytes = serde_json::to_vec(&header)?;
        let header_len = header_bytes.len();
        let pad_len = (4 - ((8 + header_len) % 4)) % 4;
        let payload_bytes: usize = self
            .parts
            .iter()
            .map(|p| p.positions.len() * 4 + p.indices.len() * 4)
            .sum();

        let mut out = Vec::with_capacity(8 + header_len + pad_len + payload_bytes);
        out.extend_from_slice(b"FFM1");
        out.extend_from_slice(&(header_len as u32).to_le_bytes());
        out.extend_from_slice(&header_bytes);
        out.resize(out.len() + pad_len, 0);

        for p in &self.parts {
            for &f in &p.positions {
                out.extend_from_slice(&f.to_le_bytes());
            }
            for &idx in &p.indices {
                out.extend_from_slice(&idx.to_le_bytes());
            }
        }

        Ok(out)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionResult {
    pub source_path: String,
    pub output_path: String,
    pub output_file_name: String,
    pub output_paths: Vec<String>,
    pub exported_plate_count: usize,
    pub target_printer_name: String,
    pub nozzle_diameter: String,
    pub applied_process_profile: String,
    pub filament_count_final: usize,
    pub preserved_settings_count: usize,
    pub recentered: bool,
    pub warnings: Vec<ConversionWarning>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BedOptionInfo {
    pub id: BedType,
    pub label: String,
    pub slicer_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BedBounds {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

impl BedBounds {
    pub fn width(self) -> f64 {
        (self.max_x - self.min_x).max(1.0)
    }

    pub fn depth(self) -> f64 {
        (self.max_y - self.min_y).max(1.0)
    }

    pub fn center_x(self) -> f64 {
        (self.min_x + self.max_x) / 2.0
    }

    pub fn center_y(self) -> f64 {
        (self.min_y + self.max_y) / 2.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrinterProfileSpec {
    pub id: String,
    pub name: String,
    pub display_order: usize,
    pub file_suffix: String,
    pub bed_width: f64,
    pub bed_depth: f64,
    pub bed_height: f64,
    pub bed_origin_x: f64,
    pub bed_origin_y: f64,
    pub physical_extruders: usize,
    pub min_filament_slots: usize,
    pub supports_multi_color_hardware: bool,
    pub plate_spacing_mm: f64,
    pub nozzles: Vec<String>,
    pub supported_materials: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrinterProfileInfo {
    pub printers: Vec<PrinterProfileSpec>,
    pub bed_types: Vec<BedOptionInfo>,
}

/// Entrada binaria dentro de un archivo .3mf (ZIP).
#[derive(Debug, Clone)]
pub struct ArchiveEntry {
    pub name: String,
    pub data: Vec<u8>,
}

/// Representacion resuelta de un perfil de proceso para Creator 5.
#[derive(Debug, Clone)]
pub struct ResolvedProcessProfile {
    pub id: String,
    pub nozzle: String,
    pub layer_height: f64,
    pub settings: serde_json::Map<String, serde_json::Value>,
}

/// Representacion resuelta de un perfil de filamento para Creator 5.
#[derive(Debug, Clone)]
pub struct ResolvedFilamentProfile {
    pub id: String,
    pub brand: FilamentBrand,
    pub material_type: String,
    pub setting_id: String,
    pub settings: serde_json::Map<String, serde_json::Value>,
}
