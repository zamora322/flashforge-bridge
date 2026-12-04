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
    pub inline_triangles: Vec<[u32; 3]>,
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
}

#[derive(Debug, Clone)]
pub struct PartMeta {
    pub id: String,
    pub name: String,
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
struct ObjectMeshGeometry {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
}

/// Extractor de XML, geometrias y dimensiones por placa de archivos .3mf.
pub struct QuickXmlPlateExtractor;

impl QuickXmlPlateExtractor {
    pub fn detect_source_plate_spacing(application: &str, source_bed_width: f64) -> f64 {
        let app_lower = application.to_lowercase();
        if app_lower.contains("orcaslicer")
            || app_lower.contains("orca-flashforge")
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

        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => {
                    let local = e.local_name();
                    match local.as_ref() {
                        b"metadata" => {
                            current_meta_name = Self::attr_val(e, b"name");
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
                        current_part = Some(PartMeta {
                            id: id.clone(),
                            name: format!("Parte {id}"),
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
                "extruder" => part.extruder = val.parse().ok(),
                _ => {}
            }
            return;
        }

        if let Some(ref mut obj) = current_obj {
            match key.as_str() {
                "name" => obj.name = val,
                "extruder" => obj.extruder = val.parse().unwrap_or(1),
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
        let mut triangles: Vec<[u32; 3]> = Vec::new();

        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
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
                Ok(Event::End(ref e)) => {
                    if e.local_name().as_ref() == b"object" {
                        if let Some(id) = cur_id.take() {
                            map.insert(
                                id,
                                ObjectMeshGeometry {
                                    vertices: std::mem::take(&mut vertices),
                                    triangles: std::mem::take(&mut triangles),
                                },
                            );
                        }
                    }
                }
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

    fn parse_triangle_attrs(e: &quick_xml::events::BytesStart<'_>) -> Option<[u32; 3]> {
        let mut v1 = None;
        let mut v2 = None;
        let mut v3 = None;
        for attr in e.attributes().flatten() {
            let val = std::str::from_utf8(attr.value.as_ref()).ok()?;
            match attr.key.as_ref() {
                b"v1" => v1 = val.parse::<u32>().ok(),
                b"v2" => v2 = val.parse::<u32>().ok(),
                b"v3" => v3 = val.parse::<u32>().ok(),
                _ => {}
            }
        }
        Some([v1?, v2?, v3?])
    }

    fn load_object_files_cache(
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

    fn collect_plate_parts(
        parsed_model: &Parsed3dModel,
        model_settings: Option<&ParsedModelSettings>,
        object_cache: &HashMap<String, HashMap<String, ObjectMeshGeometry>>,
        instances: &[(String, usize)],
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        filament_colors: &[String],
        recenter_if_different_bed: bool,
    ) -> (Vec<MeshPartData>, PlateDimensions) {
        let source_spacing =
            Self::detect_source_plate_spacing(&parsed_model.application, source_bed.width());

        struct RawPart {
            name: String,
            color_hex: String,
            extruder_index: usize,
            vertices: Vec<[f64; 3]>,
            indices: Vec<u32>,
        }

        let mut raw_parts: Vec<RawPart> = Vec::new();
        let mut world_min = [f64::INFINITY; 3];
        let mut world_max = [f64::NEG_INFINITY; 3];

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

            if res_obj.components.is_empty() && !res_obj.inline_vertices.is_empty() {
                let mut verts = Vec::with_capacity(res_obj.inline_vertices.len());
                for &v in &res_obj.inline_vertices {
                    let wp = build_item.transform.apply(v);
                    for i in 0..3 {
                        world_min[i] = world_min[i].min(wp[i]);
                        world_max[i] = world_max[i].max(wp[i]);
                    }
                    verts.push(wp);
                }
                let indices: Vec<u32> = res_obj
                    .inline_triangles
                    .iter()
                    .flat_map(|t| [t[0], t[1], t[2]])
                    .collect();
                let color_hex = filament_colors
                    .get(default_extruder.saturating_sub(1))
                    .cloned()
                    .unwrap_or_else(|| "#d97706".to_string());
                raw_parts.push(RawPart {
                    name: default_name,
                    color_hex,
                    extruder_index: default_extruder,
                    vertices: verts,
                    indices,
                });
                continue;
            }

            for comp in &res_obj.components {
                let norm_path = comp.path.trim_start_matches('/').to_string();
                let Some(geom) = object_cache
                    .get(&comp.path)
                    .or_else(|| object_cache.get(&norm_path))
                    .and_then(|m| m.get(&comp.object_id))
                else {
                    continue;
                };

                let part_meta = obj_meta.and_then(|m| m.parts.get(&comp.object_id));
                let extruder_idx = part_meta
                    .and_then(|p| p.extruder)
                    .unwrap_or(default_extruder);
                let part_name = part_meta
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| default_name.clone());
                let color_hex = filament_colors
                    .get(extruder_idx.saturating_sub(1))
                    .cloned()
                    .unwrap_or_else(|| "#d97706".to_string());

                let mut verts = Vec::with_capacity(geom.vertices.len());
                for &v in &geom.vertices {
                    let local_p = comp.transform.apply(v);
                    let wp = build_item.transform.apply(local_p);
                    for i in 0..3 {
                        world_min[i] = world_min[i].min(wp[i]);
                        world_max[i] = world_max[i].max(wp[i]);
                    }
                    verts.push(wp);
                }
                let indices: Vec<u32> = geom
                    .triangles
                    .iter()
                    .flat_map(|t| [t[0], t[1], t[2]])
                    .collect();
                raw_parts.push(RawPart {
                    name: part_name,
                    color_hex,
                    extruder_index: extruder_idx,
                    vertices: verts,
                    indices,
                });
            }
        }

        if raw_parts.is_empty() || !world_min[0].is_finite() {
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

        let col = ((cx - src_cx) / source_spacing).round();
        let row = ((cy - src_cy) / source_spacing).round();

        let different_size = (source_bed.width() - target_spec.bed_width).abs() > 0.5
            || (source_bed.depth() - target_spec.bed_depth).abs() > 0.5;
        let different_origin = (source_bed.min_x - target_spec.bed_origin_x).abs() > 0.5
            || (source_bed.min_y - target_spec.bed_origin_y).abs() > 0.5;

        let (dx, dy) = if different_origin || (recenter_if_different_bed && different_size) {
            (
                dst_cx - (col * source_spacing + src_cx),
                dst_cy - (row * source_spacing + src_cy),
            )
        } else {
            (-col * source_spacing, -row * source_spacing)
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

        let mesh_parts = raw_parts
            .into_iter()
            .map(|rp| {
                // Convertir de Z-arriba (3MF) a Y-arriba (Three.js) centrado en la cama
                let mut positions = Vec::with_capacity(rp.vertices.len() * 3);
                for [vx, vy, vz] in rp.vertices {
                    let lx = (vx + dx - dst_cx) as f32;
                    let ly = (vz + dz) as f32;
                    let lz = -(vy + dy - dst_cy) as f32;
                    positions.push(lx);
                    positions.push(ly);
                    positions.push(lz);
                }
                MeshPartData {
                    part_name: rp.name,
                    color_hex: rp.color_hex,
                    extruder_index: rp.extruder_index,
                    positions,
                    indices: rp.indices,
                }
            })
            .collect();

        (
            mesh_parts,
            PlateDimensions {
                width_mm: (width_mm * 10.0).round() / 10.0,
                depth_mm: (depth_mm * 10.0).round() / 10.0,
                height_mm: (height_mm * 10.0).round() / 10.0,
                margin_x_mm: (margin_x_mm * 10.0).round() / 10.0,
                margin_y_mm: (margin_y_mm * 10.0).round() / 10.0,
                fits_bed,
            },
        )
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
        let object_cache = Self::load_object_files_cache(entries)?;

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
            recenter_if_different_bed,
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
