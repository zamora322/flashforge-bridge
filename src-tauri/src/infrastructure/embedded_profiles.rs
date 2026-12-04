use std::collections::HashMap;

use include_dir::{include_dir, Dir};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::domain::errors::ConverterError;
use crate::domain::models::{
    BedOptionInfo, BedType, FilamentBrand, PrinterProfileInfo, PrinterProfileSpec,
    ResolvedFilamentProfile, ResolvedProcessProfile,
};
use crate::domain::ports::ProfileRepository;

static PROFILES_DIR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/profiles");

#[derive(Debug, Deserialize)]
struct ManifestMachineEntry {
    nozzle: String,
    #[allow(dead_code)]
    profile_name: String,
    file: String,
}

#[derive(Debug, Deserialize)]
struct ManifestProcessEntry {
    id: String,
    nozzle: String,
    layer_height: f64,
    file: String,
}

#[derive(Debug, Deserialize)]
struct ManifestFilamentEntry {
    id: String,
    brand: String,
    material_type: String,
    setting_id: String,
    nozzles: Vec<String>,
    file: String,
}

#[derive(Debug, Deserialize)]
struct PrinterManifest {
    printer_id: String,
    printer_name: String,
    display_order: usize,
    file_suffix: String,
    bed_width: f64,
    bed_depth: f64,
    bed_height: f64,
    bed_origin_x: f64,
    bed_origin_y: f64,
    physical_extruders: usize,
    min_filament_slots: usize,
    supports_multi_color_hardware: bool,
    plate_spacing_mm: f64,
    nozzles: Vec<String>,
    machines: Vec<ManifestMachineEntry>,
    processes: Vec<ManifestProcessEntry>,
    filaments: Vec<ManifestFilamentEntry>,
}

struct LoadedPrinterBundle {
    spec: PrinterProfileSpec,
    machines: HashMap<String, Map<String, Value>>,
    processes: Vec<ResolvedProcessProfile>,
    filaments: Vec<ResolvedFilamentProfileWithNozzles>,
}

struct ResolvedFilamentProfileWithNozzles {
    nozzles: Vec<String>,
    profile: ResolvedFilamentProfile,
}

/// Repositorio de perfiles embebidos en tiempo de compilacion (`include_dir!`).
pub struct EmbeddedProfileRepository {
    bundles: HashMap<String, LoadedPrinterBundle>,
}

impl EmbeddedProfileRepository {
    pub fn load() -> Result<Self, ConverterError> {
        let mut bundles = HashMap::new();
        for dir in PROFILES_DIR.dirs() {
            let folder_name = dir
                .path()
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| ConverterError::ProfileNotFound("Directorio de perfil invalido".into()))?;
            let manifest_rel = format!("{folder_name}/manifest.json");
            let manifest_file = PROFILES_DIR
                .get_file(&manifest_rel)
                .ok_or_else(|| ConverterError::ProfileNotFound(manifest_rel.clone()))?;
            let manifest: PrinterManifest = serde_json::from_slice(manifest_file.contents())?;

            let mut machines = HashMap::new();
            for m in &manifest.machines {
                let path = format!("{folder_name}/{}", m.file);
                let json_bytes = PROFILES_DIR
                    .get_file(&path)
                    .ok_or_else(|| ConverterError::ProfileNotFound(path.clone()))?
                    .contents();
                let map: Map<String, Value> = serde_json::from_slice(json_bytes)?;
                machines.insert(m.nozzle.clone(), map);
            }

            let mut processes = Vec::with_capacity(manifest.processes.len());
            for p in &manifest.processes {
                let path = format!("{folder_name}/{}", p.file);
                let json_bytes = PROFILES_DIR
                    .get_file(&path)
                    .ok_or_else(|| ConverterError::ProfileNotFound(path.clone()))?
                    .contents();
                let map: Map<String, Value> = serde_json::from_slice(json_bytes)?;
                processes.push(ResolvedProcessProfile {
                    id: p.id.clone(),
                    nozzle: p.nozzle.clone(),
                    layer_height: p.layer_height,
                    settings: map,
                });
            }

            let mut filaments = Vec::with_capacity(manifest.filaments.len());
            for f in &manifest.filaments {
                let path = format!("{folder_name}/{}", f.file);
                let json_bytes = PROFILES_DIR
                    .get_file(&path)
                    .ok_or_else(|| ConverterError::ProfileNotFound(path.clone()))?
                    .contents();
                let map: Map<String, Value> = serde_json::from_slice(json_bytes)?;
                let brand = if f.brand.eq_ignore_ascii_case("Flashforge") {
                    FilamentBrand::Flashforge
                } else {
                    FilamentBrand::Generic
                };
                filaments.push(ResolvedFilamentProfileWithNozzles {
                    nozzles: f.nozzles.clone(),
                    profile: ResolvedFilamentProfile {
                        id: f.id.clone(),
                        brand,
                        material_type: f.material_type.clone(),
                        setting_id: f.setting_id.clone(),
                        settings: map,
                    },
                });
            }

            let spec = PrinterProfileSpec {
                id: manifest.printer_id.clone(),
                name: manifest.printer_name,
                display_order: manifest.display_order,
                file_suffix: manifest.file_suffix,
                bed_width: manifest.bed_width,
                bed_depth: manifest.bed_depth,
                bed_height: manifest.bed_height,
                bed_origin_x: manifest.bed_origin_x,
                bed_origin_y: manifest.bed_origin_y,
                physical_extruders: manifest.physical_extruders,
                min_filament_slots: manifest.min_filament_slots,
                supports_multi_color_hardware: manifest.supports_multi_color_hardware,
                plate_spacing_mm: manifest.plate_spacing_mm,
                nozzles: manifest.nozzles,
            };

            bundles.insert(
                manifest.printer_id,
                LoadedPrinterBundle {
                    spec,
                    machines,
                    processes,
                    filaments,
                },
            );
        }

