use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use serde_json::{Map, Value};

use crate::infrastructure::paint_decoder::LayerColorBand;
use crate::infrastructure::xml_parser::{Parsed3dModel, ParsedModelSettings};

const MAX_CACHED_ARCHIVES: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    path: PathBuf,
    file_size_bytes: u64,
    modified: Option<SystemTime>,
}

/// Resumen liviano en memoria de un archivo .3mf (sin almacenar geometria masiva de triangulos).
#[derive(Debug, Clone)]
pub struct CachedThreeMfMetadata {
    pub file_size_bytes: u64,
    pub source_config: Map<String, Value>,
    pub model_xml_bytes: Option<Vec<u8>>,
    pub parsed_model_meta: Parsed3dModel,
    pub model_settings: Option<ParsedModelSettings>,
    pub model_settings_bytes: Option<Vec<u8>>,
    pub thumbnails: HashMap<String, Vec<u8>>,
    pub custom_gcode_per_layer_xml: Option<Vec<u8>>,
    pub instance_world_bounds: HashMap<(String, usize), ([f64; 3], [f64; 3])>,
}

impl CachedThreeMfMetadata {
    /// Cachea la lista de bandas de color por placa si es necesario, o expone acceso directo al XML.
    pub fn custom_gcode_bytes(&self) -> Option<&[u8]> {
        self.custom_gcode_per_layer_xml.as_deref()
    }
}

/// Cache thread-safe acotado por archivo/tamaño/mtime para evitar releer 600+ MB entre inspeccion y conversion.
pub struct ThreeMfMetadataCache {
    inner: Mutex<HashMap<CacheKey, (u64, Arc<CachedThreeMfMetadata>)>>,
    seq: Mutex<u64>,
}

impl Default for ThreeMfMetadataCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ThreeMfMetadataCache {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
            seq: Mutex::new(0),
        }
    }

    fn build_key(path: &Path) -> Option<CacheKey> {
        let meta = std::fs::metadata(path).ok()?;
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        Some(CacheKey {
            path: canonical,
            file_size_bytes: meta.len(),
            modified: meta.modified().ok(),
        })
    }

    pub fn get(&self, path: &Path) -> Option<Arc<CachedThreeMfMetadata>> {
        let key = Self::build_key(path)?;
        let mut guard = self.inner.lock().ok()?;
        let mut seq_guard = self.seq.lock().ok()?;
        *seq_guard += 1;
        let tick = *seq_guard;
        if let Some(entry) = guard.get_mut(&key) {
            entry.0 = tick;
            return Some(Arc::clone(&entry.1));
        }
        None
    }

    pub fn insert(&self, path: &Path, value: Arc<CachedThreeMfMetadata>) {
        let Some(key) = Self::build_key(path) else {
            return;
        };
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        let Ok(mut seq_guard) = self.seq.lock() else {
            return;
        };
        *seq_guard += 1;
        let tick = *seq_guard;

        if guard.len() >= MAX_CACHED_ARCHIVES && !guard.contains_key(&key) {
            if let Some(oldest_key) = guard
                .iter()
                .min_by_key(|(_, (t, _))| *t)
                .map(|(k, _)| k.clone())
            {
                guard.remove(&oldest_key);
            }
        }
        guard.insert(key, (tick, value));
    }
}

// Re-export type alias helper check if needed
#[allow(dead_code)]
type _LayerBandCheck = LayerColorBand;
