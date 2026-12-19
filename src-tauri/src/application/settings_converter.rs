use std::collections::{BTreeSet, HashMap, HashSet};

use serde_json::{Map, Value};

use crate::domain::errors::ConverterError;
use crate::domain::models::{
    BedBounds, ConversionOptions, ConversionWarning, FilamentOverride, ResolvedFilamentProfile,
    WarningLevel,
};
use crate::domain::ports::{ProfileRepository, SettingsTransformer, TransformedSettings};

const DESIGNER_PROCESS_KEYS: &[&str] = &[
    "layer_height",
    "initial_layer_print_height",
    "wall_loops",
    "top_shell_layers",
    "bottom_shell_layers",
    "top_shell_thickness",
    "bottom_shell_thickness",
    "sparse_infill_density",
    "sparse_infill_pattern",
    "internal_solid_infill_pattern",
    "top_surface_pattern",
    "bottom_surface_pattern",
    "infill_direction",
    "infill_wall_overlap",
    "enable_support",
    "support_type",
    "support_style",
    "support_threshold_angle",
    "support_on_build_plate_only",
    "support_remove_small_overhang",
    "support_top_z_distance",
    "support_bottom_z_distance",
    "support_base_pattern",
    "support_base_pattern_spacing",
    "support_interface_top_layers",
    "support_interface_bottom_layers",
    "support_interface_spacing",
    "support_interface_pattern",
    "support_object_xy_distance",
    "support_critical_regions_only",
    "tree_support_branch_diameter",
    "tree_support_branch_angle",
    "tree_support_branch_distance",
    "tree_support_wall_count",
    "tree_support_adaptive_layer_height",
    "brim_type",
    "brim_width",
    "brim_object_gap",
    "skirt_loops",
    "skirt_distance",
    "skirt_height",
    "seam_position",
    "staggered_inner_seams",
    "scarf_angle_threshold",
    "seam_slope_type",
    "seam_slope_start_height",
    "seam_slope_min_length",
    "ironing_type",
    "ironing_pattern",
    "ironing_flow",
    "ironing_spacing",
    "ironing_angle",
    "ironing_inset",
    "fuzzy_skin",
    "fuzzy_skin_point_distance",
    "fuzzy_skin_thickness",
    "elefant_foot_compensation",
    "xy_hole_compensation",
    "xy_contour_compensation",
    "precise_outer_wall",
    "detect_thin_wall",
    "detect_overhang_wall",
    "detect_floating_vertical_shell",
    "wall_generator",
    "wall_sequence",
    "spiral_mode",
    "print_sequence",
    "enable_prime_tower",
    "prime_tower_width",
    "prime_tower_brim_width",
    "wipe_tower_no_sparse_layers",
    "line_width",
    "outer_wall_line_width",
    "inner_wall_line_width",
    "initial_layer_line_width",
    "sparse_infill_line_width",
    "internal_solid_infill_line_width",
    "top_surface_line_width",
    "support_line_width",
    "wall_filament",
    "sparse_infill_filament",
    "solid_infill_filament",
    "support_filament",
    "support_interface_filament",
    "only_one_wall_top",
    "only_one_wall_first_layer",
    "ensure_vertical_shell_thickness",
    "exclude_object",
    "enable_arc_fitting",
    "bridge_flow",
    "thick_bridges",
    "raft_layers",
    "raft_contact_distance",
    "raft_first_layer_expansion",
    "flush_into_infill",
    "flush_into_objects",
    "flush_into_support",
];

const DESIGNER_SPEED_KEYS: &[&str] = &[
    "initial_layer_speed",
    "initial_layer_infill_speed",
    "initial_layer_travel_speed",
    "outer_wall_speed",
    "inner_wall_speed",
    "small_perimeter_speed",
    "sparse_infill_speed",
    "internal_solid_infill_speed",
    "top_surface_speed",
    "gap_infill_speed",
    "bridge_speed",
    "internal_bridge_speed",
    "enable_overhang_speed",
    "overhang_speed_classic",
    "overhang_1_4_speed",
    "overhang_2_4_speed",
    "overhang_3_4_speed",
    "overhang_4_4_speed",
    "support_speed",
    "support_interface_speed",
    "travel_speed",
    "travel_speed_z",
    "ironing_speed",
    "slow_down_layers",
    "slowdown_for_curled_perimeters",
    "wipe_speed",
];

