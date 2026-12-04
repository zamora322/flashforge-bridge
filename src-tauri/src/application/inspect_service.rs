use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use crate::application::settings_converter::Creator5SettingsTransformer;
use crate::domain::errors::ConverterError;
use crate::domain::models::{
    ConversionOptions, ConversionWarning, DesignerSettingsSummary, FilamentInfo, InspectResult,
    PlateMeshPayload, WarningLevel,
};
use crate::domain::ports::{ProfileRepository, ThreeMfArchiveStore};
use crate::infrastructure::metadata_cache::{CachedThreeMfMetadata, ThreeMfMetadataCache};
use crate::infrastructure::xml_parser::QuickXmlPlateExtractor;

/// Caso de uso de inspeccion de archivos .3mf antes de la conversion.
pub struct InspectService<R, A>
where
    R: ProfileRepository,
    A: ThreeMfArchiveStore,
{
    repo: Arc<R>,
    archive_store: Arc<A>,
    metadata_cache: Arc<ThreeMfMetadataCache>,
}

impl<R, A> InspectService<R, A>
where
    R: ProfileRepository,
    A: ThreeMfArchiveStore,
{
    pub fn new(
        repo: Arc<R>,
        archive_store: Arc<A>,
        metadata_cache: Arc<ThreeMfMetadataCache>,
    ) -> Self {
        Self {
            repo,
            archive_store,
            metadata_cache,
        }
    }

    pub fn get_or_load_cached(
        &self,
        file_path: &Path,
    ) -> Result<Arc<CachedThreeMfMetadata>, ConverterError> {
        if let Some(cached) = self.metadata_cache.get(file_path) {
            return Ok(cached);
        }
        let built = Arc::new(QuickXmlPlateExtractor::build_cached_metadata(
            self.archive_store.as_ref(),
            file_path,
        )?);
        self.metadata_cache.insert(file_path, Arc::clone(&built));
        Ok(built)
    }

    pub fn inspect_file(
        &self,
        file_path: &Path,
        options: &ConversionOptions,
    ) -> Result<InspectResult, ConverterError> {
        let cached = self.get_or_load_cached(file_path)?;
        let target_spec = self.repo.get_printer_spec(&options.target_printer_id)?;
        let source_config = &cached.source_config;

        let source_bed = Creator5SettingsTransformer::<R>::parse_bed_bounds(source_config);
        let parsed_meta = QuickXmlPlateExtractor::inspect_from_cached(
            &cached,
            source_bed,
            &target_spec,
            options.recenter_if_different_bed,
        );

        let src_colors =
            Creator5SettingsTransformer::<R>::extract_string_list(source_config, "filament_colour");
        let src_types =
            Creator5SettingsTransformer::<R>::extract_string_list(source_config, "filament_type");
        let src_profiles = Creator5SettingsTransformer::<R>::extract_string_list(
            source_config,
            "filament_settings_id",
        );
        let src_nozzle_temps = Creator5SettingsTransformer::<R>::extract_string_list(
            source_config,
            "nozzle_temperature",
        );
        let src_bed_temps = Creator5SettingsTransformer::<R>::extract_string_list(
            source_config,
            "textured_plate_temp",
        );

        let count = src_colors
            .len()
            .max(src_types.len())
            .max(src_profiles.len())
            .max(1);

        let mut filaments = Vec::with_capacity(count);
        for idx in 0..count {
            let color = src_colors
                .get(idx)
                .filter(|c| !c.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| "#FFFFFF".to_string());
            let material = src_types
                .get(idx)
                .cloned()
                .or_else(|| src_types.last().cloned())
                .unwrap_or_else(|| "PLA".to_string());
            let source_profile = src_profiles
                .get(idx)
                .cloned()
                .unwrap_or_else(|| "No source profile".to_string());
            let mapped = self.repo.resolve_filament_profile(
                &options.target_printer_id,
                &options.nozzle_diameter,
                options.filament_brand,
                &material,
                &source_profile,
            )?;

            filaments.push(FilamentInfo {
                index: idx + 1,
                color,
                material,
                source_profile,
                mapped_profile: mapped.id,
                nozzle_temp: src_nozzle_temps.get(idx).cloned(),
                bed_temp: src_bed_temps.get(idx).cloned(),
            });
        }

        let mut warnings = Vec::new();
        let has_multi_color_overflow = filaments.len() > 4;
        if target_spec.supports_multi_color_hardware && has_multi_color_overflow {
            let mut params = HashMap::new();
            params.insert("count".to_string(), filaments.len().to_string());
            params.insert("printer".to_string(), target_spec.name.clone());
            warnings.push(ConversionWarning {
                level: WarningLevel::Info,
                code: "MULTI_COLOR_FILAMENT_CHANGE".to_string(),
                message: format!(
                    "Detected {} colors. All were preserved intact for filament swaps on {}.",
                    filaments.len(),
                    target_spec.name
                ),
                params: Some(params),
            });
        } else if !target_spec.supports_multi_color_hardware && filaments.len() > 1 {
            let mut params = HashMap::new();
            params.insert("count".to_string(), filaments.len().to_string());
            params.insert("printer".to_string(), target_spec.name.clone());
            warnings.push(ConversionWarning {
                level: WarningLevel::Info,
                code: "SINGLE_EXTRUDER_MULTICOLOR".to_string(),
                message: format!(
                    "Detected {} colors, while {} is a single-extruder printer. Colors were preserved for manual filament swaps or slicer reassignment.",
                    filaments.len(),
                    target_spec.name
                ),
                params: Some(params),
            });
        }

        if (source_bed.width() - target_spec.bed_width).abs() > 0.5
            || (source_bed.depth() - target_spec.bed_depth).abs() > 0.5
        {
            let mut params = HashMap::new();
            params.insert("srcW".to_string(), (source_bed.width() as i32).to_string());
            params.insert("srcD".to_string(), (source_bed.depth() as i32).to_string());
            params.insert("dstW".to_string(), (target_spec.bed_width as i32).to_string());
            params.insert("dstD".to_string(), (target_spec.bed_depth as i32).to_string());
            warnings.push(ConversionWarning {
                level: WarningLevel::Info,
                code: "DIFFERENT_SOURCE_BED".to_string(),
                message: format!(
                    "Source bed {}x{} mm detected; it will be adjusted to {}x{} mm.",
                    source_bed.width() as i32,
                    source_bed.depth() as i32,
                    target_spec.bed_width as i32,
                    target_spec.bed_depth as i32
                ),
                params: Some(params),
            });
        }

        for plate in &parsed_meta.plates {
            if !plate.dimensions.fits_bed {
                let mut params = HashMap::new();
                params.insert("plateName".to_string(), plate.name.clone());
                params.insert("printer".to_string(), target_spec.name.clone());
                params.insert("width".to_string(), format!("{:.1}", plate.dimensions.width_mm));
                params.insert("depth".to_string(), format!("{:.1}", plate.dimensions.depth_mm));
                params.insert("height".to_string(), format!("{:.1}", plate.dimensions.height_mm));
                warnings.push(ConversionWarning {
                    level: WarningLevel::Warning,
                    code: "PLATE_EXCEEDS_BED".to_string(),
                    message: format!(
                        "{} exceeds {} build limits ({:.1} x {:.1} x {:.1} mm).",
                        plate.name,
                        target_spec.name,
                        plate.dimensions.width_mm,
                        plate.dimensions.depth_mm,
                        plate.dimensions.height_mm
                    ),
                    params: Some(params),
                });
            }
        }

        let str_opt = |k: &str, default: &str| -> String {
            source_config
                .get(k)
                .and_then(Creator5SettingsTransformer::<R>::value_as_string)
                .unwrap_or_else(|| default.to_string())
        };

        let enable_support = str_opt("enable_support", "0") == "1";
        let designer_settings = DesignerSettingsSummary {
            layer_height: str_opt("layer_height", "0.20"),
            initial_layer_height: str_opt("initial_layer_print_height", "0.20"),
            wall_loops: str_opt("wall_loops", "2"),
            sparse_infill_density: str_opt("sparse_infill_density", "15%"),
            sparse_infill_pattern: str_opt("sparse_infill_pattern", "grid"),
            enable_support,
            support_type: str_opt("support_type", "normal(auto)"),
            support_style: str_opt("support_style", "default"),
            brim_type: str_opt("brim_type", "auto_brim"),
            seams_or_ironing: format!(
                "{} / {}",
                str_opt("seam_position", "aligned"),
                str_opt("ironing_type", "no ironing")
            ),
            preserved_override_count: source_config.len(),
        };

        let file_name = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("model.3mf")
            .to_string();

        let model_title = if parsed_meta.title.trim().is_empty() {
            file_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("3MF Model")
                .to_string()
        } else {
            parsed_meta.title
        };

        Ok(InspectResult {
            file_path: file_path.to_string_lossy().to_string(),
            file_name,
            file_size_bytes: cached.file_size_bytes,
            model_title,
            designer: if parsed_meta.designer.trim().is_empty() {
                "Unknown".to_string()
            } else {
                parsed_meta.designer
            },
            source_printer: str_opt("printer_model", "Bambu Lab / MakerWorld"),
            source_nozzle: Creator5SettingsTransformer::<R>::extract_string_list(
                source_config,
                "nozzle_diameter",
            )
            .into_iter()
            .next()
            .unwrap_or_else(|| "0.4".to_string()),
            source_bed_size: (source_bed.width(), source_bed.depth()),
            filaments,
            plates: parsed_meta.plates,
            designer_settings,
            warnings,
            has_multi_color_overflow,
        })
    }

    pub fn extract_plate_mesh(
        &self,
        file_path: &Path,
        plate_id: usize,
        options: &ConversionOptions,
    ) -> Result<PlateMeshPayload, ConverterError> {
        let cached = self.get_or_load_cached(file_path)?;
        let target_spec = self.repo.get_printer_spec(&options.target_printer_id)?;
        let source_config = &cached.source_config;

        let source_bed = Creator5SettingsTransformer::<R>::parse_bed_bounds(source_config);
        let filament_colors =
            Creator5SettingsTransformer::<R>::extract_string_list(source_config, "filament_colour");

        QuickXmlPlateExtractor::extract_plate_mesh_from_cache(
            file_path,
            &cached,
            plate_id,
            source_bed,
            &target_spec,
            &filament_colors,
            options.recenter_if_different_bed,
        )
    }
}
