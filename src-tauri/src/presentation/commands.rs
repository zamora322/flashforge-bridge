use std::path::Path;
use std::sync::Arc;

use tauri::State;

use crate::application::convert_service::ConvertService;
use crate::application::inspect_service::InspectService;
use crate::application::settings_converter::Creator5SettingsTransformer;
use crate::application::xml_rewriter::QuickXmlModelTransformer;
use crate::domain::errors::ConverterError;
use crate::domain::models::{
    ConversionOptions, ConversionResult, InspectResult, PrinterProfileInfo,
};
use crate::domain::ports::{ProfileRepository, SystemOpener};
use crate::infrastructure::embedded_profiles::EmbeddedProfileRepository;
use crate::infrastructure::metadata_cache::ThreeMfMetadataCache;
use crate::infrastructure::system_opener::NativeSystemOpener;
use crate::infrastructure::zip_archive::ZipThreeMfArchiveStore;

/// Contenedor de inyeccion de dependencias de la aplicacion.
pub struct AppContainer {
    pub repo: Arc<EmbeddedProfileRepository>,
    pub inspect_service: Arc<InspectService<EmbeddedProfileRepository, ZipThreeMfArchiveStore>>,
    pub convert_service: Arc<
        ConvertService<
            EmbeddedProfileRepository,
            ZipThreeMfArchiveStore,
            Creator5SettingsTransformer<EmbeddedProfileRepository>,
            QuickXmlModelTransformer,
        >,
    >,
    pub system_opener: Arc<NativeSystemOpener>,
}

impl AppContainer {
    pub fn build() -> Result<Self, ConverterError> {
        let repo = Arc::new(EmbeddedProfileRepository::load()?);
        let archive_store = Arc::new(ZipThreeMfArchiveStore);
        let metadata_cache = Arc::new(ThreeMfMetadataCache::new());
        let settings_transformer = Arc::new(Creator5SettingsTransformer::new(Arc::clone(&repo)));
        let xml_transformer = Arc::new(QuickXmlModelTransformer);

        let inspect_service = Arc::new(InspectService::new(
            Arc::clone(&repo),
            Arc::clone(&archive_store),
            Arc::clone(&metadata_cache),
        ));
        let convert_service = Arc::new(ConvertService::new(
            Arc::clone(&repo),
            Arc::clone(&archive_store),
            settings_transformer,
            xml_transformer,
            metadata_cache,
        ));
        let system_opener = Arc::new(NativeSystemOpener);

        Ok(Self {
            repo,
            inspect_service,
            convert_service,
            system_opener,
        })
    }
}

#[tauri::command]
pub fn get_profile_catalog(
    state: State<'_, AppContainer>,
) -> Result<PrinterProfileInfo, ConverterError> {
    Ok(state.repo.catalog())
}

#[tauri::command]
pub async fn inspect_3mf_files(
    state: State<'_, AppContainer>,
    paths: Vec<String>,
    options: ConversionOptions,
) -> Result<Vec<InspectResult>, ConverterError> {
    let inspect_service = Arc::clone(&state.inspect_service);
    tauri::async_runtime::spawn_blocking(move || {
        let mut results = Vec::with_capacity(paths.len());
        for p in paths {
            results.push(inspect_service.inspect_file(Path::new(&p), &options)?);
        }
        Ok(results)
    })
    .await
    .map_err(|e| ConverterError::Io(std::io::Error::other(e.to_string())))?
}

#[tauri::command]
pub async fn get_plate_mesh(
    state: State<'_, AppContainer>,
    file_path: String,
    plate_id: usize,
    options: ConversionOptions,
) -> Result<tauri::ipc::Response, ConverterError> {
    let inspect_service = Arc::clone(&state.inspect_service);
    let binary_payload = tauri::async_runtime::spawn_blocking(move || {
        let payload = inspect_service.extract_plate_mesh(Path::new(&file_path), plate_id, &options)?;
        payload.encode_binary_ipc()
    })
    .await
    .map_err(|e| ConverterError::Io(std::io::Error::other(e.to_string())))??;

    Ok(tauri::ipc::Response::new(binary_payload))
}

#[tauri::command]
pub async fn convert_3mf_file(
    state: State<'_, AppContainer>,
    file_path: String,
    options: ConversionOptions,
) -> Result<ConversionResult, ConverterError> {
    let convert_service = Arc::clone(&state.convert_service);
    tauri::async_runtime::spawn_blocking(move || {
        convert_service.convert_file(Path::new(&file_path), &options)
    })
    .await
    .map_err(|e| ConverterError::Io(std::io::Error::other(e.to_string())))?
}

#[tauri::command]
pub async fn convert_3mf_batch(
    state: State<'_, AppContainer>,
    file_paths: Vec<String>,
    options: ConversionOptions,
) -> Result<Vec<ConversionResult>, ConverterError> {
    let convert_service = Arc::clone(&state.convert_service);
    tauri::async_runtime::spawn_blocking(move || {
        let mut results = Vec::with_capacity(file_paths.len());
        for p in file_paths {
            results.push(convert_service.convert_file(Path::new(&p), &options)?);
        }
        Ok(results)
    })
    .await
    .map_err(|e| ConverterError::Io(std::io::Error::other(e.to_string())))?
}

#[tauri::command]
pub fn reveal_in_file_manager(
    state: State<'_, AppContainer>,
    path: String,
) -> Result<(), ConverterError> {
    state.system_opener.reveal_in_file_manager(Path::new(&path))
}

#[tauri::command]
pub fn open_in_slicer(state: State<'_, AppContainer>, path: String) -> Result<(), ConverterError> {
    state.system_opener.open_in_slicer(Path::new(&path))
}

const MAX_LOCALE_FILE_BYTES: u64 = 1_048_576;

pub fn read_validated_locale_file(path: &Path) -> Result<String, ConverterError> {
    let ext_ok = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("json"))
        .unwrap_or(false);
    if !ext_ok {
        return Err(ConverterError::InvalidThreeMf(
            "Language file must have a .json extension".to_string(),
        ));
    }

    let meta = std::fs::metadata(path)?;
    if meta.len() > MAX_LOCALE_FILE_BYTES {
        return Err(ConverterError::InvalidThreeMf(
            "Language file exceeds 1 MB limit".to_string(),
        ));
    }

    Ok(std::fs::read_to_string(path)?)
}

#[tauri::command]
pub fn read_locale_file(path: String) -> Result<String, ConverterError> {
    read_validated_locale_file(Path::new(&path))
}
