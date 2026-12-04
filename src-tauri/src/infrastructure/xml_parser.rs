use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use quick_xml::events::Event;
use quick_xml::Reader;
use serde_json::{Map, Value};
use zip::ZipArchive;

use crate::domain::errors::ConverterError;
use crate::domain::models::{
    BedBounds, MeshPartData, PlateDimensions, PlateInfo, PlateMeshPayload, PrinterProfileSpec,
};
use crate::domain::ports::{ParsedModelMetadata, PlateMeshExtractor, ThreeMfArchiveStore};
use crate::infrastructure::metadata_cache::CachedThreeMfMetadata;
use crate::infrastructure::paint_decoder::{
    decode_paint_color, dominant_paint_extruder, is_simple_unsplit_paint_color,
    split_triangle_by_z_bands, LayerColorBand,
};

const FALLBACK_PALETTE: &[&str] = &[
    "#94a3b8", "#f8fafc", "#3b82f6", "#ec4899", "#f97316", "#eab308", "#22c55e", "#06b6d4",
];

const PREVIEW_SIMPLIFY_THRESHOLD: usize = 250_000;
const PREVIEW_TARGET_TRIANGLES: usize = 180_000;
const STREAM_BUF_BYTES: usize = 128 * 1024;
const MAX_CACHED_MODEL_XML_BYTES: usize = 8 * 1024 * 1024;

fn normalize_color_hex(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() >= 6 && hex.bytes().take(6).all(|b| b.is_ascii_hexdigit()) {
        Some(format!("#{}", &hex[..6].to_uppercase()))
    } else {
        None
    }
}

fn is_non_printable_subtype(subtype: &str) -> bool {
    matches!(
        subtype,
        "modifier_part" | "negative_part" | "support_enforcer" | "support_blocker"
    )
}

/// Matriz afin 3MF (`m0..m11` por columnas segun la especificacion 3MF).
#[derive(Debug, Clone, Copy)]
pub struct Matrix3mf {
    pub m: [f64; 12],
}

impl Default for Matrix3mf {
    fn default() -> Self {
        Self {
            m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
        }
    }
}

impl Matrix3mf {
    pub fn parse(raw: Option<&str>) -> Self {
        let Some(s) = raw else {
            return Self::default();
        };
        let mut vals = [0.0f64; 12];
        let mut count = 0usize;
        for token in s.split_whitespace() {
            if count >= 12 {
                return Self::default();
            }
            let Ok(v) = token.parse::<f64>() else {
                return Self::default();
            };
            vals[count] = v;
            count += 1;
        }
        if count == 12 {
            Self { m: vals }
        } else {
            Self::default()
        }
    }

