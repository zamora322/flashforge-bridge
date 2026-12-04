use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::domain::errors::ConverterError;
use crate::domain::ports::ThreeMfArchiveStore;

const IO_BUFFER_BYTES: usize = 256 * 1024;

/// Implementacion ZIP multiplataforma para leer y escribir contenedores .3mf.
pub struct ZipThreeMfArchiveStore;

impl ThreeMfArchiveStore for ZipThreeMfArchiveStore {
    fn read_archive(&self, path: &Path) -> Result<BTreeMap<String, Vec<u8>>, ConverterError> {
        let file = File::open(path)?;
        let mut archive = ZipArchive::new(BufReader::with_capacity(IO_BUFFER_BYTES, file))?;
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
        let mut writer = ZipWriter::new(BufWriter::with_capacity(IO_BUFFER_BYTES, file));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        for (name, data) in entries {
            let zip_name = name.replace('\\', "/");
            writer.start_file(zip_name, options)?;
            writer.write_all(data)?;
        }

        writer.finish()?;
        Ok(())
    }

    fn read_selected_entries(
        &self,
        path: &Path,
        predicate: &(dyn Fn(&str) -> bool + Sync),
    ) -> Result<BTreeMap<String, Vec<u8>>, ConverterError> {
        let file = File::open(path)?;
        let mut archive = ZipArchive::new(BufReader::with_capacity(IO_BUFFER_BYTES, file))?;

        let mut has_3dmodel = false;
        let mut selected_indices: Vec<(usize, String, usize)> = Vec::new();

        for idx in 0..archive.len() {
            let item = archive.by_index_raw(idx)?;
            if item.is_dir() {
                continue;
            }
            let normalized_name = item.name().replace('\\', "/");
            if normalized_name == "3D/3dmodel.model" {
                has_3dmodel = true;
            }
            if predicate(&normalized_name) {
                selected_indices.push((idx, normalized_name, item.size() as usize));
            }
        }

        if !has_3dmodel {
            return Err(ConverterError::InvalidThreeMf(
                "El archivo no contiene '3D/3dmodel.model'".to_string(),
            ));
        }

        let mut entries = BTreeMap::new();
        for (idx, normalized_name, uncomp_size) in selected_indices {
            let mut item = archive.by_index(idx)?;
            let mut buffer = Vec::with_capacity(uncomp_size);
            item.read_to_end(&mut buffer)?;
            entries.insert(normalized_name, buffer);
        }

        Ok(entries)
    }

    fn copy_and_patch_archive(
        &self,
        source_path: &Path,
        output_path: &Path,
        replacements: &BTreeMap<String, Vec<u8>>,
        remove_predicate: &(dyn Fn(&str) -> bool + Sync),
    ) -> Result<(), ConverterError> {
        if let Some(parent) = output_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }

        let same_file = match (
            std::fs::canonicalize(source_path),
            std::fs::canonicalize(output_path),
        ) {
            (Ok(s), Ok(o)) => s == o,
            _ => false,
        };

        let write_path = if same_file {
            output_path.with_extension("3mf.tmp")
        } else {
            output_path.to_path_buf()
        };

        {
            let src_file = File::open(source_path)?;
            let mut archive = ZipArchive::new(BufReader::with_capacity(IO_BUFFER_BYTES, src_file))?;

            let out_file = File::create(&write_path)?;
            let mut writer = ZipWriter::new(BufWriter::with_capacity(IO_BUFFER_BYTES, out_file));
            let patch_options =
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

            let mut written: HashSet<String> = HashSet::new();

            for idx in 0..archive.len() {
                let (normalized_name, is_dir) = {
                    let raw = archive.by_index_raw(idx)?;
                    (raw.name().replace('\\', "/"), raw.is_dir())
                };
                if is_dir {
                    continue;
                }

                if let Some(new_bytes) = replacements.get(&normalized_name) {
                    writer.start_file(&normalized_name, patch_options)?;
                    writer.write_all(new_bytes)?;
                    written.insert(normalized_name);
                } else if remove_predicate(&normalized_name) {
                    continue;
                } else {
                    let raw = archive.by_index_raw(idx)?;
                    writer.raw_copy_file_rename(raw, &normalized_name)?;
                    written.insert(normalized_name);
                }
            }

            for (name, bytes) in replacements {
                let normalized_name = name.replace('\\', "/");
                if !written.contains(&normalized_name) {
                    writer.start_file(&normalized_name, patch_options)?;
                    writer.write_all(bytes)?;
                    written.insert(normalized_name);
                }
            }

            writer.finish()?;
        }

        if same_file {
            std::fs::rename(&write_path, output_path)?;
        }

        Ok(())
    }
}
