use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Cursor;

use quick_xml::events::{BytesStart, BytesText, Event};
use quick_xml::{Reader, Writer};

use crate::domain::errors::ConverterError;
use crate::domain::models::{BedBounds, PrinterProfileSpec};
use crate::domain::ports::XmlModelTransformer;
use crate::infrastructure::xml_parser::{
    Matrix3mf, Parsed3dModel, ParsedModelSettings, QuickXmlPlateExtractor,
};

/// Reescritor de XML (`3D/3dmodel.model` y `Metadata/model_settings.config`) preservando namespaces y geometrias.
pub struct QuickXmlModelTransformer;

impl QuickXmlModelTransformer {
    fn get_attr(e: &BytesStart<'_>, target: &[u8]) -> Option<String> {
        for a in e.attributes().flatten() {
            if a.key.as_ref() == target {
                return String::from_utf8(a.value.to_vec()).ok();
            }
        }
        None
    }

    fn build_plate_groups(
        parsed_info: &Parsed3dModel,
        model_settings: Option<&ParsedModelSettings>,
        source_bed: BedBounds,
        source_spacing_x: f64,
        source_spacing_y: f64,
    ) -> Vec<Vec<(String, usize)>> {
        let mut groups: Vec<Vec<(String, usize)>> = Vec::new();
        let mut assigned: HashSet<(String, usize)> = HashSet::new();

        if let Some(ms) = model_settings {
            for pm in &ms.plates {
                let mut plate_items = Vec::new();
                for (oid, inst_idx) in &pm.instances {
                    let exists = parsed_info
                        .build_items
                        .iter()
                        .any(|b| &b.object_id == oid && b.instance_index == *inst_idx)
                        || parsed_info.build_items.iter().any(|b| &b.object_id == oid);
                    if exists && assigned.insert((oid.clone(), *inst_idx)) {
                        plate_items.push((oid.clone(), *inst_idx));
                    }
                }
                if !plate_items.is_empty() {
                    groups.push(plate_items);
                }
            }
        }

        let mut leftover_by_slot: BTreeMap<(i32, i32), Vec<(String, usize)>> = BTreeMap::new();
        for item in &parsed_info.build_items {
            let key = (item.object_id.clone(), item.instance_index);
            if assigned.contains(&key) {
                continue;
            }
            let col = ((item.transform.m[9] - source_bed.center_x()) / source_spacing_x).round()
                as i32;
            let row = ((item.transform.m[10] - source_bed.center_y()) / source_spacing_y).round()
                as i32;
            leftover_by_slot.entry((col, row)).or_default().push(key);
        }

        for (_, slot_items) in leftover_by_slot {
            groups.push(slot_items);
        }

        groups
    }

