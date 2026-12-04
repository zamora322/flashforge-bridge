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
    pub parts: Vec<MeshPartData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionResult {
    pub source_path: String,
    pub output_path: String,
    pub output_file_name: String,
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