    pub fn format(&self) -> String {
        self.m
            .iter()
            .map(|v| {
                if v.abs() < 1e-12 {
                    "0".to_string()
                } else {
                    format!("{v}")
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[inline]
    pub fn apply(&self, p: [f64; 3]) -> [f64; 3] {
        let [x, y, z] = p;
        let m = &self.m;
        [
            x * m[0] + y * m[3] + z * m[6] + m[9],
            x * m[1] + y * m[4] + z * m[7] + m[10],
            x * m[2] + y * m[5] + z * m[8] + m[11],
        ]
    }

    /// Compone dos transformaciones afines 3MF de modo que `self.mul(rhs).apply(p) == self.apply(rhs.apply(p))`.
    pub fn mul(&self, rhs: &Matrix3mf) -> Matrix3mf {
        let a = &self.m;
        let b = &rhs.m;
        let mut out = [0.0f64; 12];

        for col in 0..3 {
            let off = col * 3;
            let bx = b[off];
            let by = b[off + 1];
            let bz = b[off + 2];
            out[off] = a[0] * bx + a[3] * by + a[6] * bz;
            out[off + 1] = a[1] * bx + a[4] * by + a[7] * bz;
            out[off + 2] = a[2] * bx + a[5] * by + a[8] * bz;
        }

        let tx = self.apply([b[9], b[10], b[11]]);
        out[9] = tx[0];
        out[10] = tx[1];
        out[11] = tx[2];

        Matrix3mf { m: out }
    }

    pub fn determinant(&self) -> f64 {
        let m = &self.m;
        m[0] * (m[4] * m[8] - m[5] * m[7])
            - m[3] * (m[1] * m[8] - m[2] * m[7])
            + m[6] * (m[1] * m[5] - m[2] * m[4])
    }
}

#[derive(Debug, Clone)]
pub struct ParsedTriangle {
    pub indices: [u32; 3],
    pub paint_color: Option<String>,
    pub pid: Option<String>,
    pub p1: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct ComponentRef {
    pub path: String,
    pub object_id: String,
    pub transform: Matrix3mf,
}

#[derive(Debug, Clone)]
pub struct ModelResourceObject {
    pub id: String,
    pub components: Vec<ComponentRef>,
    pub inline_vertices: Vec<[f64; 3]>,
    pub inline_triangles: Vec<ParsedTriangle>,
}

#[derive(Debug, Clone)]
pub struct BuildItem {
    pub object_id: String,
    pub instance_index: usize,
    pub transform: Matrix3mf,
}

#[derive(Debug, Clone)]
pub struct Parsed3dModel {
    pub title: String,
    pub designer: String,
    pub application: String,
    pub resources: HashMap<String, ModelResourceObject>,
    pub build_items: Vec<BuildItem>,
    pub color_groups: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct PartMeta {
    pub id: String,
    pub name: String,
    pub subtype: String,
    pub extruder: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct ObjectMeta {
    pub id: String,
    pub name: String,
    pub extruder: usize,
    pub parts: HashMap<String, PartMeta>,
}

#[derive(Debug, Clone)]
pub struct PlateMeta {
    pub plater_id: usize,
    pub plater_name: String,
    pub thumbnail_file: Option<String>,
    pub instances: Vec<(String, usize)>,
}

#[derive(Debug, Clone)]
pub struct ParsedModelSettings {
    pub objects: HashMap<String, ObjectMeta>,
    pub plates: Vec<PlateMeta>,
}

#[derive(Debug, Clone, Copy)]
struct CompactTriangle {
    indices: [u32; 3],
    paint_offset: u32,
    paint_len: u16,
    pid_idx: u16,
    p1: u32,
}

#[derive(Debug, Clone)]
struct FastObjectMesh {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<CompactTriangle>,
    paint_blob: Vec<u8>,
    pid_names: Vec<String>,
    color_groups: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone)]
pub(crate) struct ObjectMeshGeometry {
    vertices: Vec<[f64; 3]>,
}

#[derive(Debug, Clone, Copy)]
struct BoundsQueryTarget {
    slot: usize,
    matrix: Matrix3mf,
}

#[inline]
fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    let first = needle[0];
    let limit = haystack.len() - needle.len() + 1;
    let mut i = 0usize;
    while i < limit {
        let Some(rel) = haystack[i..limit].iter().position(|&b| b == first) else {
            return None;
        };
        let pos = i + rel;
        if &haystack[pos..pos + needle.len()] == needle {
            return Some(pos);
        }
        i = pos + 1;
    }
    None
}

#[inline]
fn starts_with_tag_name(tag_inner: &[u8], name: &[u8]) -> bool {
    if !tag_inner.starts_with(name) {
        return false;
    }
    match tag_inner.get(name.len()) {
        None => true,
        Some(&b) => b.is_ascii_whitespace() || b == b'/',
    }
}

#[inline]
fn iter_xml_attrs<'a>(mut s: &'a [u8], mut f: impl FnMut(&'a [u8], &'a [u8])) {
    while let Some(eq_rel) = s.iter().position(|&b| b == b'=') {
        let mut name_slice = &s[..eq_rel];
        while let Some((&last, rest)) = name_slice.split_last() {
            if last.is_ascii_whitespace() {
                name_slice = rest;
            } else {
                break;
            }
        }
        let key_start = name_slice
            .iter()
            .rposition(|&b| b.is_ascii_whitespace())
            .map(|p| p + 1)
            .unwrap_or(0);
        let key = &name_slice[key_start..];

        let mut after_eq = &s[eq_rel + 1..];
        while let Some((&first, rest)) = after_eq.split_first() {
            if first.is_ascii_whitespace() {
                after_eq = rest;
            } else {
                break;
            }
        }

        let Some(&quote) = after_eq.first() else {
            break;
        };
        if quote != b'"' && quote != b'\'' {
            s = after_eq;
            continue;
        }
        let val_rest = &after_eq[1..];
        let Some(val_end) = val_rest.iter().position(|&b| b == quote) else {
            break;
        };
        let val = &val_rest[..val_end];
        if !key.is_empty() {
            f(key, val);
        }
        s = &val_rest[val_end + 1..];
    }
}

#[inline]
fn parse_xyz_from_tag(tag_inner: &[u8]) -> Option<[f64; 3]> {
    let mut x = None;
    let mut y = None;
    let mut z = None;
    iter_xml_attrs(&tag_inner[6..], |k, v| {
        if let Ok(s) = std::str::from_utf8(v) {
            match k {
                b"x" => x = s.parse::<f64>().ok(),
                b"y" => y = s.parse::<f64>().ok(),
                b"z" => z = s.parse::<f64>().ok(),
                _ => {}
            }
        }
    });
    Some([x?, y?, z?])
}

#[inline]
fn parse_attr_str_from_tag<'a>(tag_inner: &'a [u8], target: &[u8]) -> Option<&'a str> {
    let mut found: Option<&'a str> = None;
    iter_xml_attrs(tag_inner, |k, v| {
        if found.is_none() && k == target {
            found = std::str::from_utf8(v).ok();
        }
    });
    found
}

/// Escanea solo los `<vertex>` de los `<object>` solicitados en un lector streaming sin parsear `<triangle>` ni alojar geometria.
fn scan_object_vertex_bounds_from_reader<R: Read>(
    mut reader: R,
    queries: &HashMap<String, Vec<BoundsQueryTarget>>,
    slot_bounds: &mut [([f64; 3], [f64; 3], bool)],
) -> Result<(), ConverterError> {
    if queries.is_empty() {
        return Ok(());
    }

    let mut buf = vec![0u8; STREAM_BUF_BYTES];
    let mut filled = 0usize;
    let mut pos = 0usize;
    let mut eof = false;

    let mut active_targets: Option<&[BoundsQueryTarget]> = None;
    let mut local_bounds: Vec<([f64; 3], [f64; 3], bool)> = Vec::new();
    let mut skipping_triangles = false;

    loop {
        if pos > 0 && (pos >= filled || filled - pos < 16384) && !eof {
            let rem = filled - pos;
            if rem > 0 {
                buf.copy_within(pos..filled, 0);
            }
            pos = 0;
            filled = rem;
            if filled == buf.len() {
                buf.resize(buf.len() * 2, 0);
            }
            while filled < buf.len() {
                let n = reader.read(&mut buf[filled..])?;
                if n == 0 {
                    eof = true;
                    break;
                }
                filled += n;
            }
        } else if filled == 0 && !eof {
            while filled < buf.len() {
                let n = reader.read(&mut buf[filled..])?;
                if n == 0 {
                    eof = true;
                    break;
                }
                filled += n;
            }
        }

        if pos >= filled {
            break;
        }

        if skipping_triangles {
            if let Some(rel) = find_subslice(&buf[pos..filled], b"</triangles") {
                let tag_start = pos + rel;
                if let Some(end_rel) = buf[tag_start..filled].iter().position(|&b| b == b'>') {
                    pos = tag_start + end_rel + 1;
                    skipping_triangles = false;
                    continue;
                }
                pos = tag_start;
                if eof {
                    break;
                }
                continue;
            } else {
                if eof {
                    break;
                }
                let keep = 12usize.min(filled - pos);
                pos = filled - keep;
                continue;
            }
        }

        let Some(lt_rel) = buf[pos..filled].iter().position(|&b| b == b'<') else {
            if eof {
                break;
            }
            pos = filled;
            continue;
        };
        let lt = pos + lt_rel;

        let Some(gt_rel) = buf[lt + 1..filled].iter().position(|&b| b == b'>') else {
            if eof {
                break;
            }
            pos = lt;
            if pos == 0 && filled == buf.len() {
                buf.resize(buf.len() * 2, 0);
                while filled < buf.len() {
                    let n = reader.read(&mut buf[filled..])?;
                    if n == 0 {
                        eof = true;
                        break;
                    }
                    filled += n;
                }
            }
            continue;
        };
        let gt = lt + 1 + gt_rel;
        pos = gt + 1;

        let tag = &buf[lt + 1..gt];
        let trimmed_start = tag
            .iter()
            .position(|&b| !b.is_ascii_whitespace())
            .unwrap_or(tag.len());
        let inner = &tag[trimmed_start..];
        if inner.is_empty() || inner[0] == b'?' || inner[0] == b'!' {
            continue;
        }

        if active_targets.is_some() && starts_with_tag_name(inner, b"vertex") {
            if let Some(p) = parse_xyz_from_tag(inner) {
                if let Some(targets) = active_targets {
                    for (idx, qt) in targets.iter().enumerate() {
                        let wp = qt.matrix.apply(p);
                        let (bmin, bmax, seen) = &mut local_bounds[idx];
                        if !*seen {
                            *bmin = wp;
                            *bmax = wp;
                            *seen = true;
                        } else {
                            for axis in 0..3 {
                                if wp[axis] < bmin[axis] {
                                    bmin[axis] = wp[axis];
                                }
                                if wp[axis] > bmax[axis] {
                                    bmax[axis] = wp[axis];
                                }
                            }
                        }
                    }
                }
            }
        } else if starts_with_tag_name(inner, b"triangles") {
            if !inner.ends_with(b"/") {
                skipping_triangles = true;
            }
        } else if starts_with_tag_name(inner, b"object") {
            if let Some(id_str) = parse_attr_str_from_tag(&inner[6..], b"id") {
                if let Some(targets) = queries.get(id_str) {
                    active_targets = Some(targets.as_slice());
                    local_bounds.clear();
                    local_bounds.resize(
                        targets.len(),
                        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3], false),
                    );
                } else {
                    active_targets = None;
                }
            } else {
                active_targets = None;
            }
        } else if starts_with_tag_name(inner, b"/object") {
            if let Some(targets) = active_targets.take() {
                for (idx, qt) in targets.iter().enumerate() {
                    let (lmin, lmax, seen) = local_bounds[idx];
                    if seen {
                        let (gmin, gmax, gseen) = &mut slot_bounds[qt.slot];
                        if !*gseen {
                            *gmin = lmin;
                            *gmax = lmax;
                            *gseen = true;
                        } else {
                            for axis in 0..3 {
                                if lmin[axis] < gmin[axis] {
                                    gmin[axis] = lmin[axis];
                                }
                                if lmax[axis] > gmax[axis] {
                                    gmax[axis] = lmax[axis];
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some(targets) = active_targets.take() {
        for (idx, qt) in targets.iter().enumerate() {
            let (lmin, lmax, seen) = local_bounds[idx];
            if seen {
                let (gmin, gmax, gseen) = &mut slot_bounds[qt.slot];
                if !*gseen {
                    *gmin = lmin;
                    *gmax = lmax;
                    *gseen = true;
                } else {
                    for axis in 0..3 {
                        if lmin[axis] < gmin[axis] {
                            gmin[axis] = lmin[axis];
                        }
                        if lmax[axis] > gmax[axis] {
                            gmax[axis] = lmax[axis];
                        }
                    }
                }
            }
        }
    }

    Ok(())
}

/// Extractor de XML, geometrias y dimensiones por placa de archivos .3mf.
pub struct QuickXmlPlateExtractor;

impl QuickXmlPlateExtractor {
    pub fn detect_source_plate_spacing(application: &str, source_bed_width: f64) -> f64 {
        let app_lower = application.to_lowercase();
        if app_lower.contains("orca-flashforge")
            || app_lower.contains("flashstudio")
            || app_lower.contains("bambustudio-2.3")
        {
            source_bed_width + 50.0
        } else {
            source_bed_width * 1.2
        }
    }

    pub fn parse_3dmodel(xml_bytes: &[u8]) -> Result<Parsed3dModel, ConverterError> {
        Self::parse_3dmodel_with_options(xml_bytes, true)
    }

    pub fn parse_3dmodel_metadata_only(xml_bytes: &[u8]) -> Result<Parsed3dModel, ConverterError> {
        Self::parse_3dmodel_with_options(xml_bytes, false)
    }

    fn parse_3dmodel_with_options(
        xml_bytes: &[u8],
        include_triangles: bool,
    ) -> Result<Parsed3dModel, ConverterError> {
        let mut reader = Reader::from_reader(xml_bytes);
        reader.config_mut().trim_text(true);

        let mut title = String::new();
        let mut designer = String::new();
        let mut application = String::new();
        let mut current_meta_name: Option<String> = None;

        let mut resources: HashMap<String, ModelResourceObject> = HashMap::new();
        let mut current_obj: Option<ModelResourceObject> = None;
        let mut in_mesh = false;
        let mut build_items: Vec<BuildItem> = Vec::new();
        let mut instance_counters: HashMap<String, usize> = HashMap::new();
        let mut color_groups: HashMap<String, Vec<String>> = HashMap::new();
        let mut current_color_group: Option<(String, Vec<String>)> = None;

        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => {
                    let local = e.local_name();
                    match local.as_ref() {
                        b"metadata" => {
                            current_meta_name = Self::attr_val(e, b"name");
                        }
                        b"basematerials" | b"colorgroup" => {
                            if let Some(id) = Self::attr_val(e, b"id") {
                                current_color_group = Some((id, Vec::new()));
                            }
                        }
                        b"base" | b"color" => {
                            if let Some((_, ref mut list)) = current_color_group {
                                let raw = Self::attr_val(e, b"displaycolor")
                                    .or_else(|| Self::attr_val(e, b"color"))
                                    .unwrap_or_default();
                                list.push(
                                    normalize_color_hex(&raw)
                                        .unwrap_or_else(|| "#94A3B8".to_string()),
                                );
                            }
                        }
                        b"object" => {
                            let id = Self::attr_val(e, b"id").unwrap_or_default();
                            current_obj = Some(ModelResourceObject {
                                id,
                                components: Vec::new(),
                                inline_vertices: Vec::new(),
                                inline_triangles: Vec::new(),
                            });
                        }
                        b"mesh" => {
                            in_mesh = true;
                        }
                        b"component" => {
                            if let Some(ref mut obj) = current_obj {
                                let path = Self::attr_val(e, b"p:path")
                                    .or_else(|| Self::attr_val(e, b"path"))
                                    .unwrap_or_default();
                                let oid = Self::attr_val(e, b"objectid").unwrap_or_default();
                                let tr = Matrix3mf::parse(Self::attr_val(e, b"transform").as_deref());
                                obj.components.push(ComponentRef {
                                    path,
                                    object_id: oid,
                                    transform: tr,
                                });
                            }
                        }
                        b"vertex" if in_mesh => {
                            if let Some(ref mut obj) = current_obj {
                                if let Some(v) = Self::parse_vertex_attrs(e) {
                                    obj.inline_vertices.push(v);
                                }
                            }
                        }
                        b"triangle" if in_mesh && include_triangles => {
                            if let Some(ref mut obj) = current_obj {
                                if let Some(t) = Self::parse_triangle_attrs(e) {
                                    obj.inline_triangles.push(t);
                                }
                            }
                        }
                        b"item" => {
                            let oid = Self::attr_val(e, b"objectid").unwrap_or_default();
                            let idx = *instance_counters.entry(oid.clone()).or_insert(0);
                            instance_counters.insert(oid.clone(), idx + 1);
                            let tr = Matrix3mf::parse(Self::attr_val(e, b"transform").as_deref());
                            build_items.push(BuildItem {
                                object_id: oid,
                                instance_index: idx,
                                transform: tr,
                            });
                        }
                        _ => {}
                    }
                }
                Ok(Event::Empty(ref e)) => {
                    let local = e.local_name();
                    match local.as_ref() {
                        b"base" | b"color" => {
                            if let Some((_, ref mut list)) = current_color_group {
                                let raw = Self::attr_val(e, b"displaycolor")
                                    .or_else(|| Self::attr_val(e, b"color"))
                                    .unwrap_or_default();
                                list.push(
                                    normalize_color_hex(&raw)
                                        .unwrap_or_else(|| "#94A3B8".to_string()),
                                );
                            }
                        }
                        b"component" => {
                            if let Some(ref mut obj) = current_obj {
                                let path = Self::attr_val(e, b"p:path")
                                    .or_else(|| Self::attr_val(e, b"path"))
                                    .unwrap_or_default();
                                let oid = Self::attr_val(e, b"objectid").unwrap_or_default();
                                let tr = Matrix3mf::parse(Self::attr_val(e, b"transform").as_deref());
                                obj.components.push(ComponentRef {
                                    path,
                                    object_id: oid,
                                    transform: tr,
                                });
                            }
                        }
                        b"vertex" if in_mesh => {
                            if let Some(ref mut obj) = current_obj {
                                if let Some(v) = Self::parse_vertex_attrs(e) {
                                    obj.inline_vertices.push(v);
                                }
                            }
                        }
                        b"triangle" if in_mesh && include_triangles => {
                            if let Some(ref mut obj) = current_obj {
                                if let Some(t) = Self::parse_triangle_attrs(e) {
                                    obj.inline_triangles.push(t);
                                }
                            }
                        }
                        b"item" => {
                            let oid = Self::attr_val(e, b"objectid").unwrap_or_default();
                            let idx = *instance_counters.entry(oid.clone()).or_insert(0);
                            instance_counters.insert(oid.clone(), idx + 1);
                            let tr = Matrix3mf::parse(Self::attr_val(e, b"transform").as_deref());
                            build_items.push(BuildItem {
                                object_id: oid,
                                instance_index: idx,
                                transform: tr,
                            });
                        }
                        _ => {}
                    }
                }
                Ok(Event::Text(ref e)) => {
                    if let Some(ref key) = current_meta_name {
                        let text = e.unescape().map_err(|err| ConverterError::Xml(err.to_string()))?;
                        match key.as_str() {
                            "Title" => title = text.into_owned(),
                            "Designer" => designer = text.into_owned(),
                            "Application" => application = text.into_owned(),
                            _ => {}
                        }
                    }
                }
                Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                    b"metadata" => current_meta_name = None,
                    b"basematerials" | b"colorgroup" => {
                        if let Some((id, list)) = current_color_group.take() {
                            color_groups.insert(id, list);
                        }
                    }
                    b"mesh" => in_mesh = false,
                    b"object" => {
                        if let Some(obj) = current_obj.take() {
                            resources.insert(obj.id.clone(), obj);
                        }
                    }
                    _ => {}
                },
                Ok(Event::Eof) => break,
                Err(err) => return Err(ConverterError::Xml(err.to_string())),
                _ => {}
            }
            buf.clear();
        }

        Ok(Parsed3dModel {
            title,
            designer,
            application,
            resources,
            build_items,
            color_groups,
        })
    }

    pub fn parse_model_settings(xml_bytes: &[u8]) -> Result<ParsedModelSettings, ConverterError> {
        let mut reader = Reader::from_reader(xml_bytes);
        reader.config_mut().trim_text(true);

        let mut objects: HashMap<String, ObjectMeta> = HashMap::new();
        let mut plates: Vec<PlateMeta> = Vec::new();

        let mut current_obj: Option<ObjectMeta> = None;
        let mut current_part: Option<PartMeta> = None;
        let mut current_plate: Option<PlateMeta> = None;
        let mut in_instance = false;
        let mut inst_obj_id = String::new();
        let mut inst_id: usize = 0;

        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                    b"object" => {
                        let id = Self::attr_val(e, b"id").unwrap_or_default();
                        current_obj = Some(ObjectMeta {
                            id: id.clone(),
                            name: format!("Objeto {id}"),
                            extruder: 1,
                            parts: HashMap::new(),
                        });
                    }
                    b"part" => {
                        let id = Self::attr_val(e, b"id").unwrap_or_default();
                        let subtype = Self::attr_val(e, b"subtype")
                            .unwrap_or_else(|| "normal_part".to_string());
                        current_part = Some(PartMeta {
                            id: id.clone(),
                            name: format!("Parte {id}"),
                            subtype,
                            extruder: None,
                        });
                    }
                    b"plate" => {
                        current_plate = Some(PlateMeta {
                            plater_id: plates.len() + 1,
                            plater_name: String::new(),
                            thumbnail_file: None,
                            instances: Vec::new(),
                        });
                    }
                    b"model_instance" => {
                        in_instance = true;
                        inst_obj_id.clear();
                        inst_id = 0;
                    }
                    b"metadata" => {
                        Self::handle_model_settings_metadata(
                            e,
                            &mut current_obj,
                            &mut current_part,
                            &mut current_plate,
                            in_instance,
                            &mut inst_obj_id,
                            &mut inst_id,
                        );
                    }
                    _ => {}
                },
                Ok(Event::Empty(ref e)) => {
                    if e.local_name().as_ref() == b"metadata" {
                        Self::handle_model_settings_metadata(
                            e,
                            &mut current_obj,
                            &mut current_part,
                            &mut current_plate,
                            in_instance,
                            &mut inst_obj_id,
                            &mut inst_id,
                        );
                    }
                }
                Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                    b"part" => {
                        if let (Some(ref mut obj), Some(part)) = (&mut current_obj, current_part.take()) {
                            obj.parts.insert(part.id.clone(), part);
                        }
                    }
                    b"object" => {
                        if let Some(obj) = current_obj.take() {
                            objects.insert(obj.id.clone(), obj);
                        }
                    }
                    b"model_instance" => {
                        in_instance = false;
                        if let Some(ref mut plate) = current_plate {
                            if !inst_obj_id.is_empty() {
                                plate.instances.push((inst_obj_id.clone(), inst_id));
                            }
                        }
                    }
                    b"plate" => {
                        if let Some(plate) = current_plate.take() {
                            plates.push(plate);
                        }
                    }
                    _ => {}
                },
                Ok(Event::Eof) => break,
                Err(err) => return Err(ConverterError::Xml(err.to_string())),
                _ => {}
            }
            buf.clear();
        }

        Ok(ParsedModelSettings { objects, plates })
    }

    fn handle_model_settings_metadata(
        e: &quick_xml::events::BytesStart<'_>,
        current_obj: &mut Option<ObjectMeta>,
        current_part: &mut Option<PartMeta>,
        current_plate: &mut Option<PlateMeta>,
        in_instance: bool,
        inst_obj_id: &mut String,
        inst_id: &mut usize,
    ) {
        let Some(key) = Self::attr_val(e, b"key") else {
            return;
        };
        let val = Self::attr_val(e, b"value").unwrap_or_default();

        if in_instance {
            match key.as_str() {
                "object_id" => *inst_obj_id = val,
                "instance_id" => *inst_id = val.parse().unwrap_or(0),
                _ => {}
            }
            return;
        }

        if let Some(ref mut part) = current_part {
            match key.as_str() {
                "name" => part.name = val,
                "extruder" => part.extruder = val.parse::<usize>().ok().filter(|&v| v > 0),
                _ => {}
            }
            return;
        }

        if let Some(ref mut obj) = current_obj {
            match key.as_str() {
                "name" => obj.name = val,
                "extruder" => {
                    if let Ok(v) = val.parse::<usize>() {
                        if v > 0 {
                            obj.extruder = v;
                        }
                    }
                }
                _ => {}
            }
            return;
        }

        if let Some(ref mut plate) = current_plate {
            match key.as_str() {
                "plater_id" => plate.plater_id = val.parse().unwrap_or(plate.plater_id),
                "plater_name" => plate.plater_name = val,
                "thumbnail_file" => plate.thumbnail_file = Some(val),
                _ => {}
            }
        }
    }

    /// Parser ultrarrapido zero-alloc por bloque de bytes para `3D/Objects/*.model`.
    fn parse_object_file_meshes_fast(
        xml_bytes: &[u8],
        needed_object_ids: Option<&HashSet<String>>,
    ) -> HashMap<String, FastObjectMesh> {
        let mut map = HashMap::new();
        let mut cur_id: Option<String> = None;

        let approx_verts = (xml_bytes.len() / 180).min(2_000_000);
        let approx_tris = (xml_bytes.len() / 90).min(4_000_000);
        let mut vertices: Vec<[f64; 3]> = Vec::new();
        let mut triangles: Vec<CompactTriangle> = Vec::new();
        let mut paint_blob: Vec<u8> = Vec::new();
        let mut pid_names: Vec<String> = Vec::new();
        let mut pid_lookup: HashMap<String, u16> = HashMap::new();

        let mut color_groups: HashMap<String, Vec<String>> = HashMap::new();
        let mut current_color_group: Option<(String, Vec<String>)> = None;

        let mut pos = 0usize;
        let len = xml_bytes.len();
        while pos < len {
            let Some(lt_rel) = xml_bytes[pos..].iter().position(|&b| b == b'<') else {
                break;
            };
            let lt = pos + lt_rel;
            let Some(gt_rel) = xml_bytes[lt + 1..].iter().position(|&b| b == b'>') else {
                break;
            };
            let gt = lt + 1 + gt_rel;
            pos = gt + 1;

            let tag = &xml_bytes[lt + 1..gt];
            let trim_start = tag
                .iter()
                .position(|&b| !b.is_ascii_whitespace())
                .unwrap_or(tag.len());
            let inner = &tag[trim_start..];
            if inner.is_empty() || inner[0] == b'?' || inner[0] == b'!' {
                continue;
            }

            if cur_id.is_some() && starts_with_tag_name(inner, b"vertex") {
                if let Some(v) = parse_xyz_from_tag(inner) {
                    vertices.push(v);
                }
            } else if cur_id.is_some() && starts_with_tag_name(inner, b"triangle") {
                let mut v1 = None;
                let mut v2 = None;
                let mut v3 = None;
                let mut paint_bytes: Option<&[u8]> = None;
                let mut pid_bytes: Option<&[u8]> = None;
                let mut p1 = u32::MAX;

                iter_xml_attrs(&inner[8..], |k, v| {
                    if k == b"v1" {
                        if let Ok(s) = std::str::from_utf8(v) {
                            v1 = s.parse::<u32>().ok();
                        }
                    } else if k == b"v2" {
                        if let Ok(s) = std::str::from_utf8(v) {
                            v2 = s.parse::<u32>().ok();
                        }
                    } else if k == b"v3" {
                        if let Ok(s) = std::str::from_utf8(v) {
                            v3 = s.parse::<u32>().ok();
                        }
                    } else if k == b"paint_color"
                        || k == b"slic3rpe:mmu_segmentation"
                        || k.ends_with(b"mmu_segmentation")
                    {
                        let trimmed = v.trim_ascii();
                        if !trimmed.is_empty() {
                            paint_bytes = Some(trimmed);
                        }
                    } else if k == b"pid" {
                        let trimmed = v.trim_ascii();
                        if !trimmed.is_empty() {
                            pid_bytes = Some(trimmed);
                        }
                    } else if k == b"p1" {
                        if let Ok(s) = std::str::from_utf8(v) {
                            if let Ok(parsed) = s.parse::<u32>() {
                                p1 = parsed;
                            }
                        }
                    }
                });

                if let (Some(i1), Some(i2), Some(i3)) = (v1, v2, v3) {
                    let (paint_offset, paint_len) = if let Some(pb) = paint_bytes {
                        let plen = pb.len().min(u16::MAX as usize);
                        let off = paint_blob.len() as u32;
                        paint_blob.extend_from_slice(&pb[..plen]);
                        (off, plen as u16)
                    } else {
                        (0, 0)
                    };

                    let pid_idx = if let Some(pb) = pid_bytes {
                        if let Ok(pid_str) = std::str::from_utf8(pb) {
                            if let Some(&existing) = pid_lookup.get(pid_str) {
                                existing
                            } else if pid_names.len() < u16::MAX as usize {
                                let new_idx = pid_names.len() as u16;
                                pid_names.push(pid_str.to_string());
                                pid_lookup.insert(pid_str.to_string(), new_idx);
                                new_idx
                            } else {
                                u16::MAX
                            }
                        } else {
                            u16::MAX
                        }
                    } else {
                        u16::MAX
                    };

                    triangles.push(CompactTriangle {
                        indices: [i1, i2, i3],
                        paint_offset,
                        paint_len,
                        pid_idx,
                        p1,
                    });
                }
            } else if starts_with_tag_name(inner, b"object") {
                let oid = parse_attr_str_from_tag(&inner[6..], b"id")
                    .unwrap_or_default()
                    .to_string();
                let wanted = needed_object_ids.map_or(true, |set| set.contains(&oid));
                if wanted && !oid.is_empty() {
                    cur_id = Some(oid);
                    vertices.clear();
                    triangles.clear();
                    paint_blob.clear();
                    pid_names.clear();
                    pid_lookup.clear();
                    if vertices.capacity() == 0 && approx_verts > 0 {
                        vertices.reserve(approx_verts);
                    }
                    if triangles.capacity() == 0 && approx_tris > 0 {
                        triangles.reserve(approx_tris);
                    }
                } else {
                    cur_id = None;
                    // Saltar directamente hasta </object> si este objeto no es requerido
                    if !inner.ends_with(b"/") {
                        if let Some(end_rel) = find_subslice(&xml_bytes[pos..], b"</object") {
                            let end_tag = pos + end_rel;
                            if let Some(gt2) = xml_bytes[end_tag..].iter().position(|&b| b == b'>') {
                                pos = end_tag + gt2 + 1;
                            }
                        }
                    }
                }
            } else if starts_with_tag_name(inner, b"/object") {
                if let Some(id) = cur_id.take() {
                    map.insert(
                        id,
                        FastObjectMesh {
                            vertices: std::mem::take(&mut vertices),
                            triangles: std::mem::take(&mut triangles),
                            paint_blob: std::mem::take(&mut paint_blob),
                            pid_names: std::mem::take(&mut pid_names),
                            color_groups: color_groups.clone(),
                        },
                    );
                }
            } else if starts_with_tag_name(inner, b"basematerials")
                || starts_with_tag_name(inner, b"colorgroup")
            {
                let start_off = if starts_with_tag_name(inner, b"basematerials") {
                    13
                } else {
                    10
                };
                if let Some(id) = parse_attr_str_from_tag(&inner[start_off..], b"id") {
                    current_color_group = Some((id.to_string(), Vec::new()));
                }
            } else if starts_with_tag_name(inner, b"base") || starts_with_tag_name(inner, b"color")
            {
                if let Some((_, ref mut list)) = current_color_group {
                    let start_off = if starts_with_tag_name(inner, b"base") { 4 } else { 5 };
                    let raw = parse_attr_str_from_tag(&inner[start_off..], b"displaycolor")
                        .or_else(|| parse_attr_str_from_tag(&inner[start_off..], b"color"))
                        .unwrap_or_default();
                    list.push(
                        normalize_color_hex(raw).unwrap_or_else(|| "#94A3B8".to_string()),
                    );
                }
            } else if starts_with_tag_name(inner, b"/basematerials")
                || starts_with_tag_name(inner, b"/colorgroup")
            {
                if let Some((id, list)) = current_color_group.take() {
                    color_groups.insert(id, list);
                }
            }
        }

        if let Some(id) = cur_id.take() {
            map.insert(
                id,
                FastObjectMesh {
                    vertices,
                    triangles,
                    paint_blob,
                    pid_names,
                    color_groups,
                },
            );
        }

        map
    }

    fn parse_object_file_meshes(
        xml_bytes: &[u8],
    ) -> Result<HashMap<String, ObjectMeshGeometry>, ConverterError> {
        let fast = Self::parse_object_file_meshes_fast(xml_bytes, None);
        let mut out = HashMap::with_capacity(fast.len());
        for (id, fm) in fast {
            out.insert(
                id,
                ObjectMeshGeometry {
                    vertices: fm.vertices,
                },
            );
        }
        Ok(out)
    }

    fn attr_val(e: &quick_xml::events::BytesStart<'_>, target: &[u8]) -> Option<String> {
        for attr in e.attributes().flatten() {
            if attr.key.as_ref() == target {
                return String::from_utf8(attr.value.to_vec()).ok();
            }
        }
        None
    }

    fn parse_vertex_attrs(e: &quick_xml::events::BytesStart<'_>) -> Option<[f64; 3]> {
        let mut x = None;
        let mut y = None;
        let mut z = None;
        for attr in e.attributes().flatten() {
            let val = std::str::from_utf8(attr.value.as_ref()).ok()?;
            match attr.key.as_ref() {
                b"x" => x = val.parse::<f64>().ok(),
                b"y" => y = val.parse::<f64>().ok(),
                b"z" => z = val.parse::<f64>().ok(),
                _ => {}
            }
        }
        Some([x?, y?, z?])
    }

    fn parse_triangle_attrs(e: &quick_xml::events::BytesStart<'_>) -> Option<ParsedTriangle> {
        let mut v1 = None;
        let mut v2 = None;
        let mut v3 = None;
        let mut paint_color = None;
        let mut pid = None;
        let mut p1 = None;
        for attr in e.attributes().flatten() {
            let Ok(val) = std::str::from_utf8(attr.value.as_ref()) else {
                continue;
            };
            let key = attr.key.as_ref();
            if key == b"v1" {
                v1 = val.parse::<u32>().ok();
            } else if key == b"v2" {
                v2 = val.parse::<u32>().ok();
            } else if key == b"v3" {
                v3 = val.parse::<u32>().ok();
            } else if key == b"paint_color"
                || key == b"slic3rpe:mmu_segmentation"
                || key.ends_with(b"mmu_segmentation")
            {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    paint_color = Some(trimmed.to_string());
                }
            } else if key == b"pid" {
                if !val.trim().is_empty() {
                    pid = Some(val.trim().to_string());
                }
            } else if key == b"p1" {
                p1 = val.parse::<usize>().ok();
            }
        }
        Some(ParsedTriangle {
            indices: [v1?, v2?, v3?],
            paint_color,
            pid,
            p1,
        })
    }

