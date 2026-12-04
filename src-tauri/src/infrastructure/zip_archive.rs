use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::domain::errors::ConverterError;
use crate::domain::ports::ThreeMfArchiveStore;

/// Implementacion ZIP multiplataforma para leer y escribir contenedores .3mf.
pub struct ZipThreeMfArchiveStore;

impl ThreeMfArchiveStore for ZipThreeMfArchiveStore {
    fn read_archive(&self, path: &Path) -> Result<BTreeMap<String, Vec<u8>>, ConverterError> {
        let file = File::open(path)?;
        let mut archive = ZipArchive::new(file)?;
        let mut entries = BTreeMap::new();

        for idx in 0..archive.len() {
            let mut item = archive.by_index(idx)?;
            if item.is_dir() {
                continue;
            }
            let normalized_name = item.name().replace('\\', "/");
            let mut buffer = Vec::with_capacity(item.size() as usize);
            item.read_to_end(&mut buffer)?;
            entries.insert(normalized_name, buffer);
        }

        if !entries.contains_key("3D/3dmodel.model") {
            return Err(ConverterError::InvalidThreeMf(
                "El archivo no contiene '3D/3dmodel.model'".to_string(),
            ));
        }

        Ok(entries)
    }

    fn write_archive(
        &self,
        path: &Path,
        entries: &BTreeMap<String, Vec<u8>>,
    ) -> Result<(), ConverterError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let file = File::create(path)?;
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        for (name, data) in entries {
            let zip_name = name.replace('\\', "/");
            writer.start_file(zip_name, options)?;
            writer.write_all(data)?;
        }

        writer.finish()?;
        Ok(())
    }
}
