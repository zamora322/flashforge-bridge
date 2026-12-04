use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::application::settings_converter::Creator5SettingsTransformer;
use crate::domain::errors::ConverterError;
use crate::domain::models::{ConversionOptions, ConversionResult};
use crate::domain::ports::{
    ProfileRepository, SettingsTransformer, ThreeMfArchiveStore, XmlModelTransformer,
};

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
}

impl<R, A, S, X> ConvertService<R, A, S, X>
where
    R: ProfileRepository,
    A: ThreeMfArchiveStore,
    S: SettingsTransformer,
    X: XmlModelTransformer,
{
    pub fn new(
        repo: Arc<R>,
        archive_store: Arc<A>,
        settings_transformer: Arc<S>,
        xml_transformer: Arc<X>,
    ) -> Self {
        Self {
            repo,
            archive_store,
            settings_transformer,
            xml_transformer,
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

    pub fn convert_file(
        &self,
        source_path: &Path,
        options: &ConversionOptions,
    ) -> Result<ConversionResult, ConverterError> {
        let mut entries = self.archive_store.read_archive(source_path)?;
        let target_spec = self.repo.get_printer_spec(&options.target_printer_id)?;

        let source_config: Map<String, Value> = entries
            .get("Metadata/project_settings.config")
            .map(|b| serde_json::from_slice(b))
            .transpose()?
            .unwrap_or_default();

        let source_bed = Creator5SettingsTransformer::<R>::parse_bed_bounds(&source_config);
        let transformed = self
            .settings_transformer
            .transform_project_settings(&source_config, options)?;

        // Eliminar metadatos exclusivos de Bambu Studio
        let keys_to_remove: Vec<String> = entries
            .keys()
            .filter(|k| Self::should_strip_entry(k))
            .cloned()
            .collect();
        for k in keys_to_remove {
            entries.remove(&k);
        }

        // Escribir nuevo Metadata/project_settings.config
        let json_bytes = serde_json::to_vec_pretty(&transformed.config)?;
        entries.insert("Metadata/project_settings.config".to_string(), json_bytes);

        // Reescribir 3D/3dmodel.model (Application y espaciado entre placas)
        let model_bytes = entries
            .get("3D/3dmodel.model")
            .ok_or_else(|| ConverterError::InvalidThreeMf("Falta 3D/3dmodel.model".into()))?;
        let (new_model_bytes, recentered) = self.xml_transformer.rewrite_3dmodel_xml(
            model_bytes,
            source_bed,
            &target_spec,
            options.recenter_if_different_bed,
        )?;
        entries.insert("3D/3dmodel.model".to_string(), new_model_bytes);

        // Reescribir Metadata/model_settings.config si existe
        if let Some(ms_bytes) = entries.get("Metadata/model_settings.config") {
            let new_ms_bytes = self.xml_transformer.rewrite_model_settings_xml(
                ms_bytes,
                transformed.enable_support,
                transformed.filament_count_final,
            )?;
            entries.insert("Metadata/model_settings.config".to_string(), new_ms_bytes);
        }

        let output_path = Self::build_output_path(
            source_path,
            options.output_dir.as_deref(),
            &target_spec.file_suffix,
        );
        self.archive_store.write_archive(&output_path, &entries)?;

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