    fn compute_item_deltas_from_bounds(
        parsed_info: &Parsed3dModel,
        model_settings: Option<&ParsedModelSettings>,
        instance_world_bounds: &HashMap<(String, usize), ([f64; 3], [f64; 3])>,
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        recenter_if_different_bed: bool,
    ) -> (HashMap<(String, usize), (f64, f64)>, bool) {
        let source_spacing_x = QuickXmlPlateExtractor::detect_source_plate_spacing(
            &parsed_info.application,
            source_bed.width(),
        );
        let source_spacing_y = QuickXmlPlateExtractor::detect_source_plate_spacing(
            &parsed_info.application,
            source_bed.depth(),
        );

        let plate_groups = Self::build_plate_groups(
            parsed_info,
            model_settings,
            source_bed,
            source_spacing_x,
            source_spacing_y,
        );

        let cols = ((plate_groups.len() as f64).sqrt().ceil() as i32).max(1);
        let mut used_slots: HashSet<(i32, i32)> = HashSet::new();
        let mut item_deltas: HashMap<(String, usize), (f64, f64)> = HashMap::new();
        let mut did_recenter = false;

        let target_spacing_x = target_spec.plate_spacing_mm;
        let target_spacing_y = target_spec.bed_depth * 1.2;
        let dst_cx = target_spec.bed_origin_x + target_spec.bed_width / 2.0;
        let dst_cy = target_spec.bed_origin_y + target_spec.bed_depth / 2.0;
        let different_origin = (source_bed.min_x - target_spec.bed_origin_x).abs() > 0.5
            || (source_bed.min_y - target_spec.bed_origin_y).abs() > 0.5;

        for group in &plate_groups {
            let (bbox_cx, bbox_cy) = if let Some((min_p, max_p)) =
                QuickXmlPlateExtractor::compute_plate_bounds_from_map(
                    instance_world_bounds,
                    group,
                ) {
                (
                    (min_p[0] + max_p[0]) / 2.0,
                    (min_p[1] + max_p[1]) / 2.0,
                )
            } else {
                let mut sum_x = 0.0;
                let mut sum_y = 0.0;
                let mut count = 0usize;
                for (oid, inst_idx) in group {
                    if let Some(it) = parsed_info
                        .build_items
                        .iter()
                        .find(|b| &b.object_id == oid && b.instance_index == *inst_idx)
                        .or_else(|| parsed_info.build_items.iter().find(|b| &b.object_id == oid))
                    {
                        sum_x += it.transform.m[9];
                        sum_y += it.transform.m[10];
                        count += 1;
                    }
                }
                if count > 0 {
                    (sum_x / count as f64, sum_y / count as f64)
                } else {
                    (source_bed.center_x(), source_bed.center_y())
                }
            };

            let mut col = ((bbox_cx - source_bed.center_x()) / source_spacing_x).round() as i32;
            let mut row = ((bbox_cy - source_bed.center_y()) / source_spacing_y).round() as i32;

            if used_slots.contains(&(col, row)) {
                let mut idx = 0i32;
                loop {
                    let cand = (idx % cols, -(idx / cols));
                    if !used_slots.contains(&cand) {
                        col = cand.0;
                        row = cand.1;
                        break;
                    }
                    idx += 1;
                }
            }
            used_slots.insert((col, row));

            let target_cx = dst_cx + (col as f64) * target_spacing_x;
            let target_cy = dst_cy + (row as f64) * target_spacing_y;

            let (dx, dy) = if recenter_if_different_bed {
                let dx = target_cx - bbox_cx;
                let dy = target_cy - bbox_cy;
                if dx.abs() > 0.05 || dy.abs() > 0.05 {
                    did_recenter = true;
                }
                (dx, dy)
            } else if different_origin {
                let src_plate_cx = source_bed.center_x() + (col as f64) * source_spacing_x;
                let src_plate_cy = source_bed.center_y() + (row as f64) * source_spacing_y;
                did_recenter = true;
                (target_cx - src_plate_cx, target_cy - src_plate_cy)
            } else {
                (
                    (col as f64) * (target_spacing_x - source_spacing_x),
                    (row as f64) * (target_spacing_y - source_spacing_y),
                )
            };

            for (oid, inst_idx) in group {
                item_deltas.insert((oid.clone(), *inst_idx), (dx, dy));
            }
        }

        (item_deltas, did_recenter)
    }

    fn compute_item_deltas(
        entries: &BTreeMap<String, Vec<u8>>,
        parsed_info: &Parsed3dModel,
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        recenter_if_different_bed: bool,
    ) -> Result<(HashMap<(String, usize), (f64, f64)>, bool), ConverterError> {
        let model_settings = entries
            .get("Metadata/model_settings.config")
            .map(|b| QuickXmlPlateExtractor::parse_model_settings(b))
            .transpose()?;
        let object_cache = QuickXmlPlateExtractor::load_object_files_cache(entries)?;

        let mut instance_bounds = HashMap::new();
        for item in &parsed_info.build_items {
            let single = [(item.object_id.clone(), item.instance_index)];
            if let Some(bounds) = QuickXmlPlateExtractor::compute_plate_world_bounds(
                parsed_info,
                model_settings.as_ref(),
                &object_cache,
                &single,
            ) {
                instance_bounds.insert((item.object_id.clone(), item.instance_index), bounds);
            }
        }

        Ok(Self::compute_item_deltas_from_bounds(
            parsed_info,
            model_settings.as_ref(),
            &instance_bounds,
            source_bed,
            target_spec,
            recenter_if_different_bed,
        ))
    }

    pub(crate) fn rewrite_3dmodel_xml_with_bounds(
        &self,
        xml_bytes: &[u8],
        parsed_info: &Parsed3dModel,
        model_settings: Option<&ParsedModelSettings>,
        instance_world_bounds: &HashMap<(String, usize), ([f64; 3], [f64; 3])>,
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        recenter_if_different_bed: bool,
    ) -> Result<(Vec<u8>, bool), ConverterError> {
        let (item_deltas, did_recenter) = Self::compute_item_deltas_from_bounds(
            parsed_info,
            model_settings,
            instance_world_bounds,
            source_bed,
            target_spec,
            recenter_if_different_bed,
        );
        Self::apply_3dmodel_rewrites(xml_bytes, &item_deltas, did_recenter)
    }