const DESIGNER_ACCELERATION_KEYS: &[&str] = &[
    "default_acceleration",
    "outer_wall_acceleration",
    "inner_wall_acceleration",
    "initial_layer_acceleration",
    "top_surface_acceleration",
    "bridge_acceleration",
    "sparse_infill_acceleration",
    "internal_solid_infill_acceleration",
    "travel_acceleration",
    "accel_to_decel_enable",
    "accel_to_decel_factor",
];

const MOTION_CONTROL_KEYS: &[&str] = &[
    "enable_overhang_speed",
    "overhang_speed_classic",
    "slow_down_layers",
    "slowdown_for_curled_perimeters",
    "accel_to_decel_enable",
];

#[derive(Debug, Clone, Copy)]
struct MachineMotionLimits {
    max_xy_speed: f64,
    max_z_speed: f64,
    max_print_accel: f64,
    max_travel_accel: f64,
}

impl MachineMotionLimits {
    fn first_positive_f64(machine: &Map<String, Value>, key: &str) -> Option<f64> {
        let raw = match machine.get(key)? {
            Value::Array(arr) => arr.first()?,
            v => v,
        };
        let parsed = match raw {
            Value::String(s) => s.trim().parse::<f64>().ok()?,
            Value::Number(n) => n.as_f64()?,
            _ => return None,
        };
        (parsed.is_finite() && parsed > 0.0).then_some(parsed)
    }

    fn from_machine(machine: &Map<String, Value>) -> Self {
        let max_xy_speed = [
            Self::first_positive_f64(machine, "machine_max_speed_x"),
            Self::first_positive_f64(machine, "machine_max_speed_y"),
        ]
        .into_iter()
        .flatten()
        .reduce(f64::min)
        .unwrap_or(600.0);

        let max_z_speed = Self::first_positive_f64(machine, "machine_max_speed_z").unwrap_or(20.0);

        let max_print_accel = [
            Self::first_positive_f64(machine, "machine_max_acceleration_x"),
            Self::first_positive_f64(machine, "machine_max_acceleration_y"),
            Self::first_positive_f64(machine, "machine_max_acceleration_extruding"),
        ]
        .into_iter()
        .flatten()
        .reduce(f64::min)
        .unwrap_or(20000.0);

        let max_travel_accel =
            Self::first_positive_f64(machine, "machine_max_acceleration_travel").unwrap_or(20000.0);

        Self {
            max_xy_speed,
            max_z_speed,
            max_print_accel,
            max_travel_accel,
        }
    }
}

const DESIGNER_FILAMENT_TEMP_KEYS: &[&str] = &[
    "nozzle_temperature",
    "nozzle_temperature_initial_layer",
    "textured_plate_temp",
    "textured_plate_temp_initial_layer",
    "hot_plate_temp",
    "hot_plate_temp_initial_layer",
    "cool_plate_temp",
    "cool_plate_temp_initial_layer",
    "eng_plate_temp",
    "eng_plate_temp_initial_layer",
];

const ORCA_MACHINE_OVERRIDE_KEYS: &[&str] = &[
    "before_layer_change_gcode",
    "machine_max_acceleration_extruding",
    "machine_max_acceleration_travel",
    "machine_max_acceleration_x",
    "machine_max_acceleration_y",
    "printable_area",
    "printable_height",
];

/// Transformador de `Metadata/project_settings.config` aplicando perfiles de Flashforge Creator 5.
pub struct Creator5SettingsTransformer<R: ProfileRepository> {
    repo: std::sync::Arc<R>,
}