        if bundles.is_empty() {
            return Err(ConverterError::ProfileNotFound(
                "No se encontraron perfiles embebidos".into(),
            ));
        }

        Ok(Self { bundles })
    }

    fn normalize_material_candidates(material_type: &str, source_profile_name: &str) -> Vec<&'static str> {
        let combined = format!("{} {}", material_type, source_profile_name).to_uppercase();
        if combined.contains("PLA-CF") || combined.contains("PLA CF") {
            vec!["PLA-CF", "PLA"]
        } else if combined.contains("SILK") {
            vec!["PLA Silk", "PLA"]
        } else if combined.contains("MATTE") {
            vec!["PLA Matte", "PLA"]
        } else if combined.contains("HS PLA") || combined.contains("HIGH SPEED PLA") {
            vec!["HS PLA", "PLA"]
        } else if combined.contains("PETG-CF") || combined.contains("PETG CF") {
            vec!["PETG-CF", "PETG"]
        } else if combined.contains("HS PETG") || combined.contains("PETG HF") {
            vec!["HS PETG", "PETG"]
        } else if combined.contains("PETG") {
            vec!["PETG"]
        } else if combined.contains("ABS-GF") {
            vec!["ABS-GF", "ABS"]
        } else if combined.contains("ABS") {
            vec!["ABS"]
        } else if combined.contains("ASA-CF") {
            vec!["ASA-CF", "ASA"]
        } else if combined.contains("ASA") {
            vec!["ASA"]
        } else if combined.contains("TPU") {
            vec!["TPU-95A", "TPU"]
        } else if combined.contains("PAHT-CF") || combined.contains("PAHT") {
            vec!["PAHT-CF", "PA-CF"]
        } else if combined.contains("PA-CF") || combined.contains("PA6-CF") || combined.contains("NYLON") {
            vec!["PA-CF", "PA"]
        } else if combined.contains("PET-CF") {
            vec!["PET-CF", "PETG-CF"]
        } else if combined.contains("HIPS") {
            vec!["HIPS", "ABS"]
        } else if combined.contains("PVA") {
            vec!["PVA", "PLA"]
        } else if combined.contains("PC") {
            vec!["PC", "ASA", "ABS"]
        } else {
            vec!["PLA"]
        }
    }
}

impl ProfileRepository for EmbeddedProfileRepository {
    fn catalog(&self) -> PrinterProfileInfo {
        let mut printers: Vec<PrinterProfileSpec> =
            self.bundles.values().map(|b| b.spec.clone()).collect();
        printers.sort_by_key(|p| p.display_order);

        PrinterProfileInfo {
            printers,
            bed_types: vec![
                BedOptionInfo {
                    id: BedType::TexturedPei,
                    label: BedType::TexturedPei.display_label().to_string(),
                    slicer_name: BedType::TexturedPei.as_slicer_name().to_string(),
                },
                BedOptionInfo {
                    id: BedType::SmoothPei,
                    label: BedType::SmoothPei.display_label().to_string(),
                    slicer_name: BedType::SmoothPei.as_slicer_name().to_string(),
                },
                BedOptionInfo {
                    id: BedType::CoolPlate,
                    label: BedType::CoolPlate.display_label().to_string(),
                    slicer_name: BedType::CoolPlate.as_slicer_name().to_string(),
                },
            ],
        }
    }

    fn get_printer_spec(&self, printer_id: &str) -> Result<PrinterProfileSpec, ConverterError> {
        self.bundles
            .get(printer_id)
            .map(|b| b.spec.clone())
            .ok_or_else(|| ConverterError::ProfileNotFound(format!("Impresora '{printer_id}'")))
    }

