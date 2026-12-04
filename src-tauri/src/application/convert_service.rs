use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::application::settings_converter::Creator5SettingsTransformer;
use crate::application::xml_rewriter::QuickXmlModelTransformer;
use crate::domain::errors::ConverterError;
use crate::domain::models::{ConversionOptions, ConversionResult};
use crate::domain::ports::{
    ProfileRepository, SettingsTransformer, ThreeMfArchiveStore, XmlModelTransformer,
};
use crate::infrastructure::metadata_cache::{CachedThreeMfMetadata, ThreeMfMetadataCache};
use crate::infrastructure::xml_parser::QuickXmlPlateExtractor;

/// Caso de uso de conversion de archivos .3mf hacia Flashforge Creator 5.
pub struct ConvertService<R, A, S, X>
where
    R: ProfileRepository,
    A: ThreeMfArchiveStore,
    S: SettingsTransformer,
    X: XmlModelTransformer,
{
    repo: Arc<R>,
    archive_store: Arc<A>,
    settings_transformer: Arc<S>,
    xml_transformer: Arc<X>,
    metadata_cache: Arc<ThreeMfMetadataCache>,
}

impl<R, A, S> ConvertService<R, A, S, QuickXmlModelTransformer>
where
    R: ProfileRepository,
    A: ThreeMfArchiveStore,
    S: SettingsTransformer,
{
    pub fn new(
        repo: Arc<R>,
        archive_store: Arc<A>,
        settings_transformer: Arc<S>,
        xml_transformer: Arc<QuickXmlModelTransformer>,
        metadata_cache: Arc<ThreeMfMetadataCache>,
    ) -> Self {
        Self {
            repo,
            archive_store,
            settings_transformer,
            xml_transformer,
            metadata_cache,
        }
    }

    pub fn build_output_path(
        source_path: &Path,
        output_dir: Option<&str>,
        file_suffix: &str,
    ) -> PathBuf {
        let stem = source_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("modelo");
        let clean_stem = [
            "_CREATOR5PRO",
            "_CREATOR5",
            "_AD5MPRO",
            "_AD5M",
            "_AD5X",
        ]
        .iter()
        .find_map(|sfx| stem.strip_suffix(sfx))
        .unwrap_or(stem);
        let out_name = format!("{clean_stem}{file_suffix}.3mf");

        let dir = output_dir
            .filter(|d| !d.trim().is_empty())
            .map(PathBuf::from)
            .or_else(|| source_path.parent().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));

        dir.join(out_name)
    }

    fn should_strip_entry(name: &str) -> bool {
        if name == "Metadata/cut_information.xml" || name == "Metadata/filament_sequence.json" {
            return true;
        }
        name.starts_with("Metadata/plate_") && name.ends_with(".json")
    }

    fn get_or_load_cached(
        &self,
        source_path: &Path,
    ) -> Result<Arc<CachedThreeMfMetadata>, ConverterError> {
        if let Some(cached) = self.metadata_cache.get(source_path) {
            return Ok(cached);
        }
        let built = Arc::new(QuickXmlPlateExtractor::build_cached_metadata(
            self.archive_store.as_ref(),
            source_path,
        )?);
        self.metadata_cache.insert(source_path, Arc::clone(&built));
        Ok(built)
    }

    pub fn convert_file(
        &self,
        source_path: &Path,
        options: &ConversionOptions,
    ) -> Result<ConversionResult, ConverterError> {
        let cached = self.get_or_load_cached(source_path)?;
        let target_spec = self.repo.get_printer_spec(&options.target_printer_id)?;
        let source_config = &cached.source_config;

        let source_bed = Creator5SettingsTransformer::<R>::parse_bed_bounds(source_config);
        let transformed = self
            .settings_transformer
            .transform_project_settings(source_config, options)?;

        let mut replacements: BTreeMap<String, Vec<u8>> = BTreeMap::new();

        // Escribir nuevo Metadata/project_settings.config
        let json_bytes = serde_json::to_vec_pretty(&transformed.config)?;
        replacements.insert("Metadata/project_settings.config".to_string(), json_bytes);

        // Obtener 3D/3dmodel.model desde cache o lectura selectiva si excedia el umbral
        let owned_model_xml;
        let model_xml_bytes: &[u8] = if let Some(ref bytes) = cached.model_xml_bytes {
            bytes.as_slice()
        } else {
            let selected = self
                .archive_store
                .read_selected_entries(source_path, &|name| name == "3D/3dmodel.model")?;
            owned_model_xml = selected
                .into_iter()
                .find(|(k, _)| k == "3D/3dmodel.model")
                .map(|(_, v)| v)
                .ok_or_else(|| ConverterError::InvalidThreeMf("Falta 3D/3dmodel.model".into()))?;
            owned_model_xml.as_slice()
        };

        let (new_model_bytes, recentered) = self.xml_transformer.rewrite_3dmodel_xml_with_bounds(
            model_xml_bytes,
            &cached.parsed_model_meta,
            cached.model_settings.as_ref(),
            &cached.instance_world_bounds,
            source_bed,
            &target_spec,
            options.recenter_if_different_bed,
        )?;
        replacements.insert("3D/3dmodel.model".to_string(), new_model_bytes);

        // Reescribir Metadata/model_settings.config si existe
        if let Some(ref ms_bytes) = cached.model_settings_bytes {
            let new_ms_bytes = self.xml_transformer.rewrite_model_settings_xml(
                ms_bytes,
                transformed.enable_support,
                transformed.filament_count_final,
            )?;
            replacements.insert("Metadata/model_settings.config".to_string(), new_ms_bytes);
        }

        let output_path = Self::build_output_path(
            source_path,
            options.output_dir.as_deref(),
            &target_spec.file_suffix,
        );

        // Copia directa zero-copy para entradas intactas (sin descomprimir ni recomprimir geometrias)
        self.archive_store.copy_and_patch_archive(
            source_path,
            &output_path,
            &replacements,
            &Self::should_strip_entry,
        )?;

        let output_file_name = output_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("salida_CREATOR5.3mf")
            .to_string();

        Ok(ConversionResult {
            source_path: source_path.to_string_lossy().to_string(),
            output_path: output_path.to_string_lossy().to_string(),
            output_file_name,
            target_printer_name: target_spec.name,
            nozzle_diameter: options.nozzle_diameter.clone(),
            applied_process_profile: transformed.applied_process_profile,
            filament_count_final: transformed.filament_count_final,
            preserved_settings_count: transformed.preserved_settings_count,
            recentered,
            warnings: transformed.warnings,
        })
    }
}