    fn parse_layer_color_changes_from_bytes(
        xml_bytes: Option<&[u8]>,
        plate_id: usize,
    ) -> Vec<LayerColorBand> {
        let Some(xml_bytes) = xml_bytes else {
            return Vec::new();
        };
        let mut reader = Reader::from_reader(xml_bytes);
        reader.config_mut().trim_text(true);

        let mut bands = Vec::new();
        let mut in_plate = false;
        let mut plate_matches: Option<bool> = None;
        let mut current_plate_bands: Vec<LayerColorBand> = Vec::new();
        let mut buf = Vec::new();

        let push_layer = |e: &quick_xml::events::BytesStart<'_>, target: &mut Vec<LayerColorBand>| {
            let Some(top_z) = Self::attr_val(e, b"top_z").and_then(|s| s.parse::<f64>().ok()) else {
                return;
            };
            let layer_type = Self::attr_val(e, b"type");
            let extruder = Self::attr_val(e, b"extruder")
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|&v| v > 0);
            let color_hex = Self::attr_val(e, b"color").and_then(|c| normalize_color_hex(&c));

            let is_color_change = color_hex.is_some()
                || (extruder.is_some()
                    && !matches!(
                        layer_type.as_deref(),
                        Some("1") | Some("3") | Some("PausePrint") | Some("Custom")
                    ));
            if is_color_change {
                target.push(LayerColorBand {
                    top_z,
                    extruder,
                    color_hex,
                });
            }
        };

        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                    b"plate" => {
                        in_plate = true;
                        plate_matches = None;
                        current_plate_bands.clear();
                    }
                    b"plate_info" if in_plate => {
                        if let Some(id) =
                            Self::attr_val(e, b"id").and_then(|s| s.parse::<usize>().ok())
                        {
                            plate_matches = Some(id == plate_id);
                        }
                    }
                    b"layer" => {
                        if in_plate {
                            push_layer(e, &mut current_plate_bands);
                        } else if plate_id == 1 {
                            push_layer(e, &mut bands);
                        }
                    }
                    _ => {}
                },
                Ok(Event::Empty(ref e)) => match e.local_name().as_ref() {
                    b"plate_info" if in_plate => {
                        if let Some(id) =
                            Self::attr_val(e, b"id").and_then(|s| s.parse::<usize>().ok())
                        {
                            plate_matches = Some(id == plate_id);
                        }
                    }
                    b"layer" => {
                        if in_plate {
                            push_layer(e, &mut current_plate_bands);
                        } else if plate_id == 1 {
                            push_layer(e, &mut bands);
                        }
                    }
                    _ => {}
                },
                Ok(Event::End(ref e)) if e.local_name().as_ref() == b"plate" => {
                    let matched = plate_matches.unwrap_or(plate_id == 1);
                    if matched && !current_plate_bands.is_empty() {
                        bands.extend(current_plate_bands.drain(..));
                    } else {
                        current_plate_bands.clear();
                    }
                    in_plate = false;
                    plate_matches = None;
                }
                Ok(Event::Eof) => break,
                Err(_) => break,
                _ => {}
            }
            buf.clear();
        }

        bands.sort_by(|a, b| {
            a.top_z
                .partial_cmp(&b.top_z)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut deduped: Vec<LayerColorBand> = Vec::with_capacity(bands.len());
        for band in bands {
            if let Some(last) = deduped.last_mut() {
                if (last.top_z - band.top_z).abs() < 1e-4 {
                    *last = band;
                    continue;
                }
            }
            deduped.push(band);
        }
        deduped
    }

    pub(crate) fn load_object_files_cache(
        entries: &BTreeMap<String, Vec<u8>>,
    ) -> Result<HashMap<String, HashMap<String, ObjectMeshGeometry>>, ConverterError> {
        let mut cache = HashMap::new();
        for (path, bytes) in entries {
            if path.starts_with("3D/Objects/") && path.ends_with(".model") {
                let parsed = Self::parse_object_file_meshes(bytes)?;
                cache.insert(path.clone(), parsed);
            }
        }
        Ok(cache)
    }

    /// Calcula en paralelo las cajas envolventes mundiales por instancia escaneando unicamente `<vertex>` directamente del ZIP.
    pub(crate) fn compute_instance_world_bounds_from_zip(
        file_path: &Path,
        parsed_model: &Parsed3dModel,
        model_settings: Option<&ParsedModelSettings>,
    ) -> Result<HashMap<(String, usize), ([f64; 3], [f64; 3])>, ConverterError> {
        let total_items = parsed_model.build_items.len();
        if total_items == 0 {
            return Ok(HashMap::new());
        }

        let mut slot_bounds: Vec<([f64; 3], [f64; 3], bool)> =
            vec![([f64::INFINITY; 3], [f64::NEG_INFINITY; 3], false); total_items];

        // Mapear cada archivo externo -> { object_id -> Vec<BoundsQueryTarget> }
        let mut external_queries: BTreeMap<String, HashMap<String, Vec<BoundsQueryTarget>>> =
            BTreeMap::new();

        let extend_inline =
            |verts: &[[f64; 3]], mat: &Matrix3mf, slot_entry: &mut ([f64; 3], [f64; 3], bool)| {
                for &v in verts {
                    let wp = mat.apply(v);
                    if !slot_entry.2 {
                        slot_entry.0 = wp;
                        slot_entry.1 = wp;
                        slot_entry.2 = true;
                    } else {
                        for axis in 0..3 {
                            if wp[axis] < slot_entry.0[axis] {
                                slot_entry.0[axis] = wp[axis];
                            }
                            if wp[axis] > slot_entry.1[axis] {
                                slot_entry.1[axis] = wp[axis];
                            }
                        }
                    }
                }
            };

        for (slot_idx, item) in parsed_model.build_items.iter().enumerate() {
            let Some(res_obj) = parsed_model.resources.get(&item.object_id) else {
                continue;
            };
            let obj_meta = model_settings.and_then(|ms| ms.objects.get(&item.object_id));

            if res_obj.components.is_empty() && !res_obj.inline_vertices.is_empty() {
                extend_inline(
                    &res_obj.inline_vertices,
                    &item.transform,
                    &mut slot_bounds[slot_idx],
                );
                continue;
            }

            for comp in &res_obj.components {
                if let Some(pm) = obj_meta.and_then(|m| m.parts.get(&comp.object_id)) {
                    if is_non_printable_subtype(&pm.subtype) {
                        continue;
                    }
                }
                let combined = item.transform.mul(&comp.transform);
                if comp.path.trim().is_empty() {
                    if let Some(local_obj) = parsed_model.resources.get(&comp.object_id) {
                        if !local_obj.inline_vertices.is_empty() {
                            extend_inline(
                                &local_obj.inline_vertices,
                                &combined,
                                &mut slot_bounds[slot_idx],
                            );
                        }
                    }
                    continue;
                }
                let norm_path = comp.path.trim_start_matches('/').replace('\\', "/");
                external_queries
                    .entry(norm_path)
                    .or_default()
                    .entry(comp.object_id.clone())
                    .or_default()
                    .push(BoundsQueryTarget {
                        slot: slot_idx,
                        matrix: combined,
                    });
            }
        }

        if !external_queries.is_empty() {
            let jobs: Vec<(String, HashMap<String, Vec<BoundsQueryTarget>>)> =
                external_queries.into_iter().collect();
            let worker_count = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .min(jobs.len())
                .max(1);

            if worker_count <= 1 {
                let file = File::open(file_path)?;
                let mut archive =
                    ZipArchive::new(BufReader::with_capacity(STREAM_BUF_BYTES, file))?;
                let mut name_to_idx: HashMap<String, usize> = HashMap::new();
                for i in 0..archive.len() {
                    if let Ok(raw) = archive.by_index_raw(i) {
                        if !raw.is_dir() {
                            name_to_idx.insert(raw.name().replace('\\', "/"), i);
                        }
                    }
                }
                for (norm_path, obj_queries) in &jobs {
                    if let Some(&idx) = name_to_idx.get(norm_path) {
                        let entry = archive.by_index(idx)?;
                        scan_object_vertex_bounds_from_reader(
                            BufReader::with_capacity(STREAM_BUF_BYTES, entry),
                            obj_queries,
                            &mut slot_bounds,
                        )?;
                    }
                }
            } else {
                let chunk_size = (jobs.len() + worker_count - 1) / worker_count;
                let partial_results: Vec<Result<Vec<([f64; 3], [f64; 3], bool)>, ConverterError>> =
                    std::thread::scope(|s| {
                        let handles: Vec<_> = jobs
                            .chunks(chunk_size)
                            .map(|chunk| {
                                s.spawn(move || -> Result<Vec<([f64; 3], [f64; 3], bool)>, ConverterError> {
                                    let mut local_slots = vec![
                                        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3], false);
                                        total_items
                                    ];
                                    let file = File::open(file_path)?;
                                    let mut archive = ZipArchive::new(BufReader::with_capacity(
                                        STREAM_BUF_BYTES,
                                        file,
                                    ))?;
                                    let mut name_to_idx: HashMap<String, usize> = HashMap::new();
                                    for i in 0..archive.len() {
                                        if let Ok(raw) = archive.by_index_raw(i) {
                                            if !raw.is_dir() {
                                                name_to_idx
                                                    .insert(raw.name().replace('\\', "/"), i);
                                            }
                                        }
                                    }
                                    for (norm_path, obj_queries) in chunk {
                                        if let Some(&idx) = name_to_idx.get(norm_path) {
                                            let entry = archive.by_index(idx)?;
                                            scan_object_vertex_bounds_from_reader(
                                                BufReader::with_capacity(STREAM_BUF_BYTES, entry),
                                                obj_queries,
                                                &mut local_slots,
                                            )?;
                                        }
                                    }
                                    Ok(local_slots)
                                })
                            })
                            .collect();

                        handles
                            .into_iter()
                            .map(|h| {
                                h.join().unwrap_or_else(|_| {
                                    Err(ConverterError::InvalidThreeMf(
                                        "Error en worker paralelo de geometria".to_string(),
                                    ))
                                })
                            })
                            .collect()
                    });

                for part_res in partial_results {
                    let local_slots = part_res?;
                    for (slot_idx, (lmin, lmax, seen)) in local_slots.into_iter().enumerate() {
                        if seen {
                            let (gmin, gmax, gseen) = &mut slot_bounds[slot_idx];
                            if !*gseen {
                                *gmin = lmin;
                                *gmax = lmax;
                                *gseen = true;
                            } else {
                                for axis in 0..3 {
                                    if lmin[axis] < gmin[axis] {
                                        gmin[axis] = lmin[axis];
                                    }
                                    if lmax[axis] > gmax[axis] {
                                        gmax[axis] = lmax[axis];
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        let mut map = HashMap::with_capacity(total_items);
        for (slot_idx, item) in parsed_model.build_items.iter().enumerate() {
            let (bmin, bmax, seen) = slot_bounds[slot_idx];
            if seen && bmin[0].is_finite() {
                map.insert((item.object_id.clone(), item.instance_index), (bmin, bmax));
            }
        }
        Ok(map)
    }

    /// Lee solo las entradas pequenas del .3mf + escanea bounds en streaming paralelo para construir el cache liviano.
    pub(crate) fn build_cached_metadata<A: ThreeMfArchiveStore>(
        archive_store: &A,
        file_path: &Path,
    ) -> Result<CachedThreeMfMetadata, ConverterError> {
        let meta = std::fs::metadata(file_path)?;
        let small_entries = archive_store.read_selected_entries(file_path, &|name| {
            name == "3D/3dmodel.model"
                || name == "Metadata/project_settings.config"
                || name == "Metadata/model_settings.config"
                || name == "Metadata/custom_gcode_per_layer.xml"
                || name == "Metadata/plate_1.png"
                || name == "Auxiliaries/.thumbnails/thumbnail_3mf.png"
                || (name.starts_with("Metadata/") && name.ends_with(".png"))
        })?;

        let source_config: Map<String, Value> = small_entries
            .get("Metadata/project_settings.config")
            .map(|b| serde_json::from_slice(b))
            .transpose()?
            .unwrap_or_default();

        let model_bytes = small_entries
            .get("3D/3dmodel.model")
            .ok_or_else(|| ConverterError::InvalidThreeMf("Falta 3D/3dmodel.model".into()))?;
        let parsed_model_meta = Self::parse_3dmodel_metadata_only(model_bytes)?;
        let model_xml_bytes = if model_bytes.len() <= MAX_CACHED_MODEL_XML_BYTES {
            Some(model_bytes.clone())
        } else {
            None
        };

        let model_settings_bytes = small_entries.get("Metadata/model_settings.config").cloned();
        let model_settings = model_settings_bytes
            .as_deref()
            .map(Self::parse_model_settings)
            .transpose()?;

        let mut thumbnails = HashMap::new();
        for (k, v) in &small_entries {
            if k.ends_with(".png") {
                thumbnails.insert(k.clone(), v.clone());
            }
        }

        let custom_gcode_per_layer_xml =
            small_entries.get("Metadata/custom_gcode_per_layer.xml").cloned();

        let instance_world_bounds = Self::compute_instance_world_bounds_from_zip(
            file_path,
            &parsed_model_meta,
            model_settings.as_ref(),
        )?;

        Ok(CachedThreeMfMetadata {
            file_size_bytes: meta.len(),
            source_config,
            model_xml_bytes,
            parsed_model_meta,
            model_settings,
            model_settings_bytes,
            thumbnails,
            custom_gcode_per_layer_xml,
            instance_world_bounds,
        })
    }

    pub(crate) fn compute_plate_bounds_from_map(
        instance_world_bounds: &HashMap<(String, usize), ([f64; 3], [f64; 3])>,
        instances: &[(String, usize)],
    ) -> Option<([f64; 3], [f64; 3])> {
        let mut world_min = [f64::INFINITY; 3];
        let mut world_max = [f64::NEG_INFINITY; 3];
        let mut found = false;

        for (oid, inst_idx) in instances {
            let bounds_opt = instance_world_bounds
                .get(&(oid.clone(), *inst_idx))
                .or_else(|| {
                    instance_world_bounds
                        .iter()
                        .find(|((k_oid, _), _)| k_oid == oid)
                        .map(|(_, v)| v)
                });
            if let Some((bmin, bmax)) = bounds_opt {
                for axis in 0..3 {
                    world_min[axis] = world_min[axis].min(bmin[axis]);
                    world_max[axis] = world_max[axis].max(bmax[axis]);
                }
                found = true;
            }
        }

        if found && world_min[0].is_finite() {
            Some((world_min, world_max))
        } else {
            None
        }
    }

    pub(crate) fn compute_plate_world_bounds(
        parsed_model: &Parsed3dModel,
        model_settings: Option<&ParsedModelSettings>,
        object_cache: &HashMap<String, HashMap<String, ObjectMeshGeometry>>,
        instances: &[(String, usize)],
    ) -> Option<([f64; 3], [f64; 3])> {
        let mut world_min = [f64::INFINITY; 3];
        let mut world_max = [f64::NEG_INFINITY; 3];
        let mut found = false;

        let mut extend_verts =
            |verts: &[[f64; 3]], apply_transform: &dyn Fn([f64; 3]) -> [f64; 3]| {
                for &v in verts {
                    let wp = apply_transform(v);
                    for i in 0..3 {
                        world_min[i] = world_min[i].min(wp[i]);
                        world_max[i] = world_max[i].max(wp[i]);
                    }
                    found = true;
                }
            };

        for (obj_id, inst_idx) in instances {
            let Some(build_item) = parsed_model
                .build_items
                .iter()
                .find(|it| &it.object_id == obj_id && it.instance_index == *inst_idx)
                .or_else(|| parsed_model.build_items.iter().find(|it| &it.object_id == obj_id))
            else {
                continue;
            };
            let Some(res_obj) = parsed_model.resources.get(obj_id) else {
                continue;
            };
            let obj_meta = model_settings.and_then(|ms| ms.objects.get(obj_id));

            if res_obj.components.is_empty() && !res_obj.inline_vertices.is_empty() {
                extend_verts(&res_obj.inline_vertices, &|v| build_item.transform.apply(v));
                continue;
            }

            for comp in &res_obj.components {
                let part_meta = obj_meta.and_then(|m| m.parts.get(&comp.object_id));
                if let Some(pm) = part_meta {
                    if is_non_printable_subtype(&pm.subtype) {
                        continue;
                    }
                }
                if comp.path.trim().is_empty() {
                    if let Some(local_obj) = parsed_model.resources.get(&comp.object_id) {
                        if !local_obj.inline_vertices.is_empty() {
                            extend_verts(&local_obj.inline_vertices, &|v| {
                                build_item.transform.apply(comp.transform.apply(v))
                            });
                        }
                    }
                    continue;
                }
                let norm_path = comp.path.trim_start_matches('/').to_string();
                let Some(geom) = object_cache
                    .get(&comp.path)
                    .or_else(|| object_cache.get(&norm_path))
                    .and_then(|m| m.get(&comp.object_id))
                else {
                    continue;
                };
                extend_verts(&geom.vertices, &|v| {
                    build_item.transform.apply(comp.transform.apply(v))
                });
            }
        }

        if found && world_min[0].is_finite() {
            Some((world_min, world_max))
        } else {
            None
        }
    }

    pub(crate) fn compute_plate_dimensions_from_bounds(
        world_bounds: Option<([f64; 3], [f64; 3])>,
        application: &str,
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        recenter_if_different_bed: bool,
    ) -> (PlateDimensions, f64, f64, f64, f64) {
        let dst_cx = target_spec.bed_origin_x + target_spec.bed_width / 2.0;
        let dst_cy = target_spec.bed_origin_y + target_spec.bed_depth / 2.0;

        let Some((world_min, world_max)) = world_bounds else {
            return (
                PlateDimensions {
                    width_mm: 0.0,
                    depth_mm: 0.0,
                    height_mm: 0.0,
                    margin_x_mm: target_spec.bed_width / 2.0,
                    margin_y_mm: target_spec.bed_depth / 2.0,
                    fits_bed: true,
                },
                0.0,
                0.0,
                0.0,
                0.0,
            );
        };

        let source_spacing_x = Self::detect_source_plate_spacing(application, source_bed.width());
        let source_spacing_y = Self::detect_source_plate_spacing(application, source_bed.depth());

        let cx = (world_min[0] + world_max[0]) / 2.0;
        let cy = (world_min[1] + world_max[1]) / 2.0;
        let src_cx = source_bed.center_x();
        let src_cy = source_bed.center_y();

        let col = ((cx - src_cx) / source_spacing_x).round();
        let row = ((cy - src_cy) / source_spacing_y).round();
        let different_origin = (source_bed.min_x - target_spec.bed_origin_x).abs() > 0.5
            || (source_bed.min_y - target_spec.bed_origin_y).abs() > 0.5;

        let (dx, dy) = if recenter_if_different_bed {
            (dst_cx - cx, dst_cy - cy)
        } else if different_origin {
            (
                dst_cx - (col * source_spacing_x + src_cx),
                dst_cy - (row * source_spacing_y + src_cy),
            )
        } else {
            (-col * source_spacing_x, -row * source_spacing_y)
        };
        let dz = -world_min[2];

        let width_mm = (world_max[0] - world_min[0]).max(0.0);
        let depth_mm = (world_max[1] - world_min[1]).max(0.0);
        let height_mm = (world_max[2] - world_min[2]).max(0.0);

        let local_min_x = world_min[0] + dx;
        let local_max_x = world_max[0] + dx;
        let local_min_y = world_min[1] + dy;
        let local_max_y = world_max[1] + dy;

        let bed_min_x = target_spec.bed_origin_x;
        let bed_max_x = target_spec.bed_origin_x + target_spec.bed_width;
        let bed_min_y = target_spec.bed_origin_y;
        let bed_max_y = target_spec.bed_origin_y + target_spec.bed_depth;

        let margin_x_mm = (local_min_x - bed_min_x).min(bed_max_x - local_max_x).max(0.0);
        let margin_y_mm = (local_min_y - bed_min_y).min(bed_max_y - local_max_y).max(0.0);
        let fits_bed = local_min_x >= bed_min_x - 0.5
            && local_max_x <= bed_max_x + 0.5
            && local_min_y >= bed_min_y - 0.5
            && local_max_y <= bed_max_y + 0.5
            && height_mm <= target_spec.bed_height + 0.5;

        (
            PlateDimensions {
                width_mm: (width_mm * 10.0).round() / 10.0,
                depth_mm: (depth_mm * 10.0).round() / 10.0,
                height_mm: (height_mm * 10.0).round() / 10.0,
                margin_x_mm: (margin_x_mm * 10.0).round() / 10.0,
                margin_y_mm: (margin_y_mm * 10.0).round() / 10.0,
                fits_bed,
            },
            dx,
            dy,
            dz,
            world_min[2],
        )
    }

    pub(crate) fn inspect_from_cached(
        cached: &CachedThreeMfMetadata,
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        recenter_if_different_bed: bool,
    ) -> ParsedModelMetadata {
        let mut plates = Vec::new();
        if let Some(ref ms) = cached.model_settings {
            for pm in &ms.plates {
                let wb = Self::compute_plate_bounds_from_map(
                    &cached.instance_world_bounds,
                    &pm.instances,
                );
                let (dims, _, _, _, _) = Self::compute_plate_dimensions_from_bounds(
                    wb,
                    &cached.parsed_model_meta.application,
                    source_bed,
                    target_spec,
                    recenter_if_different_bed,
                );
                let thumb = pm
                    .thumbnail_file
                    .as_ref()
                    .and_then(|p| {
                        let clean = p.trim_start_matches('/').replace('\\', "/");
                        cached
                            .thumbnails
                            .get(p)
                            .or_else(|| cached.thumbnails.get(&clean))
                    })
                    .map(|bytes| format!("data:image/png;base64,{}", BASE64.encode(bytes)));
                let object_ids = pm.instances.iter().map(|(oid, _)| oid.clone()).collect();
                plates.push(PlateInfo {
                    plate_id: pm.plater_id,
                    name: if pm.plater_name.is_empty() {
                        format!("Plate {}", pm.plater_id)
                    } else {
                        pm.plater_name.clone()
                    },
                    object_count: pm.instances.len(),
                    thumbnail_data_url: thumb,
                    dimensions: dims,
                    object_ids,
                });
            }
        }

        if plates.is_empty() {
            let all_instances: Vec<(String, usize)> = cached
                .parsed_model_meta
                .build_items
                .iter()
                .map(|b| (b.object_id.clone(), b.instance_index))
                .collect();
            let wb = Self::compute_plate_bounds_from_map(
                &cached.instance_world_bounds,
                &all_instances,
            );
            let (dims, _, _, _, _) = Self::compute_plate_dimensions_from_bounds(
                wb,
                &cached.parsed_model_meta.application,
                source_bed,
                target_spec,
                recenter_if_different_bed,
            );
            let thumb = cached
                .thumbnails
                .get("Metadata/plate_1.png")
                .or_else(|| cached.thumbnails.get("Auxiliaries/.thumbnails/thumbnail_3mf.png"))
                .map(|bytes| format!("data:image/png;base64,{}", BASE64.encode(bytes)));
            plates.push(PlateInfo {
                plate_id: 1,
                name: "Plate 1".to_string(),
                object_count: all_instances.len(),
                thumbnail_data_url: thumb,
                dimensions: dims,
                object_ids: all_instances.into_iter().map(|(id, _)| id).collect(),
            });
        }

        ParsedModelMetadata {
            title: cached.parsed_model_meta.title.clone(),
            designer: cached.parsed_model_meta.designer.clone(),
            plates,
        }
    }

    fn resolve_color_hex(
        extruder_idx: usize,
        filament_colors: &[String],
        fallback_hex: Option<&str>,
    ) -> String {
        if let Some(raw) = filament_colors.get(extruder_idx.saturating_sub(1)) {
            if let Some(norm) = normalize_color_hex(raw) {
                return norm;
            }
        }
        if let Some(fb) = fallback_hex.and_then(normalize_color_hex) {
            return fb;
        }
        FALLBACK_PALETTE[extruder_idx.saturating_sub(1) % FALLBACK_PALETTE.len()].to_string()
    }

    /// Extrae la malla 3D leyendo UNICAMENTE los archivos `3D/Objects/*.model` usados por `plate_id` y simplificando en placas >250k tri.
    pub(crate) fn extract_plate_mesh_from_cache(
        file_path: &Path,
        cached: &CachedThreeMfMetadata,
        plate_id: usize,
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        filament_colors: &[String],
        recenter_if_different_bed: bool,
    ) -> Result<PlateMeshPayload, ConverterError> {
        let parsed_model = &cached.parsed_model_meta;
        let model_settings = cached.model_settings.as_ref();
        let layer_color_changes = Self::parse_layer_color_changes_from_bytes(
            cached.custom_gcode_bytes(),
            plate_id,
        );

        let instances: Vec<(String, usize)> = model_settings
            .and_then(|ms| ms.plates.iter().find(|p| p.plater_id == plate_id))
            .map(|p| p.instances.clone())
            .unwrap_or_else(|| {
                parsed_model
                    .build_items
                    .iter()
                    .map(|b| (b.object_id.clone(), b.instance_index))
                    .collect()
            });

        // Recolectar solo los archivos externos y object_ids referenciados por esta placa
        let mut needed_by_file: BTreeMap<String, HashSet<String>> = BTreeMap::new();
        let mut needs_inline_model_triangles = false;

        for (obj_id, _) in &instances {
            let Some(res_obj) = parsed_model.resources.get(obj_id) else {
                continue;
            };
            let obj_meta = model_settings.and_then(|ms| ms.objects.get(obj_id));
            if res_obj.components.is_empty() {
                needs_inline_model_triangles = true;
                continue;
            }
            for comp in &res_obj.components {
                if let Some(pm) = obj_meta.and_then(|m| m.parts.get(&comp.object_id)) {
                    if is_non_printable_subtype(&pm.subtype) {
                        continue;
                    }
                }
                if comp.path.trim().is_empty() {
                    needs_inline_model_triangles = true;
                } else {
                    let norm = comp.path.trim_start_matches('/').replace('\\', "/");
                    needed_by_file
                        .entry(norm)
                        .or_default()
                        .insert(comp.object_id.clone());
                }
            }
        }

        // Si es un 3MF legado con triangulos inline en 3D/3dmodel.model, parsearlo completo solo aqui
        let owned_full_model: Option<Parsed3dModel> = if needs_inline_model_triangles {
            let file = File::open(file_path)?;
            let mut archive = ZipArchive::new(BufReader::with_capacity(STREAM_BUF_BYTES, file))?;
            let mut found = None;
            for i in 0..archive.len() {
                let norm = archive.by_index_raw(i)?.name().replace('\\', "/");
                if norm == "3D/3dmodel.model" {
                    let mut entry = archive.by_index(i)?;
                    let mut bytes = Vec::with_capacity(entry.size() as usize);
                    entry.read_to_end(&mut bytes)?;
                    found = Some(Self::parse_3dmodel(&bytes)?);
                    break;
                }
            }
            found
        } else {
            None
        };
        let active_model = owned_full_model.as_ref().unwrap_or(parsed_model);

        // Descomprimir y parsear SOLO los archivos `3D/Objects/*.model` de esta placa (en paralelo si hay >1)
        let mut fast_object_cache: HashMap<String, HashMap<String, FastObjectMesh>> = HashMap::new();
        if !needed_by_file.is_empty() {
            let jobs: Vec<(String, HashSet<String>)> = needed_by_file.into_iter().collect();
            let worker_count = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .min(jobs.len())
                .max(1);

            if worker_count <= 1 {
                let file = File::open(file_path)?;
                let mut archive =
                    ZipArchive::new(BufReader::with_capacity(STREAM_BUF_BYTES, file))?;
                let mut name_to_idx: HashMap<String, usize> = HashMap::new();
                for i in 0..archive.len() {
                    if let Ok(raw) = archive.by_index_raw(i) {
                        if !raw.is_dir() {
                            name_to_idx.insert(raw.name().replace('\\', "/"), i);
                        }
                    }
                }
                for (path, obj_ids) in &jobs {
                    if let Some(&idx) = name_to_idx.get(path) {
                        let mut entry = archive.by_index(idx)?;
                        let mut bytes = Vec::with_capacity(entry.size() as usize);
                        entry.read_to_end(&mut bytes)?;
                        fast_object_cache.insert(
                            path.clone(),
                            Self::parse_object_file_meshes_fast(&bytes, Some(obj_ids)),
                        );
                    }
                }
            } else {
                let chunk_size = (jobs.len() + worker_count - 1) / worker_count;
                let worker_results: Vec<
                    Result<Vec<(String, HashMap<String, FastObjectMesh>)>, ConverterError>,
                > = std::thread::scope(|s| {
                    let handles: Vec<_> = jobs
                        .chunks(chunk_size)
                        .map(|chunk| {
                            s.spawn(move || {
                                let file = File::open(file_path)?;
                                let mut archive = ZipArchive::new(BufReader::with_capacity(
                                    STREAM_BUF_BYTES,
                                    file,
                                ))?;
                                let mut name_to_idx: HashMap<String, usize> = HashMap::new();
                                for i in 0..archive.len() {
                                    if let Ok(raw) = archive.by_index_raw(i) {
                                        if !raw.is_dir() {
                                            name_to_idx.insert(raw.name().replace('\\', "/"), i);
                                        }
                                    }
                                }
                                let mut out = Vec::with_capacity(chunk.len());
                                for (path, obj_ids) in chunk {
                                    if let Some(&idx) = name_to_idx.get(path) {
                                        let mut entry = archive.by_index(idx)?;
                                        let mut bytes = Vec::with_capacity(entry.size() as usize);
                                        entry.read_to_end(&mut bytes)?;
                                        let parsed = Self::parse_object_file_meshes_fast(
                                            &bytes,
                                            Some(obj_ids),
                                        );
                                        out.push((path.clone(), parsed));
                                    }
                                }
                                Ok(out)
                            })
                        })
                        .collect();

                    handles
                        .into_iter()
                        .map(|h| {
                            h.join().unwrap_or_else(|_| {
                                Err(ConverterError::InvalidThreeMf(
                                    "Error en worker paralelo de malla".to_string(),
                                ))
                            })
                        })
                        .collect()
                });

                for res in worker_results {
                    for (path, parsed) in res? {
                        fast_object_cache.insert(path, parsed);
                    }
                }
            }
        }

        Ok(Self::build_plate_mesh_from_fast_cache(
            plate_id,
            active_model,
            model_settings,
            &fast_object_cache,
            &instances,
            source_bed,
            target_spec,
            filament_colors,
            &layer_color_changes,
            recenter_if_different_bed,
        ))
    }

    fn build_plate_mesh_from_fast_cache(
        plate_id: usize,
        parsed_model: &Parsed3dModel,
        model_settings: Option<&ParsedModelSettings>,
        object_cache: &HashMap<String, HashMap<String, FastObjectMesh>>,
        instances: &[(String, usize)],
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        filament_colors: &[String],
        layer_color_changes: &[LayerColorBand],
        recenter_if_different_bed: bool,
    ) -> PlateMeshPayload {
        enum TriSource<'a> {
            Compact {
                triangles: &'a [CompactTriangle],
                paint_blob: &'a [u8],
                pid_names: &'a [String],
                color_groups: &'a HashMap<String, Vec<String>>,
            },
            Inline {
                triangles: &'a [ParsedTriangle],
                color_groups: &'a HashMap<String, Vec<String>>,
            },
        }

        impl<'a> TriSource<'a> {
            fn len(&self) -> usize {
                match self {
                    Self::Compact { triangles, .. } => triangles.len(),
                    Self::Inline { triangles, .. } => triangles.len(),
                }
            }
        }

        struct CollectedPart<'a> {
            name: String,
            default_extruder: usize,
            flip_winding: bool,
            world_verts: Vec<[f64; 3]>,
            part_min: [f64; 3],
            part_max: [f64; 3],
            tris: TriSource<'a>,
        }

        let mut source_parts: Vec<CollectedPart<'_>> = Vec::new();
        let mut world_min = [f64::INFINITY; 3];
        let mut world_max = [f64::NEG_INFINITY; 3];

        let mut push_world_verts = |verts: &[[f64; 3]], mat: &Matrix3mf| {
            let mut out = Vec::with_capacity(verts.len());
            let mut pmin = [f64::INFINITY; 3];
            let mut pmax = [f64::NEG_INFINITY; 3];
            for &v in verts {
                let wp = mat.apply(v);
                for i in 0..3 {
                    world_min[i] = world_min[i].min(wp[i]);
                    world_max[i] = world_max[i].max(wp[i]);
                    pmin[i] = pmin[i].min(wp[i]);
                    pmax[i] = pmax[i].max(wp[i]);
                }
                out.push(wp);
            }
            (out, pmin, pmax)
        };

        for (obj_id, inst_idx) in instances {
            let Some(build_item) = parsed_model
                .build_items
                .iter()
                .find(|it| &it.object_id == obj_id && it.instance_index == *inst_idx)
                .or_else(|| parsed_model.build_items.iter().find(|it| &it.object_id == obj_id))
            else {
                continue;
            };
            let Some(res_obj) = parsed_model.resources.get(obj_id) else {
                continue;
            };

            let obj_meta = model_settings.and_then(|ms| ms.objects.get(obj_id));
            let default_extruder = obj_meta.map(|m| m.extruder).unwrap_or(1);
            let default_name = obj_meta
                .map(|m| m.name.clone())
                .unwrap_or_else(|| format!("Objeto {obj_id}"));
            let item_det = build_item.transform.determinant();

            if res_obj.components.is_empty() && !res_obj.inline_vertices.is_empty() {
                let (world_verts, pmin, pmax) =
                    push_world_verts(&res_obj.inline_vertices, &build_item.transform);
                source_parts.push(CollectedPart {
                    name: default_name,
                    default_extruder,
                    flip_winding: item_det < 0.0,
                    world_verts,
                    part_min: pmin,
                    part_max: pmax,
                    tris: TriSource::Inline {
                        triangles: &res_obj.inline_triangles,
                        color_groups: &parsed_model.color_groups,
                    },
                });
                continue;
            }

            for comp in &res_obj.components {
                let part_meta = obj_meta.and_then(|m| m.parts.get(&comp.object_id));
                if let Some(pm) = part_meta {
                    if is_non_printable_subtype(&pm.subtype) {
                        continue;
                    }
                }
                let extruder_idx = part_meta
                    .and_then(|p| p.extruder)
                    .unwrap_or(default_extruder);
                let part_name = part_meta
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| default_name.clone());
                let combined_mat = build_item.transform.mul(&comp.transform);
                let flip_winding = (comp.transform.determinant() * item_det) < 0.0;

                if comp.path.trim().is_empty() {
                    if let Some(local_obj) = parsed_model.resources.get(&comp.object_id) {
                        if !local_obj.inline_vertices.is_empty() {
                            let (world_verts, pmin, pmax) =
                                push_world_verts(&local_obj.inline_vertices, &combined_mat);
                            source_parts.push(CollectedPart {
                                name: part_name,
                                default_extruder: extruder_idx,
                                flip_winding,
                                world_verts,
                                part_min: pmin,
                                part_max: pmax,
                                tris: TriSource::Inline {
                                    triangles: &local_obj.inline_triangles,
                                    color_groups: &parsed_model.color_groups,
                                },
                            });
                        }
                    }
                    continue;
                }

                let norm_path = comp.path.trim_start_matches('/').replace('\\', "/");
                let Some(geom) = object_cache
                    .get(&comp.path)
                    .or_else(|| object_cache.get(&norm_path))
                    .and_then(|m| m.get(&comp.object_id))
                else {
                    continue;
                };

                let (world_verts, pmin, pmax) = push_world_verts(&geom.vertices, &combined_mat);
                source_parts.push(CollectedPart {
                    name: part_name,
                    default_extruder: extruder_idx,
                    flip_winding,
                    world_verts,
                    part_min: pmin,
                    part_max: pmax,
                    tris: TriSource::Compact {
                        triangles: &geom.triangles,
                        paint_blob: &geom.paint_blob,
                        pid_names: &geom.pid_names,
                        color_groups: &geom.color_groups,
                    },
                });
            }
        }

        if source_parts.is_empty() || !world_min[0].is_finite() {
            let (dims, _, _, _, _) = Self::compute_plate_dimensions_from_bounds(
                None,
                &parsed_model.application,
                source_bed,
                target_spec,
                recenter_if_different_bed,
            );
            return PlateMeshPayload {
                plate_id,
                dimensions: dims,
                bed_size: [
                    target_spec.bed_width,
                    target_spec.bed_depth,
                    target_spec.bed_height,
                ],
                is_simplified: false,
                original_triangle_count: 0,
                rendered_triangle_count: 0,
                parts: Vec::new(),
            };
        }

        let (plate_dims, dx, dy, dz, world_min_z) = Self::compute_plate_dimensions_from_bounds(
            Some((world_min, world_max)),
            &parsed_model.application,
            source_bed,
            target_spec,
            recenter_if_different_bed,
        );
        let dst_cx = target_spec.bed_origin_x + target_spec.bed_width / 2.0;
        let dst_cy = target_spec.bed_origin_y + target_spec.bed_depth / 2.0;

        let to_three_coords = |[vx, vy, vz]: [f64; 3]| -> [f32; 3] {
            [
                (vx + dx - dst_cx) as f32,
                (vz + dz) as f32,
                -(vy + dy - dst_cy) as f32,
            ]
        };

        let original_triangle_count: usize = source_parts.iter().map(|p| p.tris.len()).sum();
        let is_simplified = original_triangle_count > PREVIEW_SIMPLIFY_THRESHOLD;

        // Pre-resolver paleta de extrusores 1..=16 para evitar millones de allocaciones
        let ext_color_table: Vec<String> = (0..=16)
            .map(|e| Self::resolve_color_hex(e.max(1), filament_colors, None))
            .collect();
        let get_ext_color = |ext: usize| -> String {
            ext_color_table
                .get(ext)
                .cloned()
                .unwrap_or_else(|| Self::resolve_color_hex(ext, filament_colors, None))
        };

        let mut mesh_parts = Vec::new();

        for sp in source_parts {
            let part_tris = sp.tris.len();
            if part_tris == 0 {
                continue;
            }
            let part_target = ((part_tris as f64 / original_triangle_count.max(1) as f64)
                * PREVIEW_TARGET_TRIANGLES as f64)
                .round()
                .max(2_000.0) as usize;

            if is_simplified && part_tris > part_target {
                // Simplificacion rapida por Spatial Grid Vertex Clustering (O(V + T), sin huecos)
                let pmin = sp.part_min;
                let pmax = sp.part_max;
                let max_dim = (pmax[0] - pmin[0])
                    .max(pmax[1] - pmin[1])
                    .max(pmax[2] - pmin[2])
                    .max(1.0);

                // Estimar longitud promedio de arista sobre muestra uniforme
                let step = (part_tris / 256).max(1);
                let mut edge_sum = 0.0f64;
                let mut edge_cnt = 0usize;
                let v_len = sp.world_verts.len();

                let mut sample_edge = |indices: [u32; 3]| {
                    let i0 = indices[0] as usize;
                    let i1 = indices[1] as usize;
                    if i0 < v_len && i1 < v_len {
                        let a = sp.world_verts[i0];
                        let b = sp.world_verts[i1];
                        let d = ((a[0] - b[0]).powi(2)
                            + (a[1] - b[1]).powi(2)
                            + (a[2] - b[2]).powi(2))
                        .sqrt();
                        if d.is_finite() && d > 1e-7 {
                            edge_sum += d;
                            edge_cnt += 1;
                        }
                    }
                };

                match &sp.tris {
                    TriSource::Compact { triangles, .. } => {
                        for idx in (0..triangles.len()).step_by(step) {
                            sample_edge(triangles[idx].indices);
                        }
                    }
                    TriSource::Inline { triangles, .. } => {
                        for idx in (0..triangles.len()).step_by(step) {
                            sample_edge(triangles[idx].indices);
                        }
                    }
                }

                let avg_edge = if edge_cnt > 0 {
                    edge_sum / edge_cnt as f64
                } else {
                    max_dim / 200.0
                };
                let ratio = (part_tris as f64 / part_target as f64).max(1.0);
                let cell_size = (avg_edge * ratio.sqrt() * 1.15).max(max_dim / 512.0);
                let inv_cell = 1.0 / cell_size;

                let mut cell_map: HashMap<(i32, i32, i32), u32> =
                    HashMap::with_capacity(part_target);
                let mut cluster_sum: Vec<[f64; 3]> = Vec::with_capacity(part_target);
                let mut cluster_cnt: Vec<u32> = Vec::with_capacity(part_target);
                let mut vert_to_cluster: Vec<u32> = Vec::with_capacity(v_len);

                for &v in &sp.world_verts {
                    let ix = ((v[0] - pmin[0]) * inv_cell).floor() as i32;
                    let iy = ((v[1] - pmin[1]) * inv_cell).floor() as i32;
                    let iz = ((v[2] - pmin[2]) * inv_cell).floor() as i32;
                    let cid = if let Some(&id) = cell_map.get(&(ix, iy, iz)) {
                        let s = &mut cluster_sum[id as usize];
                        s[0] += v[0];
                        s[1] += v[1];
                        s[2] += v[2];
                        cluster_cnt[id as usize] += 1;
                        id
                    } else {
                        let id = cluster_sum.len() as u32;
                        cell_map.insert((ix, iy, iz), id);
                        cluster_sum.push(v);
                        cluster_cnt.push(1);
                        id
                    };
                    vert_to_cluster.push(cid);
                }

                let cluster_three: Vec<[f32; 3]> = cluster_sum
                    .iter()
                    .zip(cluster_cnt.iter())
                    .map(|(sum, &cnt)| {
                        let inv = 1.0 / cnt.max(1) as f64;
                        to_three_coords([sum[0] * inv, sum[1] * inv, sum[2] * inv])
                    })
                    .collect();

                struct ClusterBucket {
                    extruder_index: usize,
                    color_hex: String,
                    remap: HashMap<u32, u32>,
                    positions: Vec<f32>,
                    indices: Vec<u32>,
                }

                impl ClusterBucket {
                    fn new(color_hex: String, extruder_index: usize) -> Self {
                        Self {
                            extruder_index,
                            color_hex,
                            remap: HashMap::new(),
                            positions: Vec::new(),
                            indices: Vec::new(),
                        }
                    }

                    fn push_tri(&mut self, tri: [u32; 3], cluster_three: &[[f32; 3]]) {
                        for cid in tri {
                            let local_idx = *self.remap.entry(cid).or_insert_with(|| {
                                let new_idx = (self.positions.len() / 3) as u32;
                                self.positions.extend_from_slice(&cluster_three[cid as usize]);
                                new_idx
                            });
                            self.indices.push(local_idx);
                        }
                    }
                }

                let mut buckets: BTreeMap<(String, usize), ClusterBucket> = BTreeMap::new();
                let mut seen_tris: HashSet<(u32, u32, u32)> =
                    HashSet::with_capacity(part_target);

                let band_for_z = |avg_z: f64| -> (String, usize) {
                    let rel_z = avg_z - world_min_z;
                    for band in layer_color_changes {
                        if rel_z <= band.top_z {
                            let ext = band.extruder.unwrap_or(sp.default_extruder);
                            let col = band
                                .color_hex
                                .clone()
                                .unwrap_or_else(|| get_ext_color(ext));
                            return (col, ext);
                        }
                    }
                    (get_ext_color(sp.default_extruder), sp.default_extruder)
                };

                let mut emit_clustered =
                    |indices: [u32; 3], paint_str: Option<&str>, cg_color: Option<&str>| {
                        let [i0, i1, i2] = [indices[0] as usize, indices[1] as usize, indices[2] as usize];
                        if i0 >= v_len || i1 >= v_len || i2 >= v_len {
                            return;
                        }
                        let c0 = vert_to_cluster[i0];
                        let c1 = vert_to_cluster[i1];
                        let c2 = vert_to_cluster[i2];
                        if c0 == c1 || c1 == c2 || c0 == c2 {
                            return;
                        }
                        let mut sorted = [c0, c1, c2];
                        sorted.sort_unstable();
                        if !seen_tris.insert((sorted[0], sorted[1], sorted[2])) {
                            return;
                        }

                        let (col, ext) = if let Some(pc) = paint_str {
                            let ext = dominant_paint_extruder(pc, sp.default_extruder);
                            (get_ext_color(ext), ext)
                        } else if !layer_color_changes.is_empty() {
                            let avg_z = (sp.world_verts[i0][2]
                                + sp.world_verts[i1][2]
                                + sp.world_verts[i2][2])
                                / 3.0;
                            band_for_z(avg_z)
                        } else if let Some(cgc) = cg_color {
                            let col = if filament_colors.is_empty() {
                                Self::resolve_color_hex(sp.default_extruder, &[], Some(cgc))
                            } else {
                                Self::resolve_color_hex(
                                    sp.default_extruder,
                                    filament_colors,
                                    Some(cgc),
                                )
                            };
                            (col, sp.default_extruder)
                        } else {
                            (get_ext_color(sp.default_extruder), sp.default_extruder)
                        };

                        let ordered = if sp.flip_winding {
                            [c0, c2, c1]
                        } else {
                            [c0, c1, c2]
                        };
                        let bucket = buckets
                            .entry((col.clone(), ext))
                            .or_insert_with(|| ClusterBucket::new(col, ext));
                        bucket.push_tri(ordered, &cluster_three);
                    };

                match &sp.tris {
                    TriSource::Compact {
                        triangles,
                        paint_blob,
                        pid_names,
                        color_groups,
                    } => {
                        for t in *triangles {
                            let paint_str = if t.paint_len > 0 {
                                let start = t.paint_offset as usize;
                                let end = start + t.paint_len as usize;
                                paint_blob
                                    .get(start..end)
                                    .and_then(|b| std::str::from_utf8(b).ok())
                            } else {
                                None
                            };
                            let cg_color = if t.pid_idx != u16::MAX && t.p1 != u32::MAX {
                                pid_names
                                    .get(t.pid_idx as usize)
                                    .and_then(|pid| color_groups.get(pid))
                                    .and_then(|list| list.get(t.p1 as usize))
                                    .map(|s| s.as_str())
                            } else {
                                None
                            };
                            emit_clustered(t.indices, paint_str, cg_color);
                        }
                    }
                    TriSource::Inline {
                        triangles,
                        color_groups,
                    } => {
                        for t in *triangles {
                            let cg_color = t
                                .pid
                                .as_ref()
                                .zip(t.p1)
                                .and_then(|(pid, p1)| color_groups.get(pid)?.get(p1))
                                .map(|s| s.as_str());
                            emit_clustered(t.indices, t.paint_color.as_deref(), cg_color);
                        }
                    }
                }

                for (_, bucket) in buckets {
                    if bucket.indices.is_empty() {
                        continue;
                    }
                    mesh_parts.push(MeshPartData {
                        part_name: sp.name.clone(),
                        color_hex: bucket.color_hex,
                        extruder_index: bucket.extruder_index,
                        positions: bucket.positions,
                        indices: bucket.indices,
                    });
                }
                continue;
            }

            // Ruta de resolucion completa (placas <= 250k triangulos)
            let has_per_tri_attr = match &sp.tris {
                TriSource::Compact { triangles, .. } => triangles
                    .iter()
                    .any(|t| t.paint_len > 0 || t.pid_idx != u16::MAX),
                TriSource::Inline { triangles, .. } => triangles
                    .iter()
                    .any(|t| t.paint_color.is_some() || t.pid.is_some()),
            };

            if !has_per_tri_attr && layer_color_changes.is_empty() {
                let color_hex = get_ext_color(sp.default_extruder);
                let mut positions = Vec::with_capacity(sp.world_verts.len() * 3);
                for v in &sp.world_verts {
                    positions.extend_from_slice(&to_three_coords(*v));
                }
                let mut indices = Vec::with_capacity(part_tris * 3);
                match &sp.tris {
                    TriSource::Compact { triangles, .. } => {
                        for t in *triangles {
                            if sp.flip_winding {
                                indices.extend_from_slice(&[t.indices[0], t.indices[2], t.indices[1]]);
                            } else {
                                indices.extend_from_slice(&t.indices);
                            }
                        }
                    }
                    TriSource::Inline { triangles, .. } => {
                        for t in *triangles {
                            if sp.flip_winding {
                                indices.extend_from_slice(&[t.indices[0], t.indices[2], t.indices[1]]);
                            } else {
                                indices.extend_from_slice(&t.indices);
                            }
                        }
                    }
                }
                mesh_parts.push(MeshPartData {
                    part_name: sp.name,
                    color_hex,
                    extruder_index: sp.default_extruder,
                    positions,
                    indices,
                });
                continue;
            }

            struct FullBucketBuilder {
                extruder_index: usize,
                color_hex: String,
                vert_map: HashMap<[i64; 3], u32>,
                positions: Vec<f32>,
                indices: Vec<u32>,
            }

            impl FullBucketBuilder {
                fn new(color_hex: String, extruder_index: usize) -> Self {
                    Self {
                        extruder_index,
                        color_hex,
                        vert_map: HashMap::new(),
                        positions: Vec::new(),
                        indices: Vec::new(),
                    }
                }

                fn push_tri(
                    &mut self,
                    tri: [[f64; 3]; 3],
                    flip: bool,
                    to_three: &dyn Fn([f64; 3]) -> [f32; 3],
                ) {
                    let ordered = if flip {
                        [tri[0], tri[2], tri[1]]
                    } else {
                        tri
                    };
                    for v in ordered {
                        let key = [
                            (v[0] * 10000.0).round() as i64,
                            (v[1] * 10000.0).round() as i64,
                            (v[2] * 10000.0).round() as i64,
                        ];
                        let idx = *self.vert_map.entry(key).or_insert_with(|| {
                            let new_idx = (self.positions.len() / 3) as u32;
                            let p = to_three(v);
                            self.positions.extend_from_slice(&p);
                            new_idx
                        });
                        self.indices.push(idx);
                    }
                }
            }

            let mut buckets: BTreeMap<(String, usize), FullBucketBuilder> = BTreeMap::new();
            let v_len = sp.world_verts.len();

            let mut emit_full_tri =
                |indices: [u32; 3], paint_str: Option<&str>, cg_color: Option<&str>| {
                    let [i0, i1, i2] = [indices[0] as usize, indices[1] as usize, indices[2] as usize];
                    if i0 >= v_len || i1 >= v_len || i2 >= v_len {
                        return;
                    }
                    let verts = [sp.world_verts[i0], sp.world_verts[i1], sp.world_verts[i2]];

                    if let Some(pc) = paint_str {
                        if let Some(ext) = is_simple_unsplit_paint_color(pc, sp.default_extruder) {
                            let col = get_ext_color(ext);
                            let bucket = buckets
                                .entry((col.clone(), ext))
                                .or_insert_with(|| FullBucketBuilder::new(col, ext));
                            bucket.push_tri(verts, sp.flip_winding, &to_three_coords);
                        } else {
                            for sub in decode_paint_color(pc, verts, sp.default_extruder) {
                                let col = get_ext_color(sub.extruder);
                                let bucket = buckets
                                    .entry((col.clone(), sub.extruder))
                                    .or_insert_with(|| FullBucketBuilder::new(col, sub.extruder));
                                bucket.push_tri(sub.verts, sp.flip_winding, &to_three_coords);
                            }
                        }
                    } else if !layer_color_changes.is_empty() {
                        for (sub_tri, band_opt) in
                            split_triangle_by_z_bands(verts, world_min_z, layer_color_changes)
                        {
                            let (col, ext) = if let Some(bidx) = band_opt {
                                let band = &layer_color_changes[bidx];
                                let ext = band.extruder.unwrap_or(sp.default_extruder);
                                let col = band
                                    .color_hex
                                    .clone()
                                    .unwrap_or_else(|| get_ext_color(ext));
                                (col, ext)
                            } else {
                                (get_ext_color(sp.default_extruder), sp.default_extruder)
                            };
                            let bucket = buckets
                                .entry((col.clone(), ext))
                                .or_insert_with(|| FullBucketBuilder::new(col, ext));
                            bucket.push_tri(sub_tri, sp.flip_winding, &to_three_coords);
                        }
                    } else if let Some(cgc) = cg_color {
                        let col = if filament_colors.is_empty() {
                            Self::resolve_color_hex(sp.default_extruder, &[], Some(cgc))
                        } else {
                            Self::resolve_color_hex(sp.default_extruder, filament_colors, Some(cgc))
                        };
                        let bucket = buckets
                            .entry((col.clone(), sp.default_extruder))
                            .or_insert_with(|| FullBucketBuilder::new(col, sp.default_extruder));
                        bucket.push_tri(verts, sp.flip_winding, &to_three_coords);
                    } else {
                        let col = get_ext_color(sp.default_extruder);
                        let bucket = buckets
                            .entry((col.clone(), sp.default_extruder))
                            .or_insert_with(|| FullBucketBuilder::new(col, sp.default_extruder));
                        bucket.push_tri(verts, sp.flip_winding, &to_three_coords);
                    }
                };

            match &sp.tris {
                TriSource::Compact {
                    triangles,
                    paint_blob,
                    pid_names,
                    color_groups,
                } => {
                    for t in *triangles {
                        let paint_str = if t.paint_len > 0 {
                            let start = t.paint_offset as usize;
                            let end = start + t.paint_len as usize;
                            paint_blob
                                .get(start..end)
                                .and_then(|b| std::str::from_utf8(b).ok())
                        } else {
                            None
                        };
                        let cg_color = if t.pid_idx != u16::MAX && t.p1 != u32::MAX {
                            pid_names
                                .get(t.pid_idx as usize)
                                .and_then(|pid| color_groups.get(pid))
                                .and_then(|list| list.get(t.p1 as usize))
                                .map(|s| s.as_str())
                        } else {
                            None
                        };
                        emit_full_tri(t.indices, paint_str, cg_color);
                    }
                }
                TriSource::Inline {
                    triangles,
                    color_groups,
                } => {
                    for t in *triangles {
                        let cg_color = t
                            .pid
                            .as_ref()
                            .zip(t.p1)
                            .and_then(|(pid, p1)| color_groups.get(pid)?.get(p1))
                            .map(|s| s.as_str());
                        emit_full_tri(t.indices, t.paint_color.as_deref(), cg_color);
                    }
                }
            }

            for (_, bucket) in buckets {
                if bucket.indices.is_empty() {
                    continue;
                }
                mesh_parts.push(MeshPartData {
                    part_name: sp.name.clone(),
                    color_hex: bucket.color_hex,
                    extruder_index: bucket.extruder_index,
                    positions: bucket.positions,
                    indices: bucket.indices,
                });
            }
        }

        let rendered_triangle_count: usize = mesh_parts.iter().map(|p| p.indices.len() / 3).sum();

        PlateMeshPayload {
            plate_id,
            dimensions: plate_dims,
            bed_size: [
                target_spec.bed_width,
                target_spec.bed_depth,
                target_spec.bed_height,
            ],
            is_simplified,
            original_triangle_count,
            rendered_triangle_count,
            parts: mesh_parts,
        }
    }
}

impl PlateMeshExtractor for QuickXmlPlateExtractor {
    fn extract_plates_and_metadata(
        &self,
        entries: &BTreeMap<String, Vec<u8>>,
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        recenter_if_different_bed: bool,
    ) -> Result<ParsedModelMetadata, ConverterError> {
        let model_bytes = entries
            .get("3D/3dmodel.model")
            .ok_or_else(|| ConverterError::InvalidThreeMf("Falta 3D/3dmodel.model".into()))?;
        let parsed_model = Self::parse_3dmodel_metadata_only(model_bytes)?;
        let model_settings = entries
            .get("Metadata/model_settings.config")
            .map(|b| Self::parse_model_settings(b))
            .transpose()?;
        let object_cache = Self::load_object_files_cache(entries)?;

        let mut plates = Vec::new();
        if let Some(ref ms) = model_settings {
            for pm in &ms.plates {
                let wb = Self::compute_plate_world_bounds(
                    &parsed_model,
                    Some(ms),
                    &object_cache,
                    &pm.instances,
                );
                let (dims, _, _, _, _) = Self::compute_plate_dimensions_from_bounds(
                    wb,
                    &parsed_model.application,
                    source_bed,
                    target_spec,
                    recenter_if_different_bed,
                );
                let thumb = pm
                    .thumbnail_file
                    .as_ref()
                    .and_then(|p| entries.get(p).or_else(|| entries.get(p.trim_start_matches('/'))))
                    .map(|bytes| format!("data:image/png;base64,{}", BASE64.encode(bytes)));
                let object_ids = pm.instances.iter().map(|(oid, _)| oid.clone()).collect();
                plates.push(PlateInfo {
                    plate_id: pm.plater_id,
                    name: if pm.plater_name.is_empty() {
                        format!("Plate {}", pm.plater_id)
                    } else {
                        pm.plater_name.clone()
                    },
                    object_count: pm.instances.len(),
                    thumbnail_data_url: thumb,
                    dimensions: dims,
                    object_ids,
                });
            }
        }

        if plates.is_empty() {
            let all_instances: Vec<(String, usize)> = parsed_model
                .build_items
                .iter()
                .map(|b| (b.object_id.clone(), b.instance_index))
                .collect();
            let wb = Self::compute_plate_world_bounds(
                &parsed_model,
                model_settings.as_ref(),
                &object_cache,
                &all_instances,
            );
            let (dims, _, _, _, _) = Self::compute_plate_dimensions_from_bounds(
                wb,
                &parsed_model.application,
                source_bed,
                target_spec,
                recenter_if_different_bed,
            );
            let thumb = entries
                .get("Metadata/plate_1.png")
                .or_else(|| entries.get("Auxiliaries/.thumbnails/thumbnail_3mf.png"))
                .map(|bytes| format!("data:image/png;base64,{}", BASE64.encode(bytes)));
            plates.push(PlateInfo {
                plate_id: 1,
                name: "Plate 1".to_string(),
                object_count: all_instances.len(),
                thumbnail_data_url: thumb,
                dimensions: dims,
                object_ids: all_instances.into_iter().map(|(id, _)| id).collect(),
            });
        }

        Ok(ParsedModelMetadata {
            title: parsed_model.title,
            designer: parsed_model.designer,
            plates,
        })
    }

    fn extract_plate_mesh(
        &self,
        entries: &BTreeMap<String, Vec<u8>>,
        plate_id: usize,
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        filament_colors: &[String],
        recenter_if_different_bed: bool,
    ) -> Result<PlateMeshPayload, ConverterError> {
        let model_bytes = entries
            .get("3D/3dmodel.model")
            .ok_or_else(|| ConverterError::InvalidThreeMf("Falta 3D/3dmodel.model".into()))?;
        let parsed_model = Self::parse_3dmodel(model_bytes)?;
        let model_settings = entries
            .get("Metadata/model_settings.config")
            .map(|b| Self::parse_model_settings(b))
            .transpose()?;
        let layer_color_changes = Self::parse_layer_color_changes_from_bytes(
            entries.get("Metadata/custom_gcode_per_layer.xml").map(|v| v.as_slice()),
            plate_id,
        );

        let instances: Vec<(String, usize)> = model_settings
            .as_ref()
            .and_then(|ms| ms.plates.iter().find(|p| p.plater_id == plate_id))
            .map(|p| p.instances.clone())
            .unwrap_or_else(|| {
                parsed_model
                    .build_items
                    .iter()
                    .map(|b| (b.object_id.clone(), b.instance_index))
                    .collect()
            });

        let mut fast_object_cache = HashMap::new();
        for (path, bytes) in entries {
            if path.starts_with("3D/Objects/") && path.ends_with(".model") {
                fast_object_cache.insert(
                    path.clone(),
                    Self::parse_object_file_meshes_fast(bytes, None),
                );
            }
        }

        Ok(Self::build_plate_mesh_from_fast_cache(
            plate_id,
            &parsed_model,
            model_settings.as_ref(),
            &fast_object_cache,
            &instances,
            source_bed,
            target_spec,
            filament_colors,
            &layer_color_changes,
            recenter_if_different_bed,
        ))
    }
}