impl<R: ProfileRepository> Creator5SettingsTransformer<R> {
    pub fn new(repo: std::sync::Arc<R>) -> Self {
        Self { repo }
    }

    pub fn value_as_string(v: &Value) -> Option<String> {
        match v {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(if *b { "1" } else { "0" }.to_string()),
            Value::Array(arr) => arr.first().and_then(Self::value_as_string),
            _ => None,
        }
    }

    pub fn extract_string_list(config: &Map<String, Value>, key: &str) -> Vec<String> {
        match config.get(key) {
            Some(Value::Array(arr)) => arr
                .iter()
                .filter_map(Self::value_as_string)
                .collect(),
            Some(v) => Self::value_as_string(v).into_iter().collect(),
            None => Vec::new(),
        }
    }

    pub fn parse_bed_bounds(config: &Map<String, Value>) -> BedBounds {
        let points = Self::extract_string_list(config, "printable_area");
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for pt in points {
            if let Some((x_str, y_str)) = pt.split_once('x') {
                if let (Ok(x), Ok(y)) = (x_str.parse::<f64>(), y_str.parse::<f64>()) {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        if min_x.is_finite() && max_x.is_finite() && (max_x - min_x) > 10.0 && (max_y - min_y) > 10.0 {
            BedBounds {
                min_x,
                max_x,
                min_y,
                max_y,
            }
        } else {
            BedBounds {
                min_x: 0.0,
                max_x: 256.0,
                min_y: 0.0,
                max_y: 256.0,
            }
        }
    }

    fn coerce_scalar_for_target(src_val: &Value, target_sample: Option<&Value>) -> Option<Value> {
        match target_sample {
            Some(Value::Array(_)) => match src_val {
                Value::Array(_) => Some(src_val.clone()),
                _ => Self::value_as_string(src_val).map(|s| Value::Array(vec![Value::String(s)])),
            },
            _ => match src_val {
                Value::Array(arr) => arr.first().and_then(Self::value_as_string).map(Value::String),
                _ => Self::value_as_string(src_val).map(Value::String),
            },
        }
    }

    fn normalize_process_value(key: &str, val: Value) -> Value {
        if key == "ensure_vertical_shell_thickness" {
            let raw = Self::value_as_string(&val).unwrap_or_default();
            let mapped = match raw.trim().to_ascii_lowercase().as_str() {
                "enabled" | "1" | "true" | "all" | "ensure_all" => "ensure_all",
                "disabled" | "0" | "false" | "none" => "none",
                "ensure_critical_only" | "critical_only" => "ensure_critical_only",
                "ensure_moderate" | "moderate" => "ensure_moderate",
                _ => "ensure_all",
            };
            return Value::String(mapped.to_string());
        }
        val
    }

    pub fn normalize_hex_color(raw: &str) -> Option<String> {
        let trimmed = raw.trim();
        let body = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if body.len() == 6 && body.chars().all(|c| c.is_ascii_hexdigit()) {
            Some(format!("#{}", body.to_ascii_uppercase()))
        } else {
            None
        }
    }

    fn extract_source_process_diffs(source_config: &Map<String, Value>) -> HashSet<String> {
        source_config
            .get("different_settings_to_system")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_str)
            .map(|s| {
                s.split(';')
                    .map(str::trim)
                    .filter(|k| !k.is_empty())
                    .map(ToString::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn format_numeric_setting(v: f64) -> String {
        if (v - v.round()).abs() < 1e-9 {
            format!("{}", v.round() as i64)
        } else {
            format!("{v:.4}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        }
    }

    fn clamp_motion_value(key: &str, val: Value, limits: &MachineMotionLimits) -> Value {
        if MOTION_CONTROL_KEYS.contains(&key) {
            return val;
        }
        let Some(raw) = Self::value_as_string(&val) else {
            return val;
        };
        let trimmed = raw.trim();
        if trimmed.ends_with('%') {
            return val;
        }
        let Ok(num) = trimmed.parse::<f64>() else {
            return val;
        };
        if !num.is_finite() {
            return val;
        }
        if num <= 0.0 {
            return Value::String("0".to_string());
        }
        let cap = if key == "travel_speed_z" {
            limits.max_z_speed
        } else if DESIGNER_SPEED_KEYS.contains(&key) {
            limits.max_xy_speed
        } else if key == "travel_acceleration" {
            limits.max_travel_accel
        } else if DESIGNER_ACCELERATION_KEYS.contains(&key) {
            limits.max_print_accel
        } else {
            return val;
        };
        let clamped = num.min(cap);
        Value::String(Self::format_numeric_setting(clamped))
    }

    fn has_g92_e0(gcode: &str) -> bool {
        let upper = gcode.to_ascii_uppercase();
        upper.lines().any(|line| {
            let code_part = line.split(';').next().unwrap_or("").trim();
            let mut tokens = code_part.split_whitespace();
            matches!((tokens.next(), tokens.next()), (Some("G92"), Some("E0")))
        })
    }

    fn ensure_relative_e_reset_gcode(out: &mut Map<String, Value>) {
        let is_rel_e = out
            .get("use_relative_e_distances")
            .and_then(Self::value_as_string)
            .map(|s| {
                let t = s.trim();
                t == "1" || t.eq_ignore_ascii_case("true")
            })
            .unwrap_or(false);
        if !is_rel_e {
            return;
        }

        let before = out
            .get("before_layer_change_gcode")
            .and_then(Self::value_as_string)
            .unwrap_or_default();
        let after = out
            .get("layer_change_gcode")
            .and_then(Self::value_as_string)
            .unwrap_or_default();

        if Self::has_g92_e0(&before) || Self::has_g92_e0(&after) {
            return;
        }

        let updated = if let Some(rest) = before.strip_prefix(";BEFORE_LAYER_CHANGE\n") {
            format!(";BEFORE_LAYER_CHANGE\nG92 E0\n{rest}")
        } else if before.trim().is_empty() {
            "G92 E0".to_string()
        } else {
            format!("{before}\nG92 E0")
        };
        out.insert("before_layer_change_gcode".to_string(), Value::String(updated));
    }

    fn sanitize_project_schema(out: &mut Map<String, Value>) {
        if let Some(Value::Array(arr)) = out.get("nozzle_type").cloned() {
            let scalar = arr
                .first()
                .cloned()
                .unwrap_or_else(|| Value::String("hardened_steel".to_string()));
            out.insert("nozzle_type".to_string(), scalar);
        }

        if let Some(Value::Array(arr)) = out.get("nozzle_volume").cloned() {
            let scalar = arr
                .first()
                .cloned()
                .unwrap_or_else(|| Value::String("0".to_string()));
            out.insert("nozzle_volume".to_string(), scalar);
        }

        if let Some(Value::String(s)) = out.get("post_process").cloned() {
            let list = if s.trim().is_empty() {
                Vec::new()
            } else {
                vec![Value::String(s)]
            };
            out.insert("post_process".to_string(), Value::Array(list));
        }

        if let Some(Value::Array(arr)) = out.get("filament_diameter").cloned() {
            let normalized: Vec<Value> = arr
                .into_iter()
                .map(|_| Value::String("1.75".to_string()))
                .collect();
            out.insert("filament_diameter".to_string(), Value::Array(normalized));
        }

        for key in [
            "extruder_variant_list",
            "printer_extruder_id",
            "printer_extruder_variant",
        ] {
            if let Some(Value::Array(arr)) = out.get(key).cloned() {
                if arr.len() > 1 {
                    out.insert(key.to_string(), Value::Array(vec![arr[0].clone()]));
                }
            }
        }

        for obsolete_key in [
            "is_custom_defined",
            "z_lift_type",
            "host_type",
            "printhost_authorization_type",
            "printhost_ssl_ignore_revoke",
            "bed_type",
            "filament_id",
        ] {
            out.remove(obsolete_key);
        }
    }
}

impl<R: ProfileRepository> SettingsTransformer for Creator5SettingsTransformer<R> {
    fn transform_project_settings(
        &self,
        source_config: &Map<String, Value>,
        options: &ConversionOptions,
    ) -> Result<TransformedSettings, ConverterError> {
        let mut warnings = Vec::new();
        let printer_spec = self.repo.get_printer_spec(&options.target_printer_id)?;
        let machine = self
            .repo
            .get_machine_profile(&options.target_printer_id, &options.nozzle_diameter)?;

        let layer_height = options
            .designer_overrides
            .as_ref()
            .and_then(|ov| ov.layer_height.as_deref())
            .and_then(|s| s.trim().parse::<f64>().ok())
            .filter(|&v| v > 0.0)
            .unwrap_or_else(|| {
                source_config
                    .get("layer_height")
                    .and_then(Self::value_as_string)
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or(0.2)
            });

        let process = self.repo.find_closest_process_profile(
            &options.target_printer_id,
            &options.nozzle_diameter,
            layer_height,
        )?;

        let src_colors = Self::extract_string_list(source_config, "filament_colour");
        let src_types = Self::extract_string_list(source_config, "filament_type");
        let src_profiles = Self::extract_string_list(source_config, "filament_settings_id");

        let original_count = src_colors
            .len()
            .max(src_types.len())
            .max(src_profiles.len())
            .max(1);

        // Regla de slots por impresora:
        // - Maquinas multicolor (Creator 5/Pro, AD5X): minimo 4 slots; si hay 5+ colores los conserva todos.
        // - Maquinas de 1 extrusor (AD5M/Pro): conserva exactamente los colores originales del proyecto.
        let slot_count = original_count.max(printer_spec.min_filament_slots);

        if printer_spec.supports_multi_color_hardware && original_count > 4 {
            let mut params = HashMap::new();
            params.insert("count".to_string(), original_count.to_string());
            params.insert("printer".to_string(), printer_spec.name.clone());
            warnings.push(ConversionWarning {
                level: WarningLevel::Info,
                code: "MULTI_COLOR_FILAMENT_CHANGE".to_string(),
                message: format!(
                    "This model uses {original_count} colors/filaments. All were preserved without truncation for {}.",
                    printer_spec.name
                ),
                params: Some(params),
            });
        } else if !printer_spec.supports_multi_color_hardware && original_count > 1 {
            let mut params = HashMap::new();
            params.insert("count".to_string(), original_count.to_string());
            params.insert("printer".to_string(), printer_spec.name.clone());
            warnings.push(ConversionWarning {
                level: WarningLevel::Info,
                code: "SINGLE_EXTRUDER_MULTICOLOR".to_string(),
                message: format!(
                    "This model uses {original_count} colors, while {} is a single-extruder printer. Colors were preserved for manual filament swaps or slicer reassignment.",
                    printer_spec.name
                ),
                params: Some(params),
            });
        }

        let override_map: HashMap<usize, &FilamentOverride> = options
            .filament_overrides
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .map(|ov| (ov.index, ov))
            .collect();

        let mut resolved_filaments: Vec<ResolvedFilamentProfile> = Vec::with_capacity(slot_count);
        let mut final_colors: Vec<String> = Vec::with_capacity(slot_count);
        let mut material_overridden_slots: Vec<bool> = vec![false; slot_count];

        for idx in 0..slot_count {
            let slot_index = idx + 1;
            let slot_ov = override_map.get(&slot_index).copied();

            let base_color = src_colors
                .get(idx)
                .filter(|c| !c.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| "#FFFFFF".to_string());
            let color = slot_ov
                .and_then(|ov| ov.color.as_deref())
                .and_then(Self::normalize_hex_color)
                .unwrap_or(base_color);

            let base_mat = src_types
                .get(idx)
                .cloned()
                .or_else(|| src_types.last().cloned())
                .unwrap_or_else(|| "PLA".to_string());
            let base_src_prof = src_profiles
                .get(idx)
                .cloned()
                .or_else(|| src_profiles.last().cloned())
                .unwrap_or_default();

            let (mat, src_prof) = if let Some(ov_mat) = slot_ov
                .and_then(|ov| ov.material.as_deref())
                .map(str::trim)
                .filter(|m| !m.is_empty())
            {
                if !ov_mat.eq_ignore_ascii_case(base_mat.trim()) {
                    material_overridden_slots[idx] = true;
                    (ov_mat.to_string(), String::new())
                } else {
                    (base_mat, base_src_prof)
                }
            } else {
                (base_mat, base_src_prof)
            };

            let resolved = self.repo.resolve_filament_profile(
                &options.target_printer_id,
                &options.nozzle_diameter,
                options.filament_brand,
                &mat,
                &src_prof,
            )?;

            final_colors.push(color);
            resolved_filaments.push(resolved);
        }

        // Recolectar todas las claves que pertenecen a definiciones de filamento
        let mut filament_key_set: HashSet<String> = HashSet::new();
        for rf in &resolved_filaments {
            for k in rf.settings.keys() {
                filament_key_set.insert(k.clone());
            }
        }

        // 1. Base: maquina + proceso
        let mut out: Map<String, Value> = Map::new();
        for (k, v) in &machine {
            out.insert(k.clone(), v.clone());
        }
        Self::ensure_relative_e_reset_gcode(&mut out);

        for (k, v) in &process.settings {
            let normalized = Self::normalize_process_value(k, v.clone());
            out.insert(k.clone(), normalized);
        }

        // 2. Preservar ajustes del diseniador (proceso) y registrar diff respecto al perfil base
        let mut process_diffs: BTreeSet<String> = BTreeSet::new();
        let mut preserved_count: usize = 0;

        for &key in DESIGNER_PROCESS_KEYS {
            let Some(src_val) = source_config.get(key) else {
                continue;
            };
            // Evitar tree_support_wall_count = -1 de Bambu en Creator 5
            if key == "tree_support_wall_count" {
                if let Some(s) = Self::value_as_string(src_val) {
                    if s.trim() == "-1" {
                        continue;
                    }
                }
            }
            if let Some(coerced) = Self::coerce_scalar_for_target(src_val, out.get(key)) {
                let normalized = Self::normalize_process_value(key, coerced);
                let base_val = process
                    .settings
                    .get(key)
                    .map(|v| Self::normalize_process_value(key, v.clone()));
                if base_val.as_ref() != Some(&normalized) {
                    process_diffs.insert(key.to_string());
                }
                out.insert(key.to_string(), normalized);
                preserved_count += 1;
            }
        }

        // 2a. Preservar velocidades y aceleraciones del diseniador respetando los limites de hardware
        let source_process_diffs = Self::extract_source_process_diffs(source_config);
        let motion_limits = MachineMotionLimits::from_machine(&machine);

        for (keys, is_accel) in [
            (DESIGNER_SPEED_KEYS, false),
            (DESIGNER_ACCELERATION_KEYS, true),
        ] {
            for &key in keys {
                let Some(src_val) = source_config.get(key) else {
                    continue;
                };
                let exists_in_target = process.settings.contains_key(key);
                if !exists_in_target
                    && !source_process_diffs.is_empty()
                    && !source_process_diffs.contains(key)
                {
                    continue;
                }
                let Some(coerced) = Self::coerce_scalar_for_target(src_val, out.get(key)) else {
                    continue;
                };
                if is_accel && !source_process_diffs.contains(key) {
                    let src_is_zero = Self::value_as_string(&coerced)
                        .map(|s| s.trim() == "0")
                        .unwrap_or(false);
                    let target_nonzero = process
                        .settings
                        .get(key)
                        .and_then(Self::value_as_string)
                        .map(|s| s.trim() != "0")
                        .unwrap_or(false);
                    if src_is_zero && target_nonzero {
                        continue;
                    }
                }
                let clamped = Self::clamp_motion_value(key, coerced, &motion_limits);
                let base_val = process
                    .settings
                    .get(key)
                    .map(|v| Self::normalize_process_value(key, v.clone()));
                if base_val.as_ref() != Some(&clamped) {
                    process_diffs.insert(key.to_string());
                }
                out.insert(key.to_string(), clamped);
                preserved_count += 1;
            }
        }

        // 2b. Aplicar sobreescrituras rapidas elegidas por el usuario antes de convertir
        if let Some(ref ov) = options.designer_overrides {
            let mut apply_str_override = |key: &str, raw_val: &str| {
                let trimmed = raw_val.trim();
                if trimmed.is_empty() {
                    return;
                }
                let normalized = Self::normalize_process_value(key, Value::String(trimmed.to_string()));
                out.insert(key.to_string(), normalized);
                process_diffs.insert(key.to_string());
            };

            if let Some(ref lh) = ov.layer_height {
                apply_str_override("layer_height", lh);
            }
            if let Some(ref wl) = ov.wall_loops {
                apply_str_override("wall_loops", wl);
            }
            if let Some(ref density) = ov.sparse_infill_density {
                let d = density.trim();
                if !d.is_empty() {
                    let formatted = if d.ends_with('%') {
                        d.to_string()
                    } else {
                        format!("{d}%")
                    };
                    apply_str_override("sparse_infill_density", &formatted);
                }
            }
            if let Some(ref pat) = ov.sparse_infill_pattern {
                apply_str_override("sparse_infill_pattern", pat);
            }
            if let Some(enabled) = ov.enable_support {
                apply_str_override("enable_support", if enabled { "1" } else { "0" });
            }
            if let Some(ref st) = ov.support_type {
                apply_str_override("support_type", st);
            }
            if let Some(ref brim) = ov.brim_type {
                apply_str_override("brim_type", brim);
            }
        }

        // 3. Construir claves por-filamento de longitud `slot_count`
        for key in &filament_key_set {
            let mut arr: Vec<Value> = Vec::with_capacity(slot_count);
            for rf in &resolved_filaments {
                let item = match rf.settings.get(key) {
                    Some(Value::Array(v)) => v.first().cloned().unwrap_or(Value::String(String::new())),
                    Some(v) => v.clone(),
                    None => Value::String(String::new()),
                };
                arr.push(item);
            }
            out.insert(key.clone(), Value::Array(arr));
        }

        // Preservar temperaturas personalizadas del diseniador en slots originales (0..original_count)
        let mut filament_diffs: Vec<BTreeSet<String>> = vec![BTreeSet::new(); slot_count];
        for &tkey in DESIGNER_FILAMENT_TEMP_KEYS {
            let src_vals = Self::extract_string_list(source_config, tkey);
            if src_vals.is_empty() {
                continue;
            }
            if let Some(Value::Array(target_arr)) = out.get_mut(tkey) {
                for idx in 0..original_count.min(target_arr.len()) {
                    if material_overridden_slots.get(idx).copied().unwrap_or(false) {
                        continue;
                    }
                    if let Some(src_temp) = src_vals.get(idx) {
                        if let Ok(num) = src_temp.trim().parse::<f64>() {
                            if num >= 0.0 && num <= 350.0 {
                                let new_val = Value::String(src_temp.clone());
                                if target_arr[idx] != new_val {
                                    target_arr[idx] = new_val;
                                    filament_diffs[idx].insert(tkey.to_string());
                                    preserved_count += 1;
                                }
                            }
                        }
                    }
                }
            }
        }

        // Claves obligatorias de mapeo multicolor y flush volumes
        out.insert(
            "filament_colour".to_string(),
            Value::Array(final_colors.iter().cloned().map(Value::String).collect()),
        );
        out.insert(
            "filament_multi_colour".to_string(),
            Value::Array(final_colors.iter().cloned().map(Value::String).collect()),
        );
        out.insert(
            "filament_settings_id".to_string(),
            Value::Array(
                resolved_filaments
                    .iter()
                    .map(|f| Value::String(f.id.clone()))
                    .collect(),
            ),
        );
        out.insert(
            "filament_ids".to_string(),
            Value::Array(
                resolved_filaments
                    .iter()
                    .map(|f| Value::String(f.setting_id.clone()))
                    .collect(),
            ),
        );
        out.insert(
            "filament_map".to_string(),
            Value::Array(if printer_spec.physical_extruders > 1 {
                (0..slot_count)
                    .map(|i| Value::String(((i % printer_spec.physical_extruders) + 1).to_string()))
                    .collect()
            } else {
                vec![Value::String("1".to_string()); slot_count]
            }),
        );
        out.insert(
            "filament_self_index".to_string(),
            Value::Array(
                (1..=slot_count)
                    .map(|i| Value::String(i.to_string()))
                    .collect(),
            ),
        );
        out.insert(
            "flush_multiplier".to_string(),
            Value::Array(vec![Value::String("0.3".to_string()); slot_count]),
        );
        out.insert(
            "flush_volumes_vector".to_string(),
            Value::Array(vec![Value::String("140".to_string()); slot_count * 2]),
        );

        let orig_matrix = Self::extract_string_list(source_config, "flush_volumes_matrix");
        let mut new_matrix = Vec::with_capacity(slot_count * slot_count);
        for r in 0..slot_count {
            for c in 0..slot_count {
                let val = if r < original_count
                    && c < original_count
                    && orig_matrix.len() >= original_count * original_count
                {
                    orig_matrix[r * original_count + c].clone()
                } else if r == c {
                    "0".to_string()
                } else {
                    "623".to_string()
                };
                new_matrix.push(Value::String(val));
            }
        }
        out.insert("flush_volumes_matrix".to_string(), Value::Array(new_matrix));

        // 4. Metadatos finales de proyecto y cama
        out.insert("from".to_string(), Value::String("project".to_string()));
        out.insert(
            "name".to_string(),
            Value::String("project_settings".to_string()),
        );
        out.insert("version".to_string(), Value::String("2.3.0".to_string()));
        out.insert(
            "curr_bed_type".to_string(),
            Value::String(options.bed_type.as_slicer_name().to_string()),
        );
        out.insert(
            "default_filament_profile".to_string(),
            Value::Array(vec![Value::String(resolved_filaments[0].id.clone())]),
        );
        out.insert(
            "default_print_profile".to_string(),
            Value::String(process.id.clone()),
        );
        out.insert(
            "print_settings_id".to_string(),
            Value::String(process.id.clone()),
        );
        out.insert(
            "upward_compatible_machine".to_string(),
            Value::Array(Vec::new()),
        );

        Self::sanitize_project_schema(&mut out);

        let machine_diffs: BTreeSet<String> = ORCA_MACHINE_OVERRIDE_KEYS
            .iter()
            .filter(|k| out.contains_key(**k))
            .map(|k| (*k).to_string())
            .collect();

        let mut diff_entries = Vec::with_capacity(slot_count + 2);
        diff_entries.push(Value::String(
            process_diffs.into_iter().collect::<Vec<_>>().join(";"),
        ));
        for set in filament_diffs {
            diff_entries.push(Value::String(set.into_iter().collect::<Vec<_>>().join(";")));
        }
        diff_entries.push(Value::String(
            machine_diffs.into_iter().collect::<Vec<_>>().join(";"),
        ));
        out.insert(
            "different_settings_to_system".to_string(),
            Value::Array(diff_entries),
        );

        let enable_support = out
            .get("enable_support")
            .and_then(Self::value_as_string)
            .map(|s| s == "1" || s.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

        Ok(TransformedSettings {
            config: out,
            applied_process_profile: process.id,
            filament_count_final: slot_count,
            preserved_settings_count: preserved_count,
            enable_support,
            warnings,
        })
    }
}