    fn apply_3dmodel_rewrites(
        xml_bytes: &[u8],
        item_deltas: &HashMap<(String, usize), (f64, f64)>,
        did_recenter: bool,
    ) -> Result<(Vec<u8>, bool), ConverterError> {
        let mut reader = Reader::from_reader(xml_bytes);
        let mut writer = Writer::new(Cursor::new(Vec::with_capacity(xml_bytes.len() + 256)));

        let mut in_application_meta = false;
        let mut instance_counters: HashMap<String, usize> = HashMap::new();
        let mut buf = Vec::new();

        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => {
                    let local = e.local_name();
                    if local.as_ref() == b"metadata"
                        && Self::get_attr(e, b"name").as_deref() == Some("Application")
                    {
                        in_application_meta = true;
                        writer
                            .write_event(Event::Start(e.to_owned()))
                            .map_err(|err| ConverterError::Xml(err.to_string()))?;
                    } else if local.as_ref() == b"item" {
                        let oid = Self::get_attr(e, b"objectid").unwrap_or_default();
                        let idx = *instance_counters.entry(oid.clone()).or_insert(0);
                        instance_counters.insert(oid.clone(), idx + 1);
                        let delta = item_deltas.get(&(oid.clone(), idx)).copied().unwrap_or((0.0, 0.0));
                        let elem = Self::rewrite_item_element(e, &oid, delta);
                        writer
                            .write_event(Event::Start(elem))
                            .map_err(|err| ConverterError::Xml(err.to_string()))?;
                    } else {
                        writer
                            .write_event(Event::Start(e.to_owned()))
                            .map_err(|err| ConverterError::Xml(err.to_string()))?;
                    }
                }
                Ok(Event::Empty(ref e)) => {
                    if e.local_name().as_ref() == b"item" {
                        let oid = Self::get_attr(e, b"objectid").unwrap_or_default();
                        let idx = *instance_counters.entry(oid.clone()).or_insert(0);
                        instance_counters.insert(oid.clone(), idx + 1);
                        let delta = item_deltas.get(&(oid.clone(), idx)).copied().unwrap_or((0.0, 0.0));
                        let elem = Self::rewrite_item_element(e, &oid, delta);
                        writer
                            .write_event(Event::Empty(elem))
                            .map_err(|err| ConverterError::Xml(err.to_string()))?;
                    } else {
                        writer
                            .write_event(Event::Empty(e.to_owned()))
                            .map_err(|err| ConverterError::Xml(err.to_string()))?;
                    }
                }
                Ok(Event::Text(ref e)) => {
                    if in_application_meta {
                        writer
                            .write_event(Event::Text(BytesText::new("OrcaSlicer-2.3.0")))
                            .map_err(|err| ConverterError::Xml(err.to_string()))?;
                    } else {
                        writer
                            .write_event(Event::Text(e.to_owned()))
                            .map_err(|err| ConverterError::Xml(err.to_string()))?;
                    }
                }
                Ok(Event::End(ref e)) => {
                    if e.local_name().as_ref() == b"metadata" {
                        in_application_meta = false;
                    }
                    writer
                        .write_event(Event::End(e.to_owned()))
                        .map_err(|err| ConverterError::Xml(err.to_string()))?;
                }
                Ok(Event::Eof) => break,
                Ok(ev) => {
                    writer
                        .write_event(ev.into_owned())
                        .map_err(|err| ConverterError::Xml(err.to_string()))?;
                }
                Err(err) => return Err(ConverterError::Xml(err.to_string())),
            }
            buf.clear();
        }

        Ok((writer.into_inner().into_inner(), did_recenter))
    }

    fn rewrite_item_element(
        e: &BytesStart<'_>,
        oid: &str,
        delta: (f64, f64),
    ) -> BytesStart<'static> {
        let mut elem = BytesStart::new("item");
        let mut has_transform = false;
        let (dx, dy) = delta;

        for attr in e.attributes().flatten() {
            if attr.key.as_ref() == b"transform" {
                has_transform = true;
                let val_str = std::str::from_utf8(attr.value.as_ref()).ok();
                let mut mat = Matrix3mf::parse(val_str);
                mat.m[9] += dx;
                mat.m[10] += dy;
                let formatted = mat.format();
                elem.push_attribute(("transform", formatted.as_str()));
            } else {
                elem.push_attribute((attr.key.as_ref(), attr.value.as_ref()));
            }
        }

        if !has_transform && (dx.abs() > 1e-6 || dy.abs() > 1e-6) {
            let mut mat = Matrix3mf::default();
            mat.m[9] = dx;
            mat.m[10] = dy;
            let formatted = mat.format();
            elem.push_attribute(("transform", formatted.as_str()));
        }

        let _ = oid;
        elem.into_owned()
    }
}

