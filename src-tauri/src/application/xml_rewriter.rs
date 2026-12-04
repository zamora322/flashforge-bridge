use std::io::Cursor;

use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};
use quick_xml::{Reader, Writer};

use crate::domain::errors::ConverterError;
use crate::domain::models::{BedBounds, PrinterProfileSpec};
use crate::domain::ports::XmlModelTransformer;
use crate::infrastructure::xml_parser::{Matrix3mf, QuickXmlPlateExtractor};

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

    fn remap_item_transform(
        raw_transform: Option<&str>,
        application: &str,
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        recenter_if_different_bed: bool,
    ) -> (String, bool) {
        let mut mat = Matrix3mf::parse(raw_transform);
        let source_spacing =
            QuickXmlPlateExtractor::detect_source_plate_spacing(application, source_bed.width());

        let tx = mat.m[9];
        let ty = mat.m[10];

        let src_cx = source_bed.center_x();
        let src_cy = source_bed.center_y();
        let dst_cx = target_spec.bed_origin_x + target_spec.bed_width / 2.0;
        let dst_cy = target_spec.bed_origin_y + target_spec.bed_depth / 2.0;

        let col = ((tx - src_cx) / source_spacing).round();
        let row = ((ty - src_cy) / source_spacing).round();

        let local_x = tx - col * source_spacing;
        let local_y = ty - row * source_spacing;

        let different_size = (source_bed.width() - target_spec.bed_width).abs() > 0.5
            || (source_bed.depth() - target_spec.bed_depth).abs() > 0.5;
        let different_origin = (source_bed.min_x - target_spec.bed_origin_x).abs() > 0.5
            || (source_bed.min_y - target_spec.bed_origin_y).abs() > 0.5;

        let should_remap_center = different_origin || (recenter_if_different_bed && different_size);

        if should_remap_center {
            let rel_x = local_x - src_cx;
            let rel_y = local_y - src_cy;
            mat.m[9] = dst_cx + rel_x + col * target_spec.plate_spacing_mm;
            mat.m[10] = dst_cy + rel_y + row * target_spec.plate_spacing_mm;
        } else {
            mat.m[9] = local_x + col * target_spec.plate_spacing_mm;
            mat.m[10] = local_y + row * target_spec.plate_spacing_mm;
        }

        (mat.format(), should_remap_center)
    }
}

impl XmlModelTransformer for QuickXmlModelTransformer {
    fn rewrite_3dmodel_xml(
        &self,
        xml_bytes: &[u8],
        source_bed: BedBounds,
        target_spec: &PrinterProfileSpec,
        recenter_if_different_bed: bool,
    ) -> Result<(Vec<u8>, bool), ConverterError> {
        let parsed_info = QuickXmlPlateExtractor::parse_3dmodel(xml_bytes)?;
        let mut reader = Reader::from_reader(xml_bytes);
        let mut writer = Writer::new(Cursor::new(Vec::with_capacity(xml_bytes.len() + 256)));

        let mut in_application_meta = false;
        let mut did_recenter = false;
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
                        let mut elem = BytesStart::new("item");
                        let mut has_transform = false;
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"transform" {
                                has_transform = true;
                                let val_str = std::str::from_utf8(attr.value.as_ref()).ok();
                                let (new_tr, rec) = Self::remap_item_transform(
                                    val_str,
                                    &parsed_info.application,
                                    source_bed,
                                    target_spec,
                                    recenter_if_different_bed,
                                );
                                did_recenter |= rec;
                                elem.push_attribute(("transform", new_tr.as_str()));
                            } else {
                                elem.push_attribute(attr);
                            }
                        }
                        if !has_transform && recenter_if_different_bed {
                            let (new_tr, rec) = Self::remap_item_transform(
                                None,
                                &parsed_info.application,
                                source_bed,
                                target_spec,
                                recenter_if_different_bed,
                            );
                            if rec {
                                did_recenter = true;
                                elem.push_attribute(("transform", new_tr.as_str()));
                            }
                        }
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
                        let mut elem = BytesStart::new("item");
                        let mut has_transform = false;
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"transform" {
                                has_transform = true;
                                let val_str = std::str::from_utf8(attr.value.as_ref()).ok();
                                let (new_tr, rec) = Self::remap_item_transform(
                                    val_str,
                                    &parsed_info.application,
                                    source_bed,
                                    target_spec,
                                    recenter_if_different_bed,
                                );
                                did_recenter |= rec;
                                elem.push_attribute(("transform", new_tr.as_str()));
                            } else {
                                elem.push_attribute(attr);
                            }
                        }
                        if !has_transform && recenter_if_different_bed {
                            let (new_tr, rec) = Self::remap_item_transform(
                                None,
                                &parsed_info.application,
                                source_bed,
                                target_spec,
                                recenter_if_different_bed,
                            );
                            if rec {
                                did_recenter = true;
                                elem.push_attribute(("transform", new_tr.as_str()));
                            }
                        }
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
                            .write_event(Event::Text(BytesText::new("BambuStudio-2.3.2")))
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
                        .write_event(Event::End(BytesEnd::new(
                            std::str::from_utf8(e.name().as_ref()).unwrap_or("config"),
                        )))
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