    fn get_machine_profile(
        &self,
        printer_id: &str,
        nozzle: &str,
    ) -> Result<Map<String, Value>, ConverterError> {
        let bundle = self
            .bundles
            .get(printer_id)
            .ok_or_else(|| ConverterError::ProfileNotFound(format!("Impresora '{printer_id}'")))?;
        bundle.machines.get(nozzle).cloned().ok_or_else(|| {
            ConverterError::ProfileNotFound(format!("Maquina '{printer_id}' boquilla '{nozzle}'"))
        })
    }

    fn find_closest_process_profile(
        &self,
        printer_id: &str,
        nozzle: &str,
        target_layer_height: f64,
    ) -> Result<ResolvedProcessProfile, ConverterError> {
        let bundle = self
            .bundles
            .get(printer_id)
            .ok_or_else(|| ConverterError::ProfileNotFound(format!("Impresora '{printer_id}'")))?;

        let matching: Vec<&ResolvedProcessProfile> = bundle
            .processes
            .iter()
            .filter(|p| p.nozzle == nozzle)
            .collect();

        let pool: Vec<&ResolvedProcessProfile> = if matching.is_empty() {
            bundle.processes.iter().collect()
        } else {
            matching
        };

        pool.into_iter()
            .min_by(|a, b| {
                let da = (a.layer_height - target_layer_height).abs();
                let db = (b.layer_height - target_layer_height).abs();
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
            .cloned()
            .ok_or_else(|| {
                ConverterError::ProfileNotFound(format!(
                    "Proceso para '{printer_id}' boquilla '{nozzle}'"
                ))
            })
    }

    fn resolve_filament_profile(
        &self,
        printer_id: &str,
        nozzle: &str,
        brand: FilamentBrand,
        material_type: &str,
        source_profile_name: &str,
    ) -> Result<ResolvedFilamentProfile, ConverterError> {
        let bundle = self
            .bundles
            .get(printer_id)
            .ok_or_else(|| ConverterError::ProfileNotFound(format!("Impresora '{printer_id}'")))?;

        let candidates = Self::normalize_material_candidates(material_type, source_profile_name);
        let nozzle_str = nozzle.to_string();

        // Buscar primero coincidencia exacta en marca + boquilla + subtipo de material
        for candidate in &candidates {
            let cand_upper = candidate.to_uppercase();
            if let Some(found) = bundle.filaments.iter().find(|f| {
                f.profile.brand == brand
                    && f.nozzles.contains(&nozzle_str)
                    && (f.profile.id.to_uppercase().contains(&cand_upper)
                        || f.profile.material_type.to_uppercase() == cand_upper)
            }) {
                return Ok(found.profile.clone());
            }
        }

        // Fallback en la marca preferida ignorando boquilla (ej. AD5M 0.25 con perfiles generales)
        for candidate in &candidates {
            let cand_upper = candidate.to_uppercase();
            if let Some(found) = bundle.filaments.iter().find(|f| {
                f.profile.brand == brand
                    && (f.profile.id.to_uppercase().contains(&cand_upper)
                        || f.profile.material_type.to_uppercase() == cand_upper)
            }) {
                return Ok(found.profile.clone());
            }
        }

        // Fallback en la otra marca (por si un material especial solo existe en Generic o Flashforge)
        for candidate in &candidates {
            let cand_upper = candidate.to_uppercase();
            if let Some(found) = bundle.filaments.iter().find(|f| {
                f.nozzles.contains(&nozzle_str)
                    && (f.profile.id.to_uppercase().contains(&cand_upper)
                        || f.profile.material_type.to_uppercase() == cand_upper)
            }) {
                return Ok(found.profile.clone());
            }
        }

        // Fallback final a PLA de la marca o cualquier PLA
        bundle
            .filaments
            .iter()
            .find(|f| {
                f.profile.brand == brand
                    && f.nozzles.contains(&nozzle_str)
                    && f.profile.material_type.eq_ignore_ascii_case("PLA")
            })
            .or_else(|| {
                bundle
                    .filaments
                    .iter()
                    .find(|f| {
                        f.profile.brand == brand
                            && f.profile.material_type.eq_ignore_ascii_case("PLA")
                    })
            })
            .or_else(|| {
                bundle
                    .filaments
                    .iter()
                    .find(|f| f.profile.material_type.eq_ignore_ascii_case("PLA"))
            })
            .map(|f| f.profile.clone())
            .ok_or_else(|| {
                ConverterError::ProfileNotFound(format!(
                    "Filamento '{material_type}' para '{printer_id}'"
                ))
            })
    }
}