impl XmlModelTransformer for QuickXmlModelTransformer {
    fn rewrite_3dmodel_xml(
        &self,
        entries: &BTreeMap<String, Vec<u8>>,
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        recenter_if_different_bed: bool,
    ) -> Result<(Vec<u8>, bool), ConverterError> {
        let xml_bytes = entries
            .get("3D/3dmodel.model")
            .ok_or_else(|| ConverterError::InvalidThreeMf("Falta 3D/3dmodel.model".into()))?;
        let parsed_info = QuickXmlPlateExtractor::parse_3dmodel_metadata_only(xml_bytes)?;
        let (item_deltas, did_recenter) = Self::compute_item_deltas(
            entries,
            &parsed_info,
            source_bed,
            target_spec,
            recenter_if_different_bed,
        )?;
        Self::apply_3dmodel_rewrites(xml_bytes, &item_deltas, did_recenter)
    }

    fn rewrite_model_settings_xml(
        &self,
        xml_bytes: &[u8],
        enable_support: bool,
        filament_slot_count: usize,
    ) -> Result<Vec<u8>, ConverterError> {
        let mut reader = Reader::from_reader(xml_bytes);
        let mut writer = Writer::new(Cursor::new(Vec::with_capacity(xml_bytes.len() + 256)));

        let mut in_object = false;
        let mut object_has_support_meta = false;
        let mut in_plate = false;
        let mut buf = Vec::new();

        let filament_maps_val = vec!["1"; filament_slot_count.max(1)].join(" ");

        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => {
                    match e.local_name().as_ref() {
                        b"object" => {
                            in_object = true;
                            object_has_support_meta = false;
                        }
                        b"plate" => {
                            in_plate = true;
                        }
                        b"metadata" => {
                            if in_object
                                && Self::get_attr(e, b"key").as_deref() == Some("enable_support")
                            {
                                object_has_support_meta = true;
                            }
                            if in_plate
                                && Self::get_attr(e, b"key").as_deref() == Some("filament_maps")
                            {
                                let mut elem = BytesStart::new("metadata");
                                elem.push_attribute(("key", "filament_maps"));
                                elem.push_attribute(("value", filament_maps_val.as_str()));
                                writer
                                    .write_event(Event::Start(elem))
                                    .map_err(|err| ConverterError::Xml(err.to_string()))?;
                                buf.clear();
                                continue;
                            }
                        }
                        _ => {}
                    }
                    writer
                        .write_event(Event::Start(e.to_owned()))
                        .map_err(|err| ConverterError::Xml(err.to_string()))?;
                }
                Ok(Event::Empty(ref e)) => {
                    if e.local_name().as_ref() == b"metadata" {
                        if in_object
                            && Self::get_attr(e, b"key").as_deref() == Some("enable_support")
                        {
                            object_has_support_meta = true;
                        }
                        if in_plate
                            && Self::get_attr(e, b"key").as_deref() == Some("filament_maps")
                        {
                            let mut elem = BytesStart::new("metadata");
                            elem.push_attribute(("key", "filament_maps"));
                            elem.push_attribute(("value", filament_maps_val.as_str()));
                            writer
                                .write_event(Event::Empty(elem))
                                .map_err(|err| ConverterError::Xml(err.to_string()))?;
                            buf.clear();
                            continue;
                        }
                    }
                    writer
                        .write_event(Event::Empty(e.to_owned()))
                        .map_err(|err| ConverterError::Xml(err.to_string()))?;
                }
                Ok(Event::End(ref e)) => {
                    if e.local_name().as_ref() == b"object" {
                        if enable_support && !object_has_support_meta {
                            let mut sup = BytesStart::new("metadata");
                            sup.push_attribute(("key", "enable_support"));
                            sup.push_attribute(("value", "1"));
                            writer
                                .write_event(Event::Empty(sup))
                                .map_err(|err| ConverterError::Xml(err.to_string()))?;
                        }
                        in_object = false;
                    } else if e.local_name().as_ref() == b"plate" {
                        in_plate = false;
                    }
                    writer
                        .write_event(Event::End(e.to_owned()))
                        .map_err(|err| ConverterError::Xml(err.to_string()))?;
                }
                Ok(Event::Eof) => break,
                Ok(ev) => {
                    writer
                        .write_event(ev.into_owned())
                        .map_err(|err| ConverterError::Xml(err.to_string()))?;
                }
                Err(err) => return Err(ConverterError::Xml(err.to_string())),
            }
            buf.clear();
        }

        Ok(writer.into_inner().into_inner())
    }
}
