pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod presentation;

use presentation::commands::{
    convert_3mf_batch, convert_3mf_file, get_plate_mesh, get_profile_catalog, inspect_3mf_files,
    open_in_slicer, read_locale_file, reveal_in_file_manager, AppContainer,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let container =
        AppContainer::build().expect("No se pudieron cargar los perfiles embebidos de Creator 5");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(container)
        .invoke_handler(tauri::generate_handler![
            get_profile_catalog,
            inspect_3mf_files,
            get_plate_mesh,
            convert_3mf_file,
            convert_3mf_batch,
            reveal_in_file_manager,
            open_in_slicer,
            read_locale_file
        ])
        .run(tauri::generate_context!())
        .expect("Error al ejecutar Flashforge Bridge");
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use serde_json::{json, Map, Value};

    use crate::application::settings_converter::Creator5SettingsTransformer;
    use crate::domain::models::{BedType, ConversionOptions, FilamentBrand};
    use crate::domain::ports::ThreeMfArchiveStore;
    use crate::infrastructure::xml_parser::QuickXmlPlateExtractor;
    use crate::infrastructure::zip_archive::ZipThreeMfArchiveStore;
    use crate::presentation::commands::AppContainer;

    fn make_box_object_model(id: &str, half_x: f64, half_y: f64, height: f64) -> Vec<u8> {
        let half_z = height / 2.0;
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
  <resources>
    <object id="{id}" type="model">
      <mesh>
        <vertices>
          <vertex x="-{half_x}" y="-{half_y}" z="-{half_z}"/>
          <vertex x="{half_x}" y="-{half_y}" z="-{half_z}"/>
          <vertex x="{half_x}" y="{half_y}" z="-{half_z}"/>
          <vertex x="-{half_x}" y="{half_y}" z="-{half_z}"/>
          <vertex x="-{half_x}" y="-{half_y}" z="{half_z}"/>
          <vertex x="{half_x}" y="-{half_y}" z="{half_z}"/>
          <vertex x="{half_x}" y="{half_y}" z="{half_z}"/>
          <vertex x="-{half_x}" y="{half_y}" z="{half_z}"/>
        </vertices>
        <triangles>
          <triangle v1="0" v2="1" v3="2"/>
          <triangle v1="0" v2="2" v3="3"/>
          <triangle v1="4" v2="5" v3="6"/>
          <triangle v1="4" v2="6" v3="7"/>
          <triangle v1="0" v2="1" v3="5"/>
          <triangle v1="0" v2="5" v3="4"/>
          <triangle v1="2" v2="3" v3="7"/>
          <triangle v1="2" v2="7" v3="6"/>
        </triangles>
      </mesh>
    </object>
  </resources>
  <build/>
</model>"#
        )
        .into_bytes()
    }

    /// Genera un archivo .3mf sintetico equivalente a un proyecto multiplaca de MakerWorld/Bambu Lab P1S.
    fn build_bambu_multiplate_fixture(path: &Path) {
        let mut entries = BTreeMap::new();
        entries.insert(
            "3D/3dmodel.model".to_string(),
            br#"<?xml version='1.0' encoding='UTF-8'?>
<model xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" unit="millimeter" xml:lang="en-US" requiredextensions="p" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021">
 <metadata name="Application">BambuStudio-02.06.00.51</metadata>
 <metadata name="Title">Scanner Case</metadata>
 <metadata name="Designer">TestDesigner</metadata>
 <resources>
  <object id="3" p:UUID="00000001-61cb-4c03-9d28-80fed5dfa1dc" type="model">
   <components>
    <component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0" />
   </components>
  </object>
  <object id="5" p:UUID="00000002-61cb-4c03-9d28-80fed5dfa1dc" type="model">
   <components>
    <component p:path="/3D/Objects/object_2.model" objectid="4" transform="1 0 0 0 1 0 0 0 1 0 0 0" />
   </components>
  </object>
  <object id="7" p:UUID="00000003-61cb-4c03-9d28-80fed5dfa1dc" type="model">
   <components>
    <component p:path="/3D/Objects/object_3.model" objectid="6" transform="1 0 0 0 1 0 0 0 1 0 0 0" />
   </components>
  </object>
  <object id="9" p:UUID="00000004-61cb-4c03-9d28-80fed5dfa1dc" type="model">
   <components>
    <component p:path="/3D/Objects/object_4.model" objectid="8" transform="1 0 0 0 1 0 0 0 1 0 0 0" />
   </components>
  </object>
 </resources>
 <build p:UUID="2c7c17d8-22b5-4d84-8835-1976022ea369">
  <item objectid="3" transform="1 0 0 0 1 0 0 0 1 128 128 18.5" printable="1" />
  <item objectid="5" transform="1 0 0 0 1 0 0 0 1 435.2 128 22.5" printable="1" />
  <item objectid="7" transform="1 0 0 0 1 0 0 0 1 197.875 -179.996141 3" printable="1" />
  <item objectid="9" transform="1 0 0 0 1 0 0 0 1 58.125 -179.996141 3" printable="1" />
 </build>
</model>"#
                .to_vec(),
        );

        entries.insert(
            "3D/Objects/object_1.model".to_string(),
            make_box_object_model("1", 90.0, 60.0, 37.0),
        );
        entries.insert(
            "3D/Objects/object_2.model".to_string(),
            make_box_object_model("4", 102.65, 72.25, 45.0),
        );
        entries.insert(
            "3D/Objects/object_3.model".to_string(),
            make_box_object_model("6", 12.0, 8.0, 6.0),
        );
        entries.insert(
            "3D/Objects/object_4.model".to_string(),
            make_box_object_model("8", 12.0, 8.0, 6.0),
        );

        entries.insert(
            "Metadata/model_settings.config".to_string(),
            br#"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <object id="3"><metadata key="name" value="Lid"/><metadata key="extruder" value="1"/></object>
  <object id="5"><metadata key="name" value="Bottom"/><metadata key="extruder" value="1"/></object>
  <object id="7"><metadata key="name" value="Latch1"/><metadata key="extruder" value="2"/></object>
  <object id="9"><metadata key="name" value="Latch2"/><metadata key="extruder" value="2"/></object>
  <plate>
    <metadata key="plater_id" value="1"/>
    <metadata key="filament_maps" value="1 1"/>
    <model_instance><metadata key="object_id" value="3"/><metadata key="instance_id" value="0"/></model_instance>
  </plate>
  <plate>
    <metadata key="plater_id" value="2"/>
    <metadata key="filament_maps" value="1 1"/>
    <model_instance><metadata key="object_id" value="5"/><metadata key="instance_id" value="0"/></model_instance>
  </plate>
  <plate>
    <metadata key="plater_id" value="3"/>
    <metadata key="filament_maps" value="1 1"/>
    <model_instance><metadata key="object_id" value="7"/><metadata key="instance_id" value="0"/></model_instance>
    <model_instance><metadata key="object_id" value="9"/><metadata key="instance_id" value="0"/></model_instance>
  </plate>
</config>"#
                .to_vec(),
        );

        let mut settings = Map::new();
        settings.insert("printer_model".into(), json!("Bambu Lab P1S"));
        settings.insert(
            "printable_area".into(),
            json!(["0x0", "256x0", "256x256", "0x256"]),
        );
        settings.insert("nozzle_diameter".into(), json!(["0.4"]));
        settings.insert("layer_height".into(), json!("0.16"));
        settings.insert("wall_loops".into(), json!("2"));
        settings.insert("sparse_infill_density".into(), json!("15%"));
        settings.insert("enable_support".into(), json!("1"));
        settings.insert("support_type".into(), json!("tree(auto)"));
        settings.insert("filament_colour".into(), json!(["#000000", "#FFFFFF"]));
        settings.insert("filament_type".into(), json!(["PLA", "PLA"]));
        settings.insert(
            "filament_settings_id".into(),
            json!([
                "Bambu PLA Basic @BBL P1S 0.4 nozzle",
                "Bambu PLA Basic @BBL P1S 0.4 nozzle"
            ]),
        );
        entries.insert(
            "Metadata/project_settings.config".to_string(),
            serde_json::to_vec_pretty(&settings).unwrap(),
        );

        entries.insert(
            "Metadata/cut_information.xml".to_string(),
            b"<objects/>".to_vec(),
        );
        entries.insert(
            "Metadata/filament_sequence.json".to_string(),
            b"{}".to_vec(),
        );
        entries.insert(
            "Metadata/plate_1.json".to_string(),
            b"{}".to_vec(),
        );

        ZipThreeMfArchiveStore.write_archive(path, &entries).unwrap();
    }

    fn build_synthetic_3mf(
        path: &Path,
        project_settings: Map<String, Value>,
        model_xml: &str,
    ) {
        let mut entries = BTreeMap::new();
        entries.insert("3D/3dmodel.model".to_string(), model_xml.as_bytes().to_vec());
        entries.insert(
            "3D/Objects/object_1.model".to_string(),
            br#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
  <resources>
    <object id="1" type="model">
      <mesh>
        <vertices>
          <vertex x="-10" y="-10" z="0"/>
          <vertex x="10" y="-10" z="0"/>
          <vertex x="10" y="10" z="0"/>
          <vertex x="-10" y="10" z="0"/>
          <vertex x="0" y="0" z="20"/>
        </vertices>
        <triangles>
          <triangle v1="0" v2="1" v3="4"/>
          <triangle v1="1" v2="2" v3="4"/>
          <triangle v1="2" v2="3" v3="4"/>
          <triangle v1="3" v2="0" v3="4"/>
        </triangles>
      </mesh>
    </object>
  </resources>
  <build/>
</model>"#
                .to_vec(),
        );
        entries.insert(
            "Metadata/project_settings.config".to_string(),
            serde_json::to_vec_pretty(&project_settings).unwrap(),
        );
        entries.insert(
            "Metadata/model_settings.config".to_string(),
            br#"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <object id="2">
    <metadata key="name" value="PiezaPrueba"/>
    <metadata key="extruder" value="1"/>
  </object>
  <plate>
    <metadata key="plater_id" value="1"/>
    <metadata key="filament_maps" value="1 1"/>
    <model_instance>
      <metadata key="object_id" value="2"/>
      <metadata key="instance_id" value="0"/>
    </model_instance>
  </plate>
</config>"#
                .to_vec(),
        );

        ZipThreeMfArchiveStore.write_archive(path, &entries).unwrap();
    }

    #[test]
    fn test_inspect_scanner_case() {
        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("ff_bridge_test_inspect");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src = tmp_dir.join("Scanner+Case.3mf");
        build_bambu_multiplate_fixture(&src);

        let res = container
            .inspect_service
            .inspect_file(&src, &ConversionOptions::default())
            .unwrap();

        assert_eq!(res.plates.len(), 3);
        assert_eq!(res.filaments.len(), 2);
        assert_eq!(res.filaments[0].color, "#000000");
        assert_eq!(res.filaments[1].color, "#FFFFFF");
        assert_eq!(res.source_printer, "Bambu Lab P1S");
        assert_eq!(res.designer_settings.layer_height, "0.16");
        assert_eq!(res.designer_settings.wall_loops, "2");
        assert_eq!(res.designer_settings.sparse_infill_density, "15%");
        assert!(res.designer_settings.enable_support);
        assert_eq!(res.designer_settings.support_type, "tree(auto)");
        assert!(!res.has_multi_color_overflow);
        for plate in &res.plates {
            assert!(plate.dimensions.width_mm > 10.0);
            assert!(plate.dimensions.fits_bed);
        }

        let json_val = serde_json::to_value(&res).unwrap();
        let dims0 = &json_val["plates"][0]["dimensions"];
        let mx = dims0["marginXMm"].as_f64().expect("Falta marginXMm");
        let my = dims0["marginYMm"].as_f64().expect("Falta marginYMm");
        assert!(mx.is_finite() && mx >= 0.0);
        assert!(my.is_finite() && my >= 0.0);
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_convert_scanner_case_matches_creator5_expectations() {
        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("creator5_test_convert");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src = tmp_dir.join("Scanner+Case.3mf");
        build_bambu_multiplate_fixture(&src);

        let opts = ConversionOptions {
            target_printer_id: "creator5".to_string(),
            nozzle_diameter: "0.4".to_string(),
            bed_type: BedType::TexturedPei,
            filament_brand: FilamentBrand::Generic,
            recenter_if_different_bed: true,
            output_dir: Some(tmp_dir.to_string_lossy().to_string()),
            ..Default::default()
        };

        let result = container.convert_service.convert_file(&src, &opts).unwrap();
        assert_eq!(result.filament_count_final, 4);
        assert_eq!(result.output_file_name, "Scanner+Case_CREATOR5.3mf");

        let orig_entries = ZipThreeMfArchiveStore.read_archive(&src).unwrap();
        let out_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&result.output_path))
            .unwrap();

        // Geometrias intactas byte-a-byte
        for name in [
            "3D/Objects/object_1.model",
            "3D/Objects/object_2.model",
            "3D/Objects/object_3.model",
            "3D/Objects/object_4.model",
        ] {
            assert_eq!(orig_entries.get(name), out_entries.get(name));
        }

        // Metadatos Bambu eliminados
        assert!(!out_entries.contains_key("Metadata/cut_information.xml"));
        assert!(!out_entries.contains_key("Metadata/filament_sequence.json"));
        assert!(!out_entries.contains_key("Metadata/plate_1.json"));

        // Verificar 3D/3dmodel.model actualizado a OrcaSlicer-2.3.0 y espaciado 307.2 mm (256 * 1.2)
        let parsed_out =
            QuickXmlPlateExtractor::parse_3dmodel(out_entries.get("3D/3dmodel.model").unwrap())
                .unwrap();
        assert_eq!(parsed_out.application, "OrcaSlicer-2.3.0");
        let plate2_item = parsed_out
            .build_items
            .iter()
            .find(|i| i.object_id == "5")
            .unwrap();
        assert!((plate2_item.transform.m[9] - 435.2).abs() < 0.01);
        let plate3_item = parsed_out
            .build_items
            .iter()
            .find(|i| i.object_id == "7")
            .unwrap();
        assert!((plate3_item.transform.m[10] - (-179.2)).abs() < 0.05);

        // Verificar Metadata/project_settings.config
        let cfg: Map<String, Value> =
            serde_json::from_slice(out_entries.get("Metadata/project_settings.config").unwrap())
                .unwrap();
        assert_eq!(
            cfg.get("printer_model").and_then(Value::as_str),
            Some("Flashforge Creator 5")
        );
        assert_eq!(
            cfg.get("gcode_flavor").and_then(Value::as_str),
            Some("klipper")
        );
        assert_eq!(
            cfg.get("single_extruder_multi_material")
                .and_then(Value::as_str),
            Some("0")
        );
        let before_layer = cfg
            .get("before_layer_change_gcode")
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(before_layer.contains("G92 E0"));
        assert_eq!(
            cfg.get("printable_height").and_then(Value::as_str),
            Some("256")
        );
        assert_eq!(
            cfg.get("nozzle_diameter")
                .and_then(Value::as_array)
                .map(|a| a.len()),
            Some(4)
        );
        assert_eq!(
            cfg.get("filament_settings_id")
                .and_then(Value::as_array)
                .map(|a| a.len()),
            Some(4)
        );
        assert_eq!(
            cfg.get("layer_height").and_then(Value::as_str),
            Some("0.16")
        );
        assert_eq!(cfg.get("wall_loops").and_then(Value::as_str), Some("2"));
        assert_eq!(
            cfg.get("sparse_infill_density").and_then(Value::as_str),
            Some("15%")
        );
        assert_eq!(
            cfg.get("enable_support").and_then(Value::as_str),
            Some("1")
        );
        let diffs = cfg
            .get("different_settings_to_system")
            .and_then(Value::as_array)
            .unwrap();
        assert_eq!(diffs.len(), 6);
        assert!(!diffs[0].as_str().unwrap().is_empty());

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_convert_preserves_more_than_4_filaments() {
        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("creator5_test_6colors");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        let src = tmp_dir.join("multicolor6.3mf");
        let mut settings = Map::new();
        settings.insert(
            "printable_area".into(),
            json!(["0x0", "256x0", "256x256", "0x256"]),
        );
        settings.insert("layer_height".into(), json!("0.20"));
        settings.insert(
            "filament_colour".into(),
            json!(["#FF0000", "#00FF00", "#0000FF", "#FFFF00", "#FF00FF", "#00FFFF"]),
        );
        settings.insert(
            "filament_type".into(),
            json!(["PLA", "PLA", "PETG", "PLA", "PLA", "PETG"]),
        );
        settings.insert(
            "filament_settings_id".into(),
            json!([
                "Bambu PLA Basic",
                "Bambu PLA Matte",
                "Bambu PETG HF",
                "Bambu PLA Basic",
                "Bambu PLA Silk",
                "Generic PETG"
            ]),
        );

        let model_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06">
  <metadata name="Application">BambuStudio-02.06.00.51</metadata>
  <resources>
    <object id="2" type="model">
      <components>
        <component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
      </components>
    </object>
  </resources>
  <build>
    <item objectid="2" transform="1 0 0 0 1 0 0 0 1 128 128 0"/>
  </build>
</model>"#;

        build_synthetic_3mf(&src, settings, model_xml);

        let opts = ConversionOptions {
            output_dir: Some(tmp_dir.to_string_lossy().to_string()),
            ..Default::default()
        };
        let res = container.convert_service.convert_file(&src, &opts).unwrap();
        assert_eq!(res.filament_count_final, 6);
        assert!(res
            .warnings
            .iter()
            .any(|w| w.code == "MULTI_COLOR_FILAMENT_CHANGE"));

        let out_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res.output_path))
            .unwrap();
        let cfg: Map<String, Value> =
            serde_json::from_slice(out_entries.get("Metadata/project_settings.config").unwrap())
                .unwrap();

        assert_eq!(
            cfg.get("filament_colour").and_then(Value::as_array).map(|a| a.len()),
            Some(6)
        );
        assert_eq!(
            cfg.get("filament_type").and_then(Value::as_array).map(|a| a.len()),
            Some(6)
        );
        assert_eq!(
            cfg.get("filament_settings_id").and_then(Value::as_array),
            Some(&vec![
                json!("Generic PLA @FF C5"),
                json!("Generic PLA @FF C5"),
                json!("Generic PETG @FF C5"),
                json!("Generic PLA @FF C5"),
                json!("Generic PLA @FF C5"),
                json!("Generic PETG @FF C5"),
            ])
        );
        assert_eq!(
            cfg.get("filament_diameter").and_then(Value::as_array),
            Some(&vec![json!("1.75"); 6])
        );
        assert_eq!(
            cfg.get("filament_map").and_then(Value::as_array),
            Some(&vec![
                json!("1"),
                json!("2"),
                json!("3"),
                json!("4"),
                json!("1"),
                json!("2")
            ])
        );
        assert_eq!(
            cfg.get("flush_volumes_matrix")
                .and_then(Value::as_array)
                .map(|a| a.len()),
            Some(36)
        );
        assert_eq!(
            cfg.get("nozzle_diameter").and_then(Value::as_array).map(|a| a.len()),
            Some(4)
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_convert_recenters_smaller_bed() {
        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("creator5_test_recenter");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        let src = tmp_dir.join("a1mini.3mf");
        let mut settings = Map::new();
        settings.insert(
            "printable_area".into(),
            json!(["0x0", "180x0", "180x180", "0x180"]),
        );
        settings.insert("filament_colour".into(), json!(["#FF8800"]));
        settings.insert("filament_type".into(), json!(["PLA"]));

        let model_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06">
  <metadata name="Application">BambuStudio-02.06.00.51</metadata>
  <resources>
    <object id="2" type="model">
      <components>
        <component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
      </components>
    </object>
  </resources>
  <build>
    <item objectid="2" transform="1 0 0 0 1 0 0 0 1 90 90 10"/>
  </build>
</model>"#;

        build_synthetic_3mf(&src, settings, model_xml);

        let opts = ConversionOptions {
            recenter_if_different_bed: true,
            output_dir: Some(tmp_dir.to_string_lossy().to_string()),
            ..Default::default()
        };
        let res = container.convert_service.convert_file(&src, &opts).unwrap();
        assert!(res.recentered);

        let out_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res.output_path))
            .unwrap();
        let parsed =
            QuickXmlPlateExtractor::parse_3dmodel(out_entries.get("3D/3dmodel.model").unwrap())
                .unwrap();
        let item = parsed.build_items.first().unwrap();
        assert!((item.transform.m[9] - 128.0).abs() < 0.01);
        assert!((item.transform.m[10] - 128.0).abs() < 0.01);
        assert!((item.transform.m[11] - 10.0).abs() < 0.01);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_extract_plate_mesh_scanner_case() {
        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("ff_bridge_test_mesh");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src = tmp_dir.join("Scanner+Case.3mf");
        build_bambu_multiplate_fixture(&src);

        let mesh = container
            .inspect_service
            .extract_plate_mesh(&src, 2, &ConversionOptions::default())
            .unwrap();

        assert_eq!(mesh.plate_id, 2);
        assert!(!mesh.parts.is_empty());
        assert!(mesh.parts.iter().any(|p| !p.positions.is_empty() && !p.indices.is_empty()));
        assert!((mesh.dimensions.width_mm - 205.3).abs() < 2.0);
        assert!((mesh.dimensions.depth_mm - 144.5).abs() < 2.0);
        assert!((mesh.dimensions.height_mm - 45.0).abs() < 2.0);
        // Asegurar helper de settings usado sin warnings
        let default_bounds = Creator5SettingsTransformer::<crate::infrastructure::embedded_profiles::EmbeddedProfileRepository>::parse_bed_bounds(&Map::new());
        assert_eq!((default_bounds.width(), default_bounds.depth()), (256.0, 256.0));
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_warning_params_and_locale_validation() {
        let tmp_dir = std::env::temp_dir().join("ff_bridge_locale_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        let bad_ext = tmp_dir.join("fr.txt");
        std::fs::write(&bad_ext, "{}").unwrap();
        assert!(crate::presentation::commands::read_validated_locale_file(&bad_ext).is_err());

        let ok_json = tmp_dir.join("fr.json");
        std::fs::write(&ok_json, r#"{"_meta":{"code":"fr","nativeName":"Français"}}"#).unwrap();
        let content = crate::presentation::commands::read_validated_locale_file(&ok_json).unwrap();
        assert!(content.contains("Français"));

        let huge_json = tmp_dir.join("huge.json");
        let huge_bytes = vec![b'a'; 1_048_600];
        std::fs::write(&huge_json, huge_bytes).unwrap();
        assert!(crate::presentation::commands::read_validated_locale_file(&huge_json).is_err());

        // Verificar que MULTI_COLOR_FILAMENT_CHANGE incluye params["count"]
        let container = AppContainer::build().unwrap();
        let mut settings = Map::new();
        settings.insert(
            "filament_colour".into(),
            json!(["#111111", "#222222", "#333333", "#444444", "#555555", "#666666"]),
        );
        let src = tmp_dir.join("six.3mf");
        let model_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06">
  <resources>
    <object id="2" type="model">
      <components>
        <component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
      </components>
    </object>
  </resources>
  <build><item objectid="2" transform="1 0 0 0 1 0 0 0 1 128 128 0"/></build>
</model>"#;
        build_synthetic_3mf(&src, settings, model_xml);
        let inspected = container
            .inspect_service
            .inspect_file(&src, &ConversionOptions::default())
            .unwrap();
        let mc_warn = inspected
            .warnings
            .iter()
            .find(|w| w.code == "MULTI_COLOR_FILAMENT_CHANGE")
            .unwrap();
        assert_eq!(
            mc_warn.params.as_ref().and_then(|p| p.get("count")).map(String::as_str),
            Some("6")
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_cross_platform_zip_paths_and_opener_validation() {
        use std::io::Write;
        use crate::domain::ports::SystemOpener;
        use crate::infrastructure::system_opener::NativeSystemOpener;

        let tmp_dir = std::env::temp_dir().join("ff_bridge_cross_platform_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        // Crear un ZIP simulando separadores '\' estilo Windows
        let win_zip = tmp_dir.join("win_paths.3mf");
        {
            let f = std::fs::File::create(&win_zip).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            w.start_file(r"3D\3dmodel.model", opts).unwrap();
            w.write_all(b"<model/>").unwrap();
            w.finish().unwrap();
        }

        let entries = ZipThreeMfArchiveStore.read_archive(&win_zip).unwrap();
        assert!(entries.contains_key("3D/3dmodel.model"));

        let missing = tmp_dir.join("does_not_exist.3mf");
        assert!(NativeSystemOpener.reveal_in_file_manager(&missing).is_err());
        assert!(NativeSystemOpener.open_in_slicer(&missing).is_err());

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_convert_all_five_flashforge_printers() {
        use crate::domain::ports::ProfileRepository;

        let container = AppContainer::build().unwrap();
        let catalog = container.repo.catalog();
        let ids: Vec<&str> = catalog.printers.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["creator5", "creator5_pro", "ad5x", "ad5m", "ad5m_pro"]
        );

        let tmp_dir = std::env::temp_dir().join("ff_bridge_five_printers_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src = tmp_dir.join("Scanner+Case.3mf");
        build_bambu_multiplate_fixture(&src);

        // 1. Creator 5 Pro
        let res_c5p = container
            .convert_service
            .convert_file(
                &src,
                &ConversionOptions {
                    target_printer_id: "creator5_pro".into(),
                    output_dir: Some(tmp_dir.to_string_lossy().to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(res_c5p.output_file_name, "Scanner+Case_CREATOR5PRO.3mf");
        assert_eq!(res_c5p.filament_count_final, 4);
        let c5p_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res_c5p.output_path))
            .unwrap();
        let c5p_cfg: Map<String, Value> =
            serde_json::from_slice(c5p_entries.get("Metadata/project_settings.config").unwrap())
                .unwrap();
        assert_eq!(
            c5p_cfg.get("printer_model").and_then(Value::as_str),
            Some("Flashforge Creator 5 Pro")
        );
        assert_eq!(
            c5p_cfg.get("nozzle_diameter").and_then(Value::as_array).map(|a| a.len()),
            Some(4)
        );

        // 2. AD5X (IFS 1 extrusor + 4 slots + cama 220x220 origen 0..220)
        let res_ad5x = container
            .convert_service
            .convert_file(
                &src,
                &ConversionOptions {
                    target_printer_id: "ad5x".into(),
                    output_dir: Some(tmp_dir.to_string_lossy().to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(res_ad5x.output_file_name, "Scanner+Case_AD5X.3mf");
        assert_eq!(res_ad5x.filament_count_final, 4);
        assert!(res_ad5x.recentered);
        let ad5x_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res_ad5x.output_path))
            .unwrap();
        let ad5x_cfg: Map<String, Value> =
            serde_json::from_slice(ad5x_entries.get("Metadata/project_settings.config").unwrap())
                .unwrap();
        assert_eq!(
            ad5x_cfg.get("printer_model").and_then(Value::as_str),
            Some("Flashforge AD5X")
        );
        assert_eq!(
            ad5x_cfg.get("single_extruder_multi_material").and_then(Value::as_str),
            Some("1")
        );
        assert_eq!(
            ad5x_cfg.get("nozzle_diameter").and_then(Value::as_array).map(|a| a.len()),
            Some(1)
        );
        assert_eq!(
            ad5x_cfg.get("filament_colour").and_then(Value::as_array).map(|a| a.len()),
            Some(4)
        );
        let ad5x_model =
            QuickXmlPlateExtractor::parse_3dmodel(ad5x_entries.get("3D/3dmodel.model").unwrap())
                .unwrap();
        let ad5x_p1 = ad5x_model.build_items.iter().find(|i| i.object_id == "3").unwrap();
        assert!((ad5x_p1.transform.m[9] - 110.0).abs() < 1.0);

        // 3. Adventurer 5M (1 extrusor, conserva los 2 colores originales, cama 220x220 origen -110..110)
        let res_ad5m = container
            .convert_service
            .convert_file(
                &src,
                &ConversionOptions {
                    target_printer_id: "ad5m".into(),
                    output_dir: Some(tmp_dir.to_string_lossy().to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(res_ad5m.output_file_name, "Scanner+Case_AD5M.3mf");
        assert_eq!(res_ad5m.filament_count_final, 2);
        assert!(res_ad5m
            .warnings
            .iter()
            .any(|w| w.code == "SINGLE_EXTRUDER_MULTICOLOR"));
        let ad5m_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res_ad5m.output_path))
            .unwrap();
        let ad5m_cfg: Map<String, Value> =
            serde_json::from_slice(ad5m_entries.get("Metadata/project_settings.config").unwrap())
                .unwrap();
        assert_eq!(
            ad5m_cfg.get("printer_model").and_then(Value::as_str),
            Some("Flashforge Adventurer 5M")
        );
        assert_eq!(
            ad5m_cfg.get("single_extruder_multi_material").and_then(Value::as_str),
            Some("0")
        );
        assert_eq!(
            ad5m_cfg.get("filament_colour").and_then(Value::as_array).map(|a| a.len()),
            Some(2)
        );
        let ad5m_model =
            QuickXmlPlateExtractor::parse_3dmodel(ad5m_entries.get("3D/3dmodel.model").unwrap())
                .unwrap();
        let ad5m_p1 = ad5m_model.build_items.iter().find(|i| i.object_id == "3").unwrap();
        assert!(ad5m_p1.transform.m[9].abs() < 1.0);
        assert!(ad5m_p1.transform.m[10].abs() < 1.0);

        // 4. Adventurer 5M Pro
        let res_ad5mp = container
            .convert_service
            .convert_file(
                &src,
                &ConversionOptions {
                    target_printer_id: "ad5m_pro".into(),
                    output_dir: Some(tmp_dir.to_string_lossy().to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(res_ad5mp.output_file_name, "Scanner+Case_AD5MPRO.3mf");
        assert_eq!(res_ad5mp.filament_count_final, 2);
        let ad5mp_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res_ad5mp.output_path))
            .unwrap();
        let ad5mp_cfg: Map<String, Value> =
            serde_json::from_slice(ad5mp_entries.get("Metadata/project_settings.config").unwrap())
                .unwrap();
        assert_eq!(
            ad5mp_cfg.get("printer_model").and_then(Value::as_str),
            Some("Flashforge Adventurer 5M Pro")
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_paint_color_decoder_leaves_and_subdivision() {
        use crate::infrastructure::paint_decoder::decode_paint_color;

        let tri = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]];

        assert_eq!(decode_paint_color("4", tri, 3)[0].extruder, 1);
        assert_eq!(decode_paint_color("8", tri, 3)[0].extruder, 2);
        assert_eq!(decode_paint_color("0C", tri, 1)[0].extruder, 3);
        assert_eq!(decode_paint_color("1C", tri, 1)[0].extruder, 4);
        assert_eq!(decode_paint_color("5C", tri, 1)[0].extruder, 8);
        assert_eq!(decode_paint_color("0", tri, 5)[0].extruder, 5);

        // "841": raiz 0x1 (split_sides=1, special_side=0) con hijos inversos 0x4 (ext 1) y 0x8 (ext 2)
        let subs = decode_paint_color("841", tri, 3);
        assert_eq!(subs.len(), 2);
        let exts: Vec<usize> = subs.iter().map(|s| s.extruder).collect();
        assert!(exts.contains(&1));
        assert!(exts.contains(&2));

        let area = |t: [[f64; 3]; 3]| -> f64 {
            let ab = [t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]];
            let ac = [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]];
            let cx = ab[1] * ac[2] - ab[2] * ac[1];
            let cy = ab[2] * ac[0] - ab[0] * ac[2];
            let cz = ab[0] * ac[1] - ab[1] * ac[0];
            0.5 * (cx * cx + cy * cy + cz * cz).sqrt()
        };
        let total_sub_area: f64 = subs.iter().map(|s| area(s.verts)).sum();
        assert!((total_sub_area - area(tri)).abs() < 1e-6);
    }

    #[test]
    fn test_extract_plate_mesh_multicolor_paint_and_extruder_inheritance() {
        use std::io::Write;

        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("ff_bridge_test_paint_inherit");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src = tmp_dir.join("painted.3mf");

        let mut settings = Map::new();
        settings.insert(
            "printable_area".into(),
            json!(["0x0", "256x0", "256x256", "0x256"]),
        );
        settings.insert(
            "filament_colour".into(),
            json!(["#000000", "#FFFFFF", "#EC4899", "#38BDF8"]),
        );
        settings.insert("filament_type".into(), json!(["PLA", "PLA", "PLA", "PLA"]));

        let model_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06">
  <resources>
    <object id="10" type="model">
      <components>
        <component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
        <component p:path="/3D/Objects/object_1.model" objectid="2" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
      </components>
    </object>
  </resources>
  <build>
    <item objectid="10" transform="1 0 0 0 1 0 0 0 1 128 128 0"/>
  </build>
</model>"#;

        let obj_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
  <resources>
    <object id="1" type="model">
      <mesh>
        <vertices>
          <vertex x="0" y="0" z="0"/>
          <vertex x="20" y="0" z="0"/>
          <vertex x="20" y="20" z="0"/>
          <vertex x="0" y="20" z="0"/>
          <vertex x="10" y="10" z="15"/>
        </vertices>
        <triangles>
          <triangle v1="0" v2="1" v3="2" paint_color="4"/>
          <triangle v1="0" v2="2" v3="3" paint_color="8"/>
          <triangle v1="0" v2="1" v3="4" paint_color="1C"/>
          <triangle v1="2" v2="3" v3="4"/>
        </triangles>
      </mesh>
    </object>
    <object id="2" type="model">
      <mesh>
        <vertices>
          <vertex x="50" y="50" z="0"/>
          <vertex x="90" y="50" z="0"/>
          <vertex x="50" y="90" z="0"/>
        </vertices>
        <triangles>
          <triangle v1="0" v2="1" v3="2"/>
        </triangles>
      </mesh>
    </object>
  </resources>
</model>"#;

        let model_settings_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <object id="10">
    <metadata key="name" value="MultiPart"/>
    <metadata key="extruder" value="3"/>
    <part id="1" subtype="normal_part">
      <metadata key="name" value="MainBody"/>
      <metadata key="extruder" value="0"/>
    </part>
    <part id="2" subtype="modifier_part">
      <metadata key="name" value="HiddenModifier"/>
      <metadata key="extruder" value="1"/>
    </part>
  </object>
  <plate>
    <metadata key="plater_id" value="1"/>
    <model_instance>
      <metadata key="object_id" value="10"/>
      <metadata key="instance_id" value="0"/>
    </model_instance>
  </plate>
</config>"#;

        {
            let f = std::fs::File::create(&src).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            w.start_file("3D/3dmodel.model", opts).unwrap();
            w.write_all(model_xml.as_bytes()).unwrap();
            w.start_file("3D/Objects/object_1.model", opts).unwrap();
            w.write_all(obj_xml.as_bytes()).unwrap();
            w.start_file("Metadata/model_settings.config", opts).unwrap();
            w.write_all(model_settings_xml.as_bytes()).unwrap();
            w.start_file("Metadata/project_settings.config", opts).unwrap();
            w.write_all(serde_json::to_string_pretty(&settings).unwrap().as_bytes())
                .unwrap();
            w.finish().unwrap();
        }

        let mesh = container
            .inspect_service
            .extract_plate_mesh(&src, 1, &ConversionOptions::default())
            .unwrap();

        let colors: Vec<&str> = mesh.parts.iter().map(|p| p.color_hex.as_str()).collect();
        assert!(colors.contains(&"#000000"));
        assert!(colors.contains(&"#FFFFFF"));
        assert!(colors.contains(&"#EC4899"));
        assert!(colors.contains(&"#38BDF8"));
        assert!(!mesh.parts.iter().any(|p| p.part_name == "HiddenModifier"));
        // Como modifier_part en x=90 queda fuera, el ancho debe ser solo MainBody (20 mm)
        assert!((mesh.dimensions.width_mm - 20.0).abs() < 0.1);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_extract_plate_mesh_layer_color_changes() {
        use std::io::Write;

        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("ff_bridge_test_layer_colors");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src = tmp_dir.join("layer_colors.3mf");

        let mut settings = Map::new();
        settings.insert(
            "printable_area".into(),
            json!(["0x0", "256x0", "256x256", "0x256"]),
        );
        settings.insert(
            "filament_colour".into(),
            json!(["#111827", "#FFFFFF", "#EC4899"]),
        );
        settings.insert("filament_type".into(), json!(["PLA", "PLA", "PLA"]));

        let model_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
  <resources>
    <object id="1" type="model">
      <mesh>
        <vertices>
          <vertex x="0" y="0" z="0"/>
          <vertex x="10" y="0" z="0"/>
          <vertex x="0" y="0" z="10"/>
          <vertex x="10" y="0" z="10"/>
        </vertices>
        <triangles>
          <triangle v1="0" v2="1" v3="2"/>
          <triangle v1="1" v2="3" v3="2"/>
        </triangles>
      </mesh>
    </object>
  </resources>
  <build>
    <item objectid="1" transform="1 0 0 0 1 0 0 0 1 128 128 0"/>
  </build>
</model>"#;

        let custom_gcode_xml = r##"<?xml version="1.0" encoding="utf-8"?>
<custom_gcodes_per_layer>
  <plate>
    <plate_info id="1"/>
    <layer top_z="5.0" type="2" extruder="3" color="#EC4899"/>
  </plate>
</custom_gcodes_per_layer>"##;

        {
            let f = std::fs::File::create(&src).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            w.start_file("3D/3dmodel.model", opts).unwrap();
            w.write_all(model_xml.as_bytes()).unwrap();
            w.start_file("Metadata/custom_gcode_per_layer.xml", opts).unwrap();
            w.write_all(custom_gcode_xml.as_bytes()).unwrap();
            w.start_file("Metadata/project_settings.config", opts).unwrap();
            w.write_all(serde_json::to_string_pretty(&settings).unwrap().as_bytes())
                .unwrap();
            w.finish().unwrap();
        }

        let mesh = container
            .inspect_service
            .extract_plate_mesh(&src, 1, &ConversionOptions::default())
            .unwrap();

        assert_eq!(mesh.parts.len(), 2);
        let base_part = mesh.parts.iter().find(|p| p.color_hex == "#111827").unwrap();
        let top_part = mesh.parts.iter().find(|p| p.color_hex == "#EC4899").unwrap();

        let base_max_y = base_part
            .positions
            .chunks_exact(3)
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        let top_min_y = top_part
            .positions
            .chunks_exact(3)
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);

        assert!((base_max_y - 5.0).abs() < 0.01);
        assert!((top_min_y - 5.0).abs() < 0.01);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_orcaslicer_compat_ensure_vertical_shell_and_g92_e0() {
        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("ff_bridge_test_orca_compat");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        let model_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06">
  <metadata name="Application">BambuStudio-02.06.00.51</metadata>
  <resources>
    <object id="2" type="model">
      <components>
        <component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
      </components>
    </object>
  </resources>
  <build><item objectid="2" transform="1 0 0 0 1 0 0 0 1 128 128 0"/></build>
</model>"#;

        // Caso 1: ensure_vertical_shell_thickness = "enabled" -> "ensure_all" en Creator 5 y AD5X
        let src_enabled = tmp_dir.join("enabled.3mf");
        let mut settings_en = Map::new();
        settings_en.insert(
            "printable_area".into(),
            json!(["0x0", "256x0", "256x256", "0x256"]),
        );
        settings_en.insert("ensure_vertical_shell_thickness".into(), json!("enabled"));
        settings_en.insert("filament_colour".into(), json!(["#000000"]));
        settings_en.insert("filament_type".into(), json!(["PLA"]));
        build_synthetic_3mf(&src_enabled, settings_en, model_xml);

        for printer in ["creator5", "ad5x"] {
            let res = container
                .convert_service
                .convert_file(
                    &src_enabled,
                    &ConversionOptions {
                        target_printer_id: printer.to_string(),
                        output_dir: Some(tmp_dir.to_string_lossy().to_string()),
                        ..Default::default()
                    },
                )
                .unwrap();
            let entries = ZipThreeMfArchiveStore
                .read_archive(Path::new(&res.output_path))
                .unwrap();
            let cfg: Map<String, Value> =
                serde_json::from_slice(entries.get("Metadata/project_settings.config").unwrap())
                    .unwrap();
            assert_eq!(
                cfg.get("ensure_vertical_shell_thickness").and_then(Value::as_str),
                Some("ensure_all")
            );
            assert_eq!(cfg.get("version").and_then(Value::as_str), Some("2.3.0"));
            let before_layer = cfg
                .get("before_layer_change_gcode")
                .and_then(Value::as_str)
                .unwrap_or("");
            assert!(before_layer.contains("G92 E0"));
            if printer == "creator5" {
                assert_eq!(
                    cfg.get("filament_settings_id").and_then(Value::as_array),
                    Some(&vec![json!("Generic PLA @FF C5"); 4])
                );
                assert_eq!(
                    cfg.get("filament_diameter").and_then(Value::as_array),
                    Some(&vec![json!("1.75"); 4])
                );
            }

            let machine_diffs = cfg
                .get("different_settings_to_system")
                .and_then(Value::as_array)
                .and_then(|arr| arr.last())
                .and_then(Value::as_str)
                .unwrap_or("");
            for required_key in [
                "before_layer_change_gcode",
                "machine_max_acceleration_extruding",
                "machine_max_acceleration_travel",
                "machine_max_acceleration_x",
                "machine_max_acceleration_y",
                "printable_area",
                "printable_height",
            ] {
                assert!(
                    machine_diffs.split(';').any(|k| k == required_key),
                    "Falta {required_key} en different_settings_to_system de máquina para {printer}"
                );
            }

            assert!(matches!(cfg.get("nozzle_type"), Some(Value::String(_))));
            assert!(matches!(cfg.get("nozzle_volume"), Some(Value::String(_))));
            assert!(matches!(cfg.get("post_process"), Some(Value::Array(_))));
            for leaked_key in [
                "is_custom_defined",
                "z_lift_type",
                "host_type",
                "printhost_authorization_type",
                "printhost_ssl_ignore_revoke",
                "bed_type",
                "filament_id",
            ] {
                assert!(
                    !cfg.contains_key(leaked_key),
                    "Clave filtrada {leaked_key} no debe existir en {printer}"
                );
            }
            if let Some(peid) = cfg.get("printer_extruder_id").and_then(Value::as_array) {
                assert_eq!(peid.len(), 1);
            }
        }

        // Caso 2: ensure_vertical_shell_thickness = "disabled" -> "none"
        let src_disabled = tmp_dir.join("disabled.3mf");
        let mut settings_dis = Map::new();
        settings_dis.insert(
            "printable_area".into(),
            json!(["0x0", "256x0", "256x256", "0x256"]),
        );
        settings_dis.insert("ensure_vertical_shell_thickness".into(), json!("disabled"));
        settings_dis.insert("filament_colour".into(), json!(["#FFFFFF"]));
        settings_dis.insert("filament_type".into(), json!(["PLA"]));
        build_synthetic_3mf(&src_disabled, settings_dis, model_xml);

        let res_dis = container
            .convert_service
            .convert_file(
                &src_disabled,
                &ConversionOptions {
                    target_printer_id: "creator5".to_string(),
                    output_dir: Some(tmp_dir.to_string_lossy().to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
        let entries_dis = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res_dis.output_path))
            .unwrap();
        let cfg_dis: Map<String, Value> =
            serde_json::from_slice(entries_dis.get("Metadata/project_settings.config").unwrap())
                .unwrap();
        assert_eq!(
            cfg_dis
                .get("ensure_vertical_shell_thickness")
                .and_then(Value::as_str),
            Some("none")
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_per_plate_bbox_recentering_preserves_relative_positions() {
        use std::io::Write;

        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("ff_bridge_test_per_plate_bbox");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src = tmp_dir.join("offcenter_multiplate.3mf");

        let mut entries = BTreeMap::new();
        // Placa 1: dos cubos descentrados hacia la esquina superior derecha
        // obj 3 centrado en (180, 170) con half=(10, 10) -> [170..190, 160..180]
        // obj 5 centrado en (220, 210) con half=(10, 10) -> [210..230, 200..220]
        // BBox total de Placa 1: [170..230] x [160..220] -> centro exacto = (200, 190)
        // Vector relativo obj 5 - obj 3 = (40, 40)
        // Placa 2 (col=1, row=0 en Bambu 256*1.2 = 307.2 -> centro cama = 435.2, 128):
        // obj 7 descentrado en (475.2, 168) -> BBox centro = (475.2, 168)
        entries.insert(
            "3D/3dmodel.model".to_string(),
            br#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06">
  <metadata name="Application">BambuStudio-02.06.00.51</metadata>
  <resources>
    <object id="3" type="model">
      <components><component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/></components>
    </object>
    <object id="5" type="model">
      <components><component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/></components>
    </object>
    <object id="7" type="model">
      <components><component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/></components>
    </object>
  </resources>
  <build>
    <item objectid="3" transform="1 0 0 0 1 0 0 0 1 180 170 5"/>
    <item objectid="5" transform="1 0 0 0 1 0 0 0 1 220 210 5"/>
    <item objectid="7" transform="1 0 0 0 1 0 0 0 1 475.2 168 5"/>
  </build>
</model>"#
                .to_vec(),
        );
        entries.insert(
            "3D/Objects/object_1.model".to_string(),
            make_box_object_model("1", 10.0, 10.0, 10.0),
        );
        entries.insert(
            "Metadata/model_settings.config".to_string(),
            br#"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <object id="3"><metadata key="name" value="ObjA"/><metadata key="extruder" value="1"/></object>
  <object id="5"><metadata key="name" value="ObjB"/><metadata key="extruder" value="1"/></object>
  <object id="7"><metadata key="name" value="ObjC"/><metadata key="extruder" value="1"/></object>
  <plate>
    <metadata key="plater_id" value="1"/>
    <model_instance><metadata key="object_id" value="3"/><metadata key="instance_id" value="0"/></model_instance>
    <model_instance><metadata key="object_id" value="5"/><metadata key="instance_id" value="0"/></model_instance>
  </plate>
  <plate>
    <metadata key="plater_id" value="2"/>
    <model_instance><metadata key="object_id" value="7"/><metadata key="instance_id" value="0"/></model_instance>
  </plate>
</config>"#
                .to_vec(),
        );
        let mut settings = Map::new();
        settings.insert(
            "printable_area".into(),
            json!(["0x0", "256x0", "256x256", "0x256"]),
        );
        settings.insert("filament_colour".into(), json!(["#000000"]));
        settings.insert("filament_type".into(), json!(["PLA"]));
        entries.insert(
            "Metadata/project_settings.config".to_string(),
            serde_json::to_vec_pretty(&settings).unwrap(),
        );

        {
            let f = std::fs::File::create(&src).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            for (name, data) in &entries {
                w.start_file(name, opts).unwrap();
                w.write_all(data).unwrap();
            }
            w.finish().unwrap();
        }

        // 1. Creator 5 (256x256, spacing 307.2)
        let res_c5 = container
            .convert_service
            .convert_file(
                &src,
                &ConversionOptions {
                    target_printer_id: "creator5".into(),
                    recenter_if_different_bed: true,
                    output_dir: Some(tmp_dir.to_string_lossy().to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(res_c5.recentered);
        let c5_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res_c5.output_path))
            .unwrap();
        let c5_model =
            QuickXmlPlateExtractor::parse_3dmodel(c5_entries.get("3D/3dmodel.model").unwrap())
                .unwrap();
        let c5_ms = QuickXmlPlateExtractor::parse_model_settings(
            c5_entries.get("Metadata/model_settings.config").unwrap(),
        )
        .unwrap();
        let c5_cache = QuickXmlPlateExtractor::load_object_files_cache(&c5_entries).unwrap();

        let (p1_min, p1_max) = QuickXmlPlateExtractor::compute_plate_world_bounds(
            &c5_model,
            Some(&c5_ms),
            &c5_cache,
            &c5_ms.plates[0].instances,
        )
        .unwrap();
        assert!(((p1_min[0] + p1_max[0]) / 2.0 - 128.0).abs() < 0.01);
        assert!(((p1_min[1] + p1_max[1]) / 2.0 - 128.0).abs() < 0.01);

        let obj_a = c5_model.build_items.iter().find(|i| i.object_id == "3").unwrap();
        let obj_b = c5_model.build_items.iter().find(|i| i.object_id == "5").unwrap();
        assert!((obj_b.transform.m[9] - obj_a.transform.m[9] - 40.0).abs() < 0.01);
        assert!((obj_b.transform.m[10] - obj_a.transform.m[10] - 40.0).abs() < 0.01);

        let (p2_min, p2_max) = QuickXmlPlateExtractor::compute_plate_world_bounds(
            &c5_model,
            Some(&c5_ms),
            &c5_cache,
            &c5_ms.plates[1].instances,
        )
        .unwrap();
        assert!(((p2_min[0] + p2_max[0]) / 2.0 - (128.0 + 307.2)).abs() < 0.01);
        assert!(((p2_min[1] + p2_max[1]) / 2.0 - 128.0).abs() < 0.01);

        // 2. AD5X (220x220, spacing 264.0)
        let res_ad5x = container
            .convert_service
            .convert_file(
                &src,
                &ConversionOptions {
                    target_printer_id: "ad5x".into(),
                    recenter_if_different_bed: true,
                    output_dir: Some(tmp_dir.to_string_lossy().to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
        let ad5x_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res_ad5x.output_path))
            .unwrap();
        let ad5x_model =
            QuickXmlPlateExtractor::parse_3dmodel(ad5x_entries.get("3D/3dmodel.model").unwrap())
                .unwrap();
        let ad5x_ms = QuickXmlPlateExtractor::parse_model_settings(
            ad5x_entries.get("Metadata/model_settings.config").unwrap(),
        )
        .unwrap();
        let ad5x_cache = QuickXmlPlateExtractor::load_object_files_cache(&ad5x_entries).unwrap();

        let (ap1_min, ap1_max) = QuickXmlPlateExtractor::compute_plate_world_bounds(
            &ad5x_model,
            Some(&ad5x_ms),
            &ad5x_cache,
            &ad5x_ms.plates[0].instances,
        )
        .unwrap();
        assert!(((ap1_min[0] + ap1_max[0]) / 2.0 - 110.0).abs() < 0.01);
        assert!(((ap1_min[1] + ap1_max[1]) / 2.0 - 110.0).abs() < 0.01);

        let (ap2_min, ap2_max) = QuickXmlPlateExtractor::compute_plate_world_bounds(
            &ad5x_model,
            Some(&ad5x_ms),
            &ad5x_cache,
            &ad5x_ms.plates[1].instances,
        )
        .unwrap();
        assert!(((ap2_min[0] + ap2_max[0]) / 2.0 - (110.0 + 264.0)).abs() < 0.01);
        assert!(((ap2_min[1] + ap2_max[1]) / 2.0 - 110.0).abs() < 0.01);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_matrix_mul_matches_sequential_apply() {
        use crate::infrastructure::xml_parser::Matrix3mf;

        let a = Matrix3mf {
            m: [0.0, -1.2, 0.3, 0.8, 0.1, -0.5, 0.2, 0.7, 1.1, 15.5, -22.25, 9.0],
        };
        let b = Matrix3mf {
            m: [-1.0, 0.4, 0.1, 0.2, 1.5, -0.3, 0.6, -0.2, 0.9, -4.0, 12.75, 3.5],
        };
        let ab = a.mul(&b);

        for p in [
            [0.0, 0.0, 0.0],
            [1.0, -2.5, 7.25],
            [-18.4, 42.1, -0.33],
        ] {
            let direct = ab.apply(p);
            let seq = a.apply(b.apply(p));
            for axis in 0..3 {
                assert!(
                    (direct[axis] - seq[axis]).abs() < 1e-9,
                    "axis {axis} mismatch: {} vs {}",
                    direct[axis],
                    seq[axis]
                );
            }
        }
    }

    #[test]
    fn test_binary_ipc_mesh_encoding_roundtrip() {
        use crate::domain::models::{MeshPartData, PlateDimensions, PlateMeshPayload};

        let payload = PlateMeshPayload {
            plate_id: 3,
            dimensions: PlateDimensions {
                width_mm: 88.5,
                depth_mm: 64.0,
                height_mm: 32.5,
                margin_x_mm: 20.0,
                margin_y_mm: 30.0,
                fits_bed: true,
            },
            bed_size: [256.0, 256.0, 256.0],
            is_simplified: true,
            original_triangle_count: 350_000,
            rendered_triangle_count: 2,
            parts: vec![
                MeshPartData {
                    part_name: "Body".to_string(),
                    color_hex: "#112233".to_string(),
                    extruder_index: 1,
                    positions: vec![0.0, 1.5, -2.25, 3.0, 4.0, 5.0, -1.0, 2.0, 3.0],
                    indices: vec![0, 1, 2],
                },
                MeshPartData {
                    part_name: "TrimXYZ".to_string(),
                    color_hex: "#AABBCC".to_string(),
                    extruder_index: 2,
                    positions: vec![10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0],
                    indices: vec![2, 1, 0],
                },
            ],
        };

        let bytes = payload.encode_binary_ipc().unwrap();
        assert_eq!(&bytes[0..4], b"FFM1");
        let header_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let header: Value = serde_json::from_slice(&bytes[8..8 + header_len]).unwrap();
        assert_eq!(header["plateId"].as_u64(), Some(3));
        assert_eq!(header["isSimplified"].as_bool(), Some(true));
        assert_eq!(header["originalTriangleCount"].as_u64(), Some(350_000));
        assert_eq!(header["renderedTriangleCount"].as_u64(), Some(2));

        let pad_len = (4 - ((8 + header_len) % 4)) % 4;
        let mut offset = 8 + header_len + pad_len;
        assert_eq!(offset % 4, 0);

        for part in &payload.parts {
            for &expected_f in &part.positions {
                let got = f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
                assert!((got - expected_f).abs() < 1e-6);
                offset += 4;
            }
            for &expected_i in &part.indices {
                let got = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
                assert_eq!(got, expected_i);
                offset += 4;
            }
        }
        assert_eq!(offset, bytes.len());
    }

    #[test]
    fn test_high_poly_plate_preview_simplifies_cleanly() {
        use std::fmt::Write as _;

        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("ff_bridge_high_poly_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src = tmp_dir.join("DenseSculpt.3mf");

        let n = 360usize; // 360 * 360 * 2 = 259,200 triangles (> 250,000 threshold)
        let mut obj_xml = String::with_capacity(28 * 1024 * 1024);
        obj_xml.push_str(
            r#"<?xml version="1.0" encoding="UTF-8"?><model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" type="model"><mesh><vertices>"#,
        );
        for iy in 0..=n {
            for ix in 0..=n {
                let x = -40.0 + (ix as f64 / n as f64) * 80.0;
                let y = -40.0 + (iy as f64 / n as f64) * 80.0;
                let z = 2.5 + 2.5 * ((ix as f64 * 0.08).sin() * (iy as f64 * 0.08).cos());
                let _ = write!(obj_xml, r#"<vertex x="{x:.3}" y="{y:.3}" z="{z:.3}"/>"#);
            }
        }
        obj_xml.push_str("</vertices><triangles>");
        let stride = n + 1;
        for iy in 0..n {
            for ix in 0..n {
                let a = iy * stride + ix;
                let b = a + 1;
                let c = a + stride;
                let d = c + 1;
                if iy >= n / 2 {
                    let _ = write!(
                        obj_xml,
                        r#"<triangle v1="{a}" v2="{b}" v3="{d}" paint_color="8"/><triangle v1="{a}" v2="{d}" v3="{c}" paint_color="8"/>"#
                    );
                } else {
                    let _ = write!(
                        obj_xml,
                        r#"<triangle v1="{a}" v2="{b}" v3="{d}"/><triangle v1="{a}" v2="{d}" v3="{c}"/>"#
                    );
                }
            }
        }
        obj_xml.push_str("</triangles></mesh></object></resources><build/></model>");

        let mut entries = BTreeMap::new();
        entries.insert("3D/Objects/object_1.model".to_string(), obj_xml.into_bytes());
        entries.insert(
            "3D/3dmodel.model".to_string(),
            br#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06">
  <metadata name="Application">BambuStudio-02.06.00.51</metadata>
  <resources>
    <object id="2" type="model">
      <components>
        <component p:path="/3D/Objects/object_1.model" objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
      </components>
    </object>
  </resources>
  <build><item objectid="2" transform="1 0 0 0 1 0 0 0 1 128 128 0"/></build>
</model>"#
                .to_vec(),
        );
        entries.insert(
            "Metadata/model_settings.config".to_string(),
            br#"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <object id="2"><metadata key="name" value="DenseSculpt"/><metadata key="extruder" value="1"/></object>
  <plate>
    <metadata key="plater_id" value="1"/>
    <model_instance><metadata key="object_id" value="2"/><metadata key="instance_id" value="0"/></model_instance>
  </plate>
</config>"#
                .to_vec(),
        );
        let mut settings = Map::new();
        settings.insert("printable_area".into(), json!(["0x0", "256x0", "256x256", "0x256"]));
        settings.insert("filament_colour".into(), json!(["#111111", "#FF5500"]));
        settings.insert("filament_type".into(), json!(["PLA", "PLA"]));
        entries.insert(
            "Metadata/project_settings.config".to_string(),
            serde_json::to_vec_pretty(&settings).unwrap(),
        );

        ZipThreeMfArchiveStore.write_archive(&src, &entries).unwrap();

        let inspected = container
            .inspect_service
            .inspect_file(&src, &ConversionOptions::default())
            .unwrap();
        assert_eq!(inspected.plates.len(), 1);
        assert!((inspected.plates[0].dimensions.width_mm - 80.0).abs() < 0.2);
        assert!((inspected.plates[0].dimensions.depth_mm - 80.0).abs() < 0.2);

        let mesh = container
            .inspect_service
            .extract_plate_mesh(&src, 1, &ConversionOptions::default())
            .unwrap();
        assert!(mesh.is_simplified);
        assert_eq!(mesh.original_triangle_count, 259_200);
        assert!(
            mesh.rendered_triangle_count > 10_000
                && mesh.rendered_triangle_count < mesh.original_triangle_count,
            "Unexpected rendered count: {}",
            mesh.rendered_triangle_count
        );
        assert!(mesh.parts.iter().any(|p| p.color_hex == "#111111"));
        assert!(mesh.parts.iter().any(|p| p.color_hex == "#FF5500"));

        let converted = container
            .convert_service
            .convert_file(
                &src,
                &ConversionOptions {
                    output_dir: Some(tmp_dir.to_string_lossy().to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
        let out_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&converted.output_path))
            .unwrap();
        assert_eq!(
            entries.get("3D/Objects/object_1.model"),
            out_entries.get("3D/Objects/object_1.model")
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_convert_selected_plates_prunes_unused_objects_and_recenters() {
        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("ff_bridge_plate_filter_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src = tmp_dir.join("Scanner+Case.3mf");
        build_bambu_multiplate_fixture(&src);

        let opts = ConversionOptions {
            target_printer_id: "creator5".into(),
            selected_plate_ids: Some(vec![2]),
            output_dir: Some(tmp_dir.to_string_lossy().to_string()),
            ..Default::default()
        };
        let res = container.convert_service.convert_file(&src, &opts).unwrap();
        assert_eq!(res.exported_plate_count, 1);
        assert_eq!(res.output_paths.len(), 1);

        let out_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res.output_path))
            .unwrap();

        // Solo se conserva object_2.model (Placa 2) y se podan 1, 3 y 4
        assert!(!out_entries.contains_key("3D/Objects/object_1.model"));
        assert!(out_entries.contains_key("3D/Objects/object_2.model"));
        assert!(!out_entries.contains_key("3D/Objects/object_3.model"));
        assert!(!out_entries.contains_key("3D/Objects/object_4.model"));

        let parsed_model =
            QuickXmlPlateExtractor::parse_3dmodel(out_entries.get("3D/3dmodel.model").unwrap())
                .unwrap();
        assert_eq!(parsed_model.build_items.len(), 1);
        let item = &parsed_model.build_items[0];
        assert_eq!(item.object_id, "5");
        // Centrada en la cama principal (128, 128) de Creator 5
        assert!((item.transform.m[9] - 128.0).abs() < 0.05);
        assert!((item.transform.m[10] - 128.0).abs() < 0.05);

        let ms = QuickXmlPlateExtractor::parse_model_settings(
            out_entries.get("Metadata/model_settings.config").unwrap(),
        )
        .unwrap();
        assert_eq!(ms.plates.len(), 1);
        assert_eq!(ms.plates[0].plater_id, 1);
        assert!(ms.objects.contains_key("5"));
        assert!(!ms.objects.contains_key("3"));

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_convert_split_by_plate_outputs_independent_3mfs() {
        use crate::domain::models::PlateExportMode;

        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("ff_bridge_plate_split_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src = tmp_dir.join("Scanner+Case.3mf");
        build_bambu_multiplate_fixture(&src);

        let opts = ConversionOptions {
            target_printer_id: "creator5".into(),
            selected_plate_ids: Some(vec![1, 3]),
            plate_export_mode: PlateExportMode::SplitByPlate,
            output_dir: Some(tmp_dir.to_string_lossy().to_string()),
            ..Default::default()
        };
        let res = container.convert_service.convert_file(&src, &opts).unwrap();
        assert_eq!(res.exported_plate_count, 2);
        assert_eq!(res.output_paths.len(), 2);
        assert!(res.output_paths[0].ends_with("Scanner+Case_P1_CREATOR5.3mf"));
        assert!(res.output_paths[1].ends_with("Scanner+Case_P3_CREATOR5.3mf"));

        let p1_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res.output_paths[0]))
            .unwrap();
        assert!(p1_entries.contains_key("3D/Objects/object_1.model"));
        assert!(!p1_entries.contains_key("3D/Objects/object_2.model"));
        assert!(!p1_entries.contains_key("3D/Objects/object_3.model"));

        let p3_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res.output_paths[1]))
            .unwrap();
        assert!(!p3_entries.contains_key("3D/Objects/object_1.model"));
        assert!(p3_entries.contains_key("3D/Objects/object_3.model"));
        assert!(p3_entries.contains_key("3D/Objects/object_4.model"));
        let p3_model =
            QuickXmlPlateExtractor::parse_3dmodel(p3_entries.get("3D/3dmodel.model").unwrap())
                .unwrap();
        assert_eq!(p3_model.build_items.len(), 2);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_designer_overrides_applied_and_recorded_in_diffs() {
        use crate::domain::models::DesignerOverrides;

        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("ff_bridge_overrides_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src = tmp_dir.join("Scanner+Case.3mf");
        build_bambu_multiplate_fixture(&src);

        let opts = ConversionOptions {
            target_printer_id: "creator5".into(),
            output_dir: Some(tmp_dir.to_string_lossy().to_string()),
            designer_overrides: Some(DesignerOverrides {
                layer_height: Some("0.12".to_string()),
                wall_loops: Some("4".to_string()),
                sparse_infill_density: Some("25".to_string()),
                sparse_infill_pattern: Some("gyroid".to_string()),
                enable_support: Some(false),
                support_type: Some("normal(auto)".to_string()),
                brim_type: Some("outer_only".to_string()),
            }),
            ..Default::default()
        };
        let res = container.convert_service.convert_file(&src, &opts).unwrap();
        let out_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res.output_path))
            .unwrap();

        let cfg: Map<String, Value> =
            serde_json::from_slice(out_entries.get("Metadata/project_settings.config").unwrap())
                .unwrap();
        assert_eq!(cfg.get("layer_height").and_then(Value::as_str), Some("0.12"));
        assert_eq!(cfg.get("wall_loops").and_then(Value::as_str), Some("4"));
        assert_eq!(
            cfg.get("sparse_infill_density").and_then(Value::as_str),
            Some("25%")
        );
        assert_eq!(
            cfg.get("sparse_infill_pattern").and_then(Value::as_str),
            Some("gyroid")
        );
        assert_eq!(cfg.get("enable_support").and_then(Value::as_str), Some("0"));
        assert_eq!(
            cfg.get("support_type").and_then(Value::as_str),
            Some("normal(auto)")
        );
        assert_eq!(
            cfg.get("brim_type").and_then(Value::as_str),
            Some("outer_only")
        );

        let proc_diffs = cfg
            .get("different_settings_to_system")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .unwrap_or("");
        for expected in [
            "layer_height",
            "wall_loops",
            "sparse_infill_density",
            "sparse_infill_pattern",
            "enable_support",
            "brim_type",
        ] {
            assert!(
                proc_diffs.contains(expected),
                "Missing {expected} in process_diffs: {proc_diffs}"
            );
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_convert_preserves_designer_speeds_and_accelerations_across_all_printers() {
        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("ff_bridge_speeds_all_printers_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src = tmp_dir.join("SpeedTest_MakerWorld.3mf");

        let mut entries = BTreeMap::new();
        entries.insert(
            "3D/3dmodel.model".to_string(),
            br#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
  <metadata name="Application">BambuStudio-02.04.00.70</metadata>
  <resources>
    <object id="1" type="model">
      <mesh>
        <vertices>
          <vertex x="0" y="0" z="0"/><vertex x="20" y="0" z="0"/>
          <vertex x="0" y="20" z="0"/><vertex x="0" y="0" z="20"/>
        </vertices>
        <triangles>
          <triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/>
          <triangle v1="1" v2="2" v3="3"/><triangle v1="2" v2="0" v3="3"/>
        </triangles>
      </mesh>
    </object>
  </resources>
  <build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 128 128 0"/></build>
</model>"#
                .to_vec(),
        );
        entries.insert(
            "Metadata/model_settings.config".to_string(),
            br#"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <object id="1"><metadata key="name" value="SpeedTest"/><metadata key="extruder" value="1"/></object>
  <plate>
    <metadata key="plater_id" value="1"/>
    <model_instance><metadata key="object_id" value="1"/><metadata key="instance_id" value="0"/></model_instance>
  </plate>
</config>"#
                .to_vec(),
        );

        let settings = json!({
            "printable_area": ["0x0", "256x0", "256x256", "0x256"],
            "filament_colour": ["#FF5500"],
            "filament_type": ["PLA"],
            "filament_settings_id": ["Bambu PLA Basic @BBL A1"],
            "layer_height": "0.2",
            "outer_wall_speed": ["80"],
            "inner_wall_speed": ["150"],
            "sparse_infill_speed": ["180"],
            "internal_solid_infill_speed": ["140"],
            "top_surface_speed": ["90"],
            "initial_layer_speed": ["30"],
            "initial_layer_infill_speed": ["60"],
            "bridge_speed": ["35"],
            "gap_infill_speed": ["120"],
            "overhang_1_4_speed": ["55"],
            "overhang_2_4_speed": ["35"],
            "overhang_3_4_speed": ["20"],
            "overhang_4_4_speed": ["10"],
            "support_speed": ["110"],
            "support_interface_speed": ["65"],
            "ironing_speed": 60,
            "small_perimeter_speed": ["50%"],
            "travel_speed": ["750"],
            "default_acceleration": ["25000"],
            "outer_wall_acceleration": ["4000"],
            "inner_wall_acceleration": ["0"],
            "different_settings_to_system": [
                "outer_wall_speed;inner_wall_speed;sparse_infill_speed;internal_solid_infill_speed;top_surface_speed;initial_layer_speed;initial_layer_infill_speed;bridge_speed;gap_infill_speed;overhang_1_4_speed;overhang_2_4_speed;overhang_3_4_speed;overhang_4_4_speed;support_speed;support_interface_speed;ironing_speed;small_perimeter_speed;travel_speed;default_acceleration;outer_wall_acceleration",
                ""
            ]
        });
        entries.insert(
            "Metadata/project_settings.config".to_string(),
            serde_json::to_vec_pretty(&settings).unwrap(),
        );
        ZipThreeMfArchiveStore.write_archive(&src, &entries).unwrap();

        let cases = [
            ("creator5", "25000", "10000"),
            ("creator5_pro", "25000", "10000"),
            ("ad5x", "20000", "5000"),
            ("ad5m", "20000", "5000"),
            ("ad5m_pro", "20000", "5000"),
        ];

        let expected_preserved = [
            ("outer_wall_speed", "80"),
            ("inner_wall_speed", "150"),
            ("sparse_infill_speed", "180"),
            ("internal_solid_infill_speed", "140"),
            ("top_surface_speed", "90"),
            ("initial_layer_speed", "30"),
            ("initial_layer_infill_speed", "60"),
            ("bridge_speed", "35"),
            ("gap_infill_speed", "120"),
            ("overhang_1_4_speed", "55"),
            ("overhang_2_4_speed", "35"),
            ("overhang_3_4_speed", "20"),
            ("overhang_4_4_speed", "10"),
            ("support_speed", "110"),
            ("support_interface_speed", "65"),
            ("ironing_speed", "60"),
            ("small_perimeter_speed", "50%"),
            ("travel_speed", "600"),
            ("outer_wall_acceleration", "4000"),
        ];

        for (printer_id, expected_default_accel, expected_inner_wall_accel) in cases {
            let opts = ConversionOptions {
                target_printer_id: printer_id.to_string(),
                nozzle_diameter: "0.4".to_string(),
                output_dir: Some(tmp_dir.to_string_lossy().to_string()),
                ..Default::default()
            };
            let res = container.convert_service.convert_file(&src, &opts).unwrap();
            let out_entries = ZipThreeMfArchiveStore
                .read_archive(Path::new(&res.output_path))
                .unwrap();
            let cfg: Map<String, Value> = serde_json::from_slice(
                out_entries.get("Metadata/project_settings.config").unwrap(),
            )
            .unwrap();

            let proc_diffs: std::collections::HashSet<&str> = cfg
                .get("different_settings_to_system")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(Value::as_str)
                .unwrap_or("")
                .split(';')
                .filter(|s| !s.is_empty())
                .collect();

            for (key, expected_val) in expected_preserved {
                assert_eq!(
                    cfg.get(key).and_then(Value::as_str),
                    Some(expected_val),
                    "[{printer_id}] {key} mismatch"
                );
                if key != "overhang_3_4_speed"
                    && key != "overhang_4_4_speed"
                    && !(key == "small_perimeter_speed"
                        && matches!(printer_id, "ad5m" | "ad5m_pro"))
                {
                    assert!(
                        proc_diffs.contains(key),
                        "[{printer_id}] Missing {key} in different_settings_to_system[0]: {proc_diffs:?}"
                    );
                }
            }

            assert_eq!(
                cfg.get("default_acceleration").and_then(Value::as_str),
                Some(expected_default_accel),
                "[{printer_id}] default_acceleration mismatch"
            );
            assert!(
                proc_diffs.contains("default_acceleration"),
                "[{printer_id}] Missing default_acceleration in different_settings_to_system[0]: {proc_diffs:?}"
            );

            assert_eq!(
                cfg.get("inner_wall_acceleration").and_then(Value::as_str),
                Some(expected_inner_wall_accel),
                "[{printer_id}] inner_wall_acceleration should keep tuned base value when source is unmodified 0"
            );
            assert!(
                !proc_diffs.contains("inner_wall_acceleration"),
                "[{printer_id}] inner_wall_acceleration should not be marked as diff"
            );
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_convert_applies_filament_color_and_material_overrides() {
        use crate::domain::models::FilamentOverride;

        let container = AppContainer::build().unwrap();
        let tmp_dir = std::env::temp_dir().join("ff_bridge_filament_overrides_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src = tmp_dir.join("MultiMatOverride.3mf");

        let mut entries = BTreeMap::new();
        entries.insert(
            "3D/3dmodel.model".to_string(),
            br#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
  <metadata name="Application">BambuStudio-02.04.00.70</metadata>
  <resources>
    <object id="1" type="model">
      <mesh>
        <vertices>
          <vertex x="0" y="0" z="0"/><vertex x="20" y="0" z="0"/>
          <vertex x="0" y="20" z="0"/><vertex x="0" y="0" z="20"/>
        </vertices>
        <triangles>
          <triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/>
          <triangle v1="1" v2="2" v3="3"/><triangle v1="2" v2="0" v3="3"/>
        </triangles>
      </mesh>
    </object>
  </resources>
  <build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 128 128 0"/></build>
</model>"#
                .to_vec(),
        );
        entries.insert(
            "Metadata/model_settings.config".to_string(),
            br#"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <object id="1"><metadata key="name" value="MultiMat"/><metadata key="extruder" value="1"/></object>
  <plate>
    <metadata key="plater_id" value="1"/>
    <model_instance><metadata key="object_id" value="1"/><metadata key="instance_id" value="0"/></model_instance>
  </plate>
</config>"#
                .to_vec(),
        );

        let settings = json!({
            "printable_area": ["0x0", "256x0", "256x256", "0x256"],
            "filament_colour": ["#FF0000", "#00FF00"],
            "filament_type": ["PLA", "PLA"],
            "filament_settings_id": ["Bambu PLA Basic @BBL A1", "Bambu PLA Basic @BBL A1"],
            "nozzle_temperature": ["215", "215"],
            "textured_plate_temp": ["60", "60"]
        });
        entries.insert(
            "Metadata/project_settings.config".to_string(),
            serde_json::to_vec_pretty(&settings).unwrap(),
        );
        ZipThreeMfArchiveStore.write_archive(&src, &entries).unwrap();

        let opts = ConversionOptions {
            target_printer_id: "creator5".to_string(),
            nozzle_diameter: "0.4".to_string(),
            output_dir: Some(tmp_dir.to_string_lossy().to_string()),
            filament_overrides: Some(vec![
                FilamentOverride {
                    index: 1,
                    color: Some("00aaff".to_string()),
                    material: None,
                },
                FilamentOverride {
                    index: 2,
                    color: None,
                    material: Some("PETG".to_string()),
                },
            ]),
            ..Default::default()
        };

        let res = container.convert_service.convert_file(&src, &opts).unwrap();
        let out_entries = ZipThreeMfArchiveStore
            .read_archive(Path::new(&res.output_path))
            .unwrap();
        let cfg: Map<String, Value> =
            serde_json::from_slice(out_entries.get("Metadata/project_settings.config").unwrap())
                .unwrap();

        let colors: Vec<&str> = cfg
            .get("filament_colour")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let multi_colors: Vec<&str> = cfg
            .get("filament_multi_colour")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(colors[0], "#00AAFF");
        assert_eq!(colors[1], "#00FF00");
        assert_eq!(multi_colors[0], "#00AAFF");
        assert_eq!(multi_colors[1], "#00FF00");

        let types: Vec<&str> = cfg
            .get("filament_type")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let ids: Vec<&str> = cfg
            .get("filament_settings_id")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(types[0], "PLA");
        assert_eq!(types[1], "PETG");
        assert!(
            ids[1].to_ascii_uppercase().contains("PETG"),
            "Slot 2 should resolve to a PETG profile, got: {}",
            ids[1]
        );

        let nozzle_temps: Vec<&str> = cfg
            .get("nozzle_temperature")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(
            nozzle_temps[0], "215",
            "Slot 1 should keep designer PLA temp 215"
        );
        let slot2_temp: f64 = nozzle_temps[1].parse().unwrap();
        assert!(
            slot2_temp >= 230.0,
            "Slot 2 should use official PETG nozzle temp (>=230), got {slot2_temp}"
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_all_supported_materials_resolve_accurately_for_all_printers() {
        use crate::domain::ports::ProfileRepository;

        let container = AppContainer::build().unwrap();
        let catalog = container.repo.catalog();
        assert_eq!(catalog.printers.len(), 5);

        for printer in &catalog.printers {
            assert!(
                !printer.supported_materials.is_empty(),
                "[{}] supported_materials should not be empty",
                printer.id
            );
            for brand in [FilamentBrand::Generic, FilamentBrand::Flashforge] {
                for material in &printer.supported_materials {
                    let resolved = container
                        .repo
                        .resolve_filament_profile(&printer.id, "0.4", brand, material, "")
                        .unwrap();
                    assert!(
                        resolved.material_type.eq_ignore_ascii_case(material),
                        "[{}] brand={brand:?} material='{material}' resolved to '{}' (id='{}')",
                        printer.id,
                        resolved.material_type,
                        resolved.id
                    );
                }
            }
        }
    }
}
