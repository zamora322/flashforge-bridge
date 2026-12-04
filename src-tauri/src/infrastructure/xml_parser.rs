use std::collections::{BTreeMap, HashMap};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use quick_xml::events::Event;
use quick_xml::Reader;

use crate::domain::errors::ConverterError;
use crate::domain::models::{
    BedBounds, MeshPartData, PlateDimensions, PlateInfo, PlateMeshPayload, PrinterProfileSpec,
};
use crate::domain::ports::{ParsedModelMetadata, PlateMeshExtractor};
use crate::infrastructure::paint_decoder::{
    decode_paint_color, is_simple_unsplit_paint_color, split_triangle_by_z_bands, LayerColorBand,
};

const FALLBACK_PALETTE: &[&str] = &[
    "#94a3b8", "#f8fafc", "#3b82f6", "#ec4899", "#f97316", "#eab308", "#22c55e", "#06b6d4",
];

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
        let vals: Vec<f64> = s
            .split_whitespace()
            .filter_map(|t| t.parse::<f64>().ok())
            .collect();
        if vals.len() == 12 {
            let mut m = [0.0; 12];
            m.copy_from_slice(&vals);
            Self { m }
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

    pub fn apply(&self, p: [f64; 3]) -> [f64; 3] {
        let [x, y, z] = p;
        let m = &self.m;
        [
            x * m[0] + y * m[3] + z * m[6] + m[9],
            x * m[1] + y * m[4] + z * m[7] + m[10],
            x * m[2] + y * m[5] + z * m[8] + m[11],
        ]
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

#[derive(Debug, Clone)]
pub(crate) struct ObjectMeshGeometry {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<ParsedTriangle>,
    color_groups: HashMap<String, Vec<String>>,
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
                        b"triangle" if in_mesh => {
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
                        b"triangle" if in_mesh => {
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

    fn parse_object_file_meshes(
        xml_bytes: &[u8],
    ) -> Result<HashMap<String, ObjectMeshGeometry>, ConverterError> {
        let mut reader = Reader::from_reader(xml_bytes);
        reader.config_mut().trim_text(true);

        let mut map = HashMap::new();
        let mut cur_id: Option<String> = None;
        let mut vertices: Vec<[f64; 3]> = Vec::new();
        let mut triangles: Vec<ParsedTriangle> = Vec::new();
        let mut color_groups: HashMap<String, Vec<String>> = HashMap::new();
        let mut current_color_group: Option<(String, Vec<String>)> = None;

        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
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
                        cur_id = Self::attr_val(e, b"id");
                        vertices.clear();
                        triangles.clear();
                    }
                    b"vertex" => {
                        if let Some(v) = Self::parse_vertex_attrs(e) {
                            vertices.push(v);
                        }
                    }
                    b"triangle" => {
                        if let Some(t) = Self::parse_triangle_attrs(e) {
                            triangles.push(t);
                        }
                    }
                    _ => {}
                },
                Ok(Event::Empty(ref e)) => match e.local_name().as_ref() {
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
                    b"vertex" => {
                        if let Some(v) = Self::parse_vertex_attrs(e) {
                            vertices.push(v);
                        }
                    }
                    b"triangle" => {
                        if let Some(t) = Self::parse_triangle_attrs(e) {
                            triangles.push(t);
                        }
                    }
                    _ => {}
                },
                Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                    b"basematerials" | b"colorgroup" => {
                        if let Some((id, list)) = current_color_group.take() {
                            color_groups.insert(id, list);
                        }
                    }
                    b"object" => {
                        if let Some(id) = cur_id.take() {
                            map.insert(
                                id,
                                ObjectMeshGeometry {
                                    vertices: std::mem::take(&mut vertices),
                                    triangles: std::mem::take(&mut triangles),
                                    color_groups: color_groups.clone(),
                                },
                            );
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
        Ok(map)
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

    fn parse_layer_color_changes(
        entries: &BTreeMap<String, Vec<u8>>,
        plate_id: usize,
    ) -> Vec<LayerColorBand> {
        let Some(xml_bytes) = entries.get("Metadata/custom_gcode_per_layer.xml") else {
            return Vec::new();
        };
        let mut reader = Reader::from_reader(xml_bytes.as_slice());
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

    fn collect_plate_parts(
        parsed_model: &Parsed3dModel,
        model_settings: Option<&ParsedModelSettings>,
        object_cache: &HashMap<String, HashMap<String, ObjectMeshGeometry>>,
        instances: &[(String, usize)],
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        filament_colors: &[String],
        layer_color_changes: &[LayerColorBand],
        recenter_if_different_bed: bool,
        build_geometry: bool,
    ) -> (Vec<MeshPartData>, PlateDimensions) {
        let source_spacing_x =
            Self::detect_source_plate_spacing(&parsed_model.application, source_bed.width());
        let source_spacing_y =
            Self::detect_source_plate_spacing(&parsed_model.application, source_bed.depth());

        if !build_geometry {
            let Some((world_min, world_max)) = Self::compute_plate_world_bounds(
                parsed_model,
                model_settings,
                object_cache,
                instances,
            ) else {
                return (
                    Vec::new(),
                    PlateDimensions {
                        width_mm: 0.0,
                        depth_mm: 0.0,
                        height_mm: 0.0,
                        margin_x_mm: target_spec.bed_width / 2.0,
                        margin_y_mm: target_spec.bed_depth / 2.0,
                        fits_bed: true,
                    },
                );
            };

            let cx = (world_min[0] + world_max[0]) / 2.0;
            let cy = (world_min[1] + world_max[1]) / 2.0;
            let src_cx = source_bed.center_x();
            let src_cy = source_bed.center_y();
            let dst_cx = target_spec.bed_origin_x + target_spec.bed_width / 2.0;
            let dst_cy = target_spec.bed_origin_y + target_spec.bed_depth / 2.0;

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

            return (
                Vec::new(),
                PlateDimensions {
                    width_mm: (width_mm * 10.0).round() / 10.0,
                    depth_mm: (depth_mm * 10.0).round() / 10.0,
                    height_mm: (height_mm * 10.0).round() / 10.0,
                    margin_x_mm: (margin_x_mm * 10.0).round() / 10.0,
                    margin_y_mm: (margin_y_mm * 10.0).round() / 10.0,
                    fits_bed,
                },
            );
        }

        struct CollectedSourcePart<'a> {
            name: String,
            default_extruder: usize,
            flip_winding: bool,
            world_verts: Vec<[f64; 3]>,
            triangles: &'a [ParsedTriangle],
            color_groups: &'a HashMap<String, Vec<String>>,
        }

        let mut source_parts: Vec<CollectedSourcePart<'_>> = Vec::new();
        let mut world_min = [f64::INFINITY; 3];
        let mut world_max = [f64::NEG_INFINITY; 3];

        let mut push_world_verts = |verts: &[[f64; 3]],
                                    apply_transform: &dyn Fn([f64; 3]) -> [f64; 3]| {
            let mut out = Vec::with_capacity(verts.len());
            for &v in verts {
                let wp = apply_transform(v);
                for i in 0..3 {
                    world_min[i] = world_min[i].min(wp[i]);
                    world_max[i] = world_max[i].max(wp[i]);
                }
                out.push(wp);
            }
            out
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
                let world_verts = push_world_verts(&res_obj.inline_vertices, &|v| {
                    build_item.transform.apply(v)
                });
                source_parts.push(CollectedSourcePart {
                    name: default_name,
                    default_extruder,
                    flip_winding: item_det < 0.0,
                    world_verts,
                    triangles: &res_obj.inline_triangles,
                    color_groups: &parsed_model.color_groups,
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
                let flip_winding = (comp.transform.determinant() * item_det) < 0.0;

                if comp.path.trim().is_empty() {
                    if let Some(local_obj) = parsed_model.resources.get(&comp.object_id) {
                        if !local_obj.inline_vertices.is_empty() {
                            let world_verts = push_world_verts(&local_obj.inline_vertices, &|v| {
                                build_item.transform.apply(comp.transform.apply(v))
                            });
                            source_parts.push(CollectedSourcePart {
                                name: part_name,
                                default_extruder: extruder_idx,
                                flip_winding,
                                world_verts,
                                triangles: &local_obj.inline_triangles,
                                color_groups: &parsed_model.color_groups,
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

                let world_verts = push_world_verts(&geom.vertices, &|v| {
                    build_item.transform.apply(comp.transform.apply(v))
                });
                source_parts.push(CollectedSourcePart {
                    name: part_name,
                    default_extruder: extruder_idx,
                    flip_winding,
                    world_verts,
                    triangles: &geom.triangles,
                    color_groups: &geom.color_groups,
                });
            }
        }

        if source_parts.is_empty() || !world_min[0].is_finite() {
            return (
                Vec::new(),
                PlateDimensions {
                    width_mm: 0.0,
                    depth_mm: 0.0,
                    height_mm: 0.0,
                    margin_x_mm: target_spec.bed_width / 2.0,
                    margin_y_mm: target_spec.bed_depth / 2.0,
                    fits_bed: true,
                },
            );
        }

        // Remapear a coordenadas locales de la placa destino
        let cx = (world_min[0] + world_max[0]) / 2.0;
        let cy = (world_min[1] + world_max[1]) / 2.0;
        let src_cx = source_bed.center_x();
        let src_cy = source_bed.center_y();
        let dst_cx = target_spec.bed_origin_x + target_spec.bed_width / 2.0;
        let dst_cy = target_spec.bed_origin_y + target_spec.bed_depth / 2.0;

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

        let margin_left = local_min_x - bed_min_x;
        let margin_right = bed_max_x - local_max_x;
        let margin_front = local_min_y - bed_min_y;
        let margin_back = bed_max_y - local_max_y;

        let margin_x_mm = margin_left.min(margin_right).max(0.0);
        let margin_y_mm = margin_front.min(margin_back).max(0.0);
        let fits_bed = local_min_x >= bed_min_x - 0.5
            && local_max_x <= bed_max_x + 0.5
            && local_min_y >= bed_min_y - 0.5
            && local_max_y <= bed_max_y + 0.5
            && height_mm <= target_spec.bed_height + 0.5;

        let plate_dims = PlateDimensions {
            width_mm: (width_mm * 10.0).round() / 10.0,
            depth_mm: (depth_mm * 10.0).round() / 10.0,
            height_mm: (height_mm * 10.0).round() / 10.0,
            margin_x_mm: (margin_x_mm * 10.0).round() / 10.0,
            margin_y_mm: (margin_y_mm * 10.0).round() / 10.0,
            fits_bed,
        };

        if !build_geometry {
            return (Vec::new(), plate_dims);
        }

        let to_three_coords = |[vx, vy, vz]: [f64; 3]| -> [f32; 3] {
            [
                (vx + dx - dst_cx) as f32,
                (vz + dz) as f32,
                -(vy + dy - dst_cy) as f32,
            ]
        };

        struct BucketBuilder {
            extruder_index: usize,
            color_hex: String,
            vert_map: HashMap<[i64; 3], u32>,
            positions: Vec<f32>,
            indices: Vec<u32>,
        }

        impl BucketBuilder {
            fn new(color_hex: String, extruder_index: usize) -> Self {
                Self {
                    extruder_index,
                    color_hex,
                    vert_map: HashMap::new(),
                    positions: Vec::new(),
                    indices: Vec::new(),
                }
            }

            fn push_tri(&mut self, tri: [[f64; 3]; 3], flip: bool, to_three: &dyn Fn([f64; 3]) -> [f32; 3]) {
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

        let mut mesh_parts = Vec::new();

        for sp in source_parts {
            let has_per_tri_attr = sp
                .triangles
                .iter()
                .any(|t| t.paint_color.is_some() || t.pid.is_some());

            if !has_per_tri_attr && layer_color_changes.is_empty() {
                let color_hex = Self::resolve_color_hex(sp.default_extruder, filament_colors, None);
                let mut positions = Vec::with_capacity(sp.world_verts.len() * 3);
                for v in sp.world_verts {
                    positions.extend_from_slice(&to_three_coords(v));
                }
                let mut indices = Vec::with_capacity(sp.triangles.len() * 3);
                for t in sp.triangles {
                    if sp.flip_winding {
                        indices.extend_from_slice(&[t.indices[0], t.indices[2], t.indices[1]]);
                    } else {
                        indices.extend_from_slice(&t.indices);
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

            let mut buckets: BTreeMap<(String, usize), BucketBuilder> = BTreeMap::new();
            let v_len = sp.world_verts.len();

            for tri in sp.triangles {
                let [i0, i1, i2] = [tri.indices[0] as usize, tri.indices[1] as usize, tri.indices[2] as usize];
                if i0 >= v_len || i1 >= v_len || i2 >= v_len {
                    continue;
                }
                let verts = [sp.world_verts[i0], sp.world_verts[i1], sp.world_verts[i2]];

                if let Some(ref pc) = tri.paint_color {
                    if let Some(ext) = is_simple_unsplit_paint_color(pc, sp.default_extruder) {
                        let col = Self::resolve_color_hex(ext, filament_colors, None);
                        let bucket = buckets
                            .entry((col.clone(), ext))
                            .or_insert_with(|| BucketBuilder::new(col, ext));
                        bucket.push_tri(verts, sp.flip_winding, &to_three_coords);
                    } else {
                        for sub in decode_paint_color(pc, verts, sp.default_extruder) {
                            let col = Self::resolve_color_hex(sub.extruder, filament_colors, None);
                            let bucket = buckets
                                .entry((col.clone(), sub.extruder))
                                .or_insert_with(|| BucketBuilder::new(col, sub.extruder));
                            bucket.push_tri(sub.verts, sp.flip_winding, &to_three_coords);
                        }
                    }
                } else if !layer_color_changes.is_empty() {
                    for (sub_tri, band_opt) in
                        split_triangle_by_z_bands(verts, world_min[2], layer_color_changes)
                    {
                        let (col, ext) = if let Some(bidx) = band_opt {
                            let band = &layer_color_changes[bidx];
                            let ext = band.extruder.unwrap_or(sp.default_extruder);
                            let col = band
                                .color_hex
                                .clone()
                                .unwrap_or_else(|| Self::resolve_color_hex(ext, filament_colors, None));
                            (col, ext)
                        } else {
                            (
                                Self::resolve_color_hex(sp.default_extruder, filament_colors, None),
                                sp.default_extruder,
                            )
                        };
                        let bucket = buckets
                            .entry((col.clone(), ext))
                            .or_insert_with(|| BucketBuilder::new(col, ext));
                        bucket.push_tri(sub_tri, sp.flip_winding, &to_three_coords);
                    }
                } else if let (Some(ref pid), Some(p1)) = (&tri.pid, tri.p1) {
                    let cg_color = sp
                        .color_groups
                        .get(pid)
                        .and_then(|list| list.get(p1))
                        .map(|s| s.as_str());
                    let col = if filament_colors.is_empty() {
                        Self::resolve_color_hex(sp.default_extruder, &[], cg_color)
                    } else {
                        Self::resolve_color_hex(sp.default_extruder, filament_colors, cg_color)
                    };
                    let bucket = buckets
                        .entry((col.clone(), sp.default_extruder))
                        .or_insert_with(|| BucketBuilder::new(col, sp.default_extruder));
                    bucket.push_tri(verts, sp.flip_winding, &to_three_coords);
                } else {
                    let col = Self::resolve_color_hex(sp.default_extruder, filament_colors, None);
                    let bucket = buckets
                        .entry((col.clone(), sp.default_extruder))
                        .or_insert_with(|| BucketBuilder::new(col, sp.default_extruder));
                    bucket.push_tri(verts, sp.flip_winding, &to_three_coords);
                }
            }

            for ((_, _), bucket) in buckets {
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

        (mesh_parts, plate_dims)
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
        let parsed_model = Self::parse_3dmodel(model_bytes)?;
        let model_settings = entries
            .get("Metadata/model_settings.config")
            .map(|b| Self::parse_model_settings(b))
            .transpose()?;
        let object_cache = Self::load_object_files_cache(entries)?;

        let mut plates = Vec::new();
        if let Some(ref ms) = model_settings {
            for pm in &ms.plates {
                let (_, dims) = Self::collect_plate_parts(
                    &parsed_model,
                    Some(ms),
                    &object_cache,
                    &pm.instances,
                    source_bed,
                    target_spec,
                    &[],
                    &[],
                    recenter_if_different_bed,
                    false,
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

        // Fallback si el .3mf no tiene Metadata/model_settings.config o placas declaradas
        if plates.is_empty() {
            let all_instances: Vec<(String, usize)> = parsed_model
                .build_items
                .iter()
                .map(|b| (b.object_id.clone(), b.instance_index))
                .collect();
            let (_, dims) = Self::collect_plate_parts(
                &parsed_model,
                model_settings.as_ref(),
                &object_cache,
                &all_instances,
                source_bed,
                target_spec,
                &[],
                &[],
                recenter_if_different_bed,
                false,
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
        let object_cache = Self::load_object_files_cache(entries)?;
        let layer_color_changes = Self::parse_layer_color_changes(entries, plate_id);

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

        let (parts, dimensions) = Self::collect_plate_parts(
            &parsed_model,
            model_settings.as_ref(),
            &object_cache,
            &instances,
            source_bed,
            target_spec,
            filament_colors,
            &layer_color_changes,
            recenter_if_different_bed,
            true,
        );

        Ok(PlateMeshPayload {
            plate_id,
            dimensions,
            bed_size: [
                target_spec.bed_width,
                target_spec.bed_depth,
                target_spec.bed_height,
            ],
            parts,
        })
    }
}
