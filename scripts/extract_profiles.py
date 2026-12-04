#!/usr/bin/env python3
"""
Extrae y aplana los perfiles oficiales de Flashforge (Creator 5, Creator 5 Pro,
AD5X, Adventurer 5M y Adventurer 5M Pro) desde Orca-Flashforge hacia
`src-tauri/profiles/<printer_id>/` para que la aplicacion funcione 100% offline.
"""

from __future__ import annotations

import json
import re
import shutil
from pathlib import Path
from typing import Any

ORCA_FF_ROOT = Path("/Users/zamora322/Library/Application Support/Orca-Flashforge/system")
PROFILES_ROOT = Path("/Users/zamora322/Documentos/codigos/3mfConverter/src-tauri/profiles")

META_KEYS = {
    "type",
    "from",
    "instantiation",
    "inherits",
    "setting_id",
    "name",
    "compatible_printers",
    "compatible_printers_condition",
    "compatible_prints",
    "compatible_prints_condition",
    "renamed_from",
}

PRINTER_CONFIGS: list[dict[str, Any]] = [
    {
        "printer_id": "creator5",
        "printer_name": "Flashforge Creator 5",
        "display_order": 1,
        "file_suffix": "_CREATOR5",
        "bed_width": 256.0,
        "bed_depth": 256.0,
        "bed_height": 256.0,
        "bed_origin_x": 0.0,
        "bed_origin_y": 0.0,
        "physical_extruders": 4,
        "min_filament_slots": 4,
        "supports_multi_color_hardware": True,
        "plate_spacing_mm": 306.0,
        "nozzles": ["0.25", "0.4", "0.6", "0.8"],
        "machine_profiles": {
            "0.25": "Flashforge Creator 5 0.25 nozzle",
            "0.4": "Flashforge Creator 5 0.4 nozzle",
            "0.6": "Flashforge Creator 5 0.6 nozzle",
            "0.8": "Flashforge Creator 5 0.8 nozzle",
        },
        "filament_mode": "c5",
    },
    {
        "printer_id": "creator5_pro",
        "printer_name": "Flashforge Creator 5 Pro",
        "display_order": 2,
        "file_suffix": "_CREATOR5PRO",
        "bed_width": 256.0,
        "bed_depth": 256.0,
        "bed_height": 256.0,
        "bed_origin_x": 0.0,
        "bed_origin_y": 0.0,
        "physical_extruders": 4,
        "min_filament_slots": 4,
        "supports_multi_color_hardware": True,
        "plate_spacing_mm": 306.0,
        "nozzles": ["0.25", "0.4", "0.6", "0.8"],
        "machine_profiles": {
            "0.25": "Flashforge Creator 5 Pro 0.25 nozzle",
            "0.4": "Flashforge Creator 5 Pro 0.4 nozzle",
            "0.6": "Flashforge Creator 5 Pro 0.6 nozzle",
            "0.8": "Flashforge Creator 5 Pro 0.8 nozzle",
        },
        "filament_mode": "c5p",
    },
    {
        "printer_id": "ad5x",
        "printer_name": "Flashforge AD5X",
        "display_order": 3,
        "file_suffix": "_AD5X",
        "bed_width": 220.0,
        "bed_depth": 220.0,
        "bed_height": 220.0,
        "bed_origin_x": 0.0,
        "bed_origin_y": 0.0,
        "physical_extruders": 1,
        "min_filament_slots": 4,
        "supports_multi_color_hardware": True,
        "plate_spacing_mm": 270.0,
        "nozzles": ["0.25", "0.4", "0.6", "0.8"],
        "machine_profiles": {
            "0.25": "FlashForge AD5X 0.25 nozzle",
            "0.4": "Flashforge AD5X 0.4 nozzle",
            "0.6": "Flashforge AD5X 0.6 nozzle",
            "0.8": "Flashforge AD5X 0.8 nozzle",
        },
        "filament_mode": "ad5x",
    },
    {
        "printer_id": "ad5m",
        "printer_name": "Flashforge Adventurer 5M",
        "display_order": 4,
        "file_suffix": "_AD5M",
        "bed_width": 220.0,
        "bed_depth": 220.0,
        "bed_height": 220.0,
        "bed_origin_x": -110.0,
        "bed_origin_y": -110.0,
        "physical_extruders": 1,
        "min_filament_slots": 1,
        "supports_multi_color_hardware": False,
        "plate_spacing_mm": 270.0,
        "nozzles": ["0.25", "0.4", "0.6", "0.8"],
        "machine_profiles": {
            "0.25": "Flashforge Adventurer 5M 0.25 Nozzle",
            "0.4": "Flashforge Adventurer 5M 0.4 Nozzle",
            "0.6": "Flashforge Adventurer 5M 0.6 Nozzle",
            "0.8": "Flashforge Adventurer 5M 0.8 Nozzle",
        },
        "filament_mode": "ad5m",
    },
    {
        "printer_id": "ad5m_pro",
        "printer_name": "Flashforge Adventurer 5M Pro",
        "display_order": 5,
        "file_suffix": "_AD5MPRO",
        "bed_width": 220.0,
        "bed_depth": 220.0,
        "bed_height": 220.0,
        "bed_origin_x": -110.0,
        "bed_origin_y": -110.0,
        "physical_extruders": 1,
        "min_filament_slots": 1,
        "supports_multi_color_hardware": False,
        "plate_spacing_mm": 270.0,
        "nozzles": ["0.25", "0.4", "0.6", "0.8"],
        "machine_profiles": {
            "0.25": "Flashforge Adventurer 5M Pro 0.25 Nozzle",
            "0.4": "Flashforge Adventurer 5M Pro 0.4 Nozzle",
            "0.6": "Flashforge Adventurer 5M Pro 0.6 Nozzle",
            "0.8": "Flashforge Adventurer 5M Pro 0.8 Nozzle",
        },
        "filament_mode": "ad5m",
    },
]


def find_profile_file(subdir: str, name: str) -> Path:
    candidates = [
        ORCA_FF_ROOT / "Flashforge" / subdir / f"{name}.json",
        ORCA_FF_ROOT / "OrcaFilamentLibrary" / subdir / f"{name}.json",
        ORCA_FF_ROOT / "OrcaFilamentLibrary" / subdir / "base" / f"{name}.json",
    ]
    for candidate in candidates:
        if candidate.exists():
            return candidate
    raise FileNotFoundError(f"No se encontro el perfil {subdir}/{name}.json")


def resolve_inheritance(subdir: str, name: str, seen: set[str] | None = None) -> dict[str, Any]:
    if seen is None:
        seen = set()
    if name in seen:
        raise RuntimeError(f"Ciclo de herencia detectado en {subdir}/{name}")
    seen.add(name)

    path = find_profile_file(subdir, name)
    with path.open("r", encoding="utf-8") as fh:
        data: dict[str, Any] = json.load(fh)

    parent = data.get("inherits")
    if parent:
        merged = resolve_inheritance(subdir, parent, seen)
        merged.update(data)
        return merged
    return dict(data)


def strip_meta(data: dict[str, Any]) -> dict[str, Any]:
    return {k: v for k, v in data.items() if k not in META_KEYS}


def sanitize_filename(name: str) -> str:
    return re.sub(r"[^A-Za-z0-9._-]+", "_", name).strip("_")


def extract_machines(cfg: dict[str, Any], target_dir: Path) -> list[dict[str, Any]]:
    machines_dir = target_dir / "machines"
    machines_dir.mkdir(parents=True, exist_ok=True)
    machines_meta: list[dict[str, Any]] = []

    for nozzle, profile_name in cfg["machine_profiles"].items():
        resolved = resolve_inheritance("machine", profile_name)
        cleaned = strip_meta(resolved)
        cleaned["printer_model"] = cfg["printer_name"]
        cleaned["printer_settings_id"] = profile_name
        cleaned["print_compatible_printers"] = [profile_name]
        cleaned["version"] = "2.3.0"
        if isinstance(cleaned.get("nozzle_type"), list):
            cleaned["nozzle_type"] = str(cleaned["nozzle_type"][0]) if cleaned["nozzle_type"] else "hardened_steel"
        if isinstance(cleaned.get("nozzle_volume"), list):
            cleaned["nozzle_volume"] = str(cleaned["nozzle_volume"][0]) if cleaned["nozzle_volume"] else "0"
        for desc_key in ("extruder_variant_list", "printer_extruder_id", "printer_extruder_variant"):
            if isinstance(cleaned.get(desc_key), list) and len(cleaned[desc_key]) > 1:
                cleaned[desc_key] = [cleaned[desc_key][0]]

        out_path = machines_dir / f"{nozzle}.json"
        out_path.write_text(json.dumps(cleaned, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

        machines_meta.append(
            {
                "nozzle": nozzle,
                "profile_name": profile_name,
                "file": f"machines/{nozzle}.json",
            }
        )
    return machines_meta


def extract_processes(cfg: dict[str, Any], target_dir: Path) -> list[dict[str, Any]]:
    proc_src_dir = ORCA_FF_ROOT / "Flashforge" / "process"
    proc_out_dir = target_dir / "processes"
    proc_out_dir.mkdir(parents=True, exist_ok=True)

    # Mapa lowercase nombre_maquina -> boquilla
    machine_by_lower = {name.lower(): n for n, name in cfg["machine_profiles"].items()}
    processes_meta: list[dict[str, Any]] = []

    for path in sorted(proc_src_dir.glob("*.json")):
        stem = path.stem
        with path.open("r", encoding="utf-8") as fh:
            raw = json.load(fh)
        if raw.get("instantiation") != "true":
            continue

        compat_raw = raw.get("compatible_printers") or []
        matched_nozzle = None
        for c in compat_raw:
            c_lower = str(c).lower()
            if c_lower in machine_by_lower:
                matched_nozzle = machine_by_lower[c_lower]
                break

        if not matched_nozzle:
            continue

        resolved = resolve_inheritance("process", stem)
        layer_height = float(resolved.get("layer_height", "0.2"))
        cleaned = strip_meta(resolved)
        cleaned["print_settings_id"] = stem
        cleaned["version"] = "2.3.2"

        file_name = f"{sanitize_filename(stem)}.json"
        out_path = proc_out_dir / file_name
        out_path.write_text(json.dumps(cleaned, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

        processes_meta.append(
            {
                "id": stem,
                "nozzle": matched_nozzle,
                "layer_height": layer_height,
                "file": f"processes/{file_name}",
            }
        )
    return processes_meta


def detect_filament_nozzles(stem: str, raw: dict[str, Any], cfg: dict[str, Any]) -> list[str]:
    machine_by_lower = {name.lower(): n for n, name in cfg["machine_profiles"].items()}
    compat = raw.get("compatible_printers") or []
    matched = [machine_by_lower[str(c).lower()] for c in compat if str(c).lower() in machine_by_lower]
    if matched:
        return sorted(set(matched), key=lambda x: cfg["nozzles"].index(x) if x in cfg["nozzles"] else 99)

    for n in cfg["nozzles"]:
        if f"{n} nozzle" in stem.lower():
            return [n]
    return ["0.4", "0.6", "0.8"]


def filament_matches_mode(stem: str, raw: dict[str, Any], mode: str) -> bool:
    if raw.get("instantiation") != "true":
        return False
    if mode == "c5":
        return "@FF C5" in stem and "@FF C5P" not in stem
    if mode == "c5p":
        return "@FF C5P" in stem
    if mode == "ad5x":
        return "@FF AD5X" in stem
    if mode == "ad5m":
        if "@FF AD5M" in stem:
            return True
        if "@" not in stem and "nozzle" not in stem.lower():
            # Perfiles base Flashforge compartidos por AD5M / AD5M Pro (sin @)
            return True
    return False


def extract_filaments(cfg: dict[str, Any], target_dir: Path) -> list[dict[str, Any]]:
    fil_src_dir = ORCA_FF_ROOT / "Flashforge" / "filament"
    fil_out_dir = target_dir / "filaments"
    fil_out_dir.mkdir(parents=True, exist_ok=True)

    mode = cfg["filament_mode"]
    filaments_meta: list[dict[str, Any]] = []

    for path in sorted(fil_src_dir.glob("*.json")):
        stem = path.stem
        with path.open("r", encoding="utf-8") as fh:
            raw = json.load(fh)
        if not filament_matches_mode(stem, raw, mode):
            continue

        resolved = resolve_inheritance("filament", stem)
        fil_type_raw = resolved.get("filament_type")
        if not fil_type_raw:
            continue

        fil_type = str(fil_type_raw[0] if isinstance(fil_type_raw, list) else fil_type_raw)
        setting_id = str(resolved.get("setting_id") or "OGFL99")
        brand = "Generic" if "generic" in stem.lower() else "Flashforge"
        nozzles_compat = detect_filament_nozzles(stem, raw, cfg)

        cleaned = strip_meta(resolved)
        cleaned["filament_settings_id"] = [stem]
        cleaned["filament_ids"] = [setting_id]
        cleaned["filament_diameter"] = ["1.75"]

        file_name = f"{sanitize_filename(stem)}.json"
        out_path = fil_out_dir / file_name
        out_path.write_text(json.dumps(cleaned, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

        filaments_meta.append(
            {
                "id": stem,
                "brand": brand,
                "material_type": fil_type,
                "setting_id": setting_id,
                "nozzles": nozzles_compat,
                "file": f"filaments/{file_name}",
            }
        )
    return filaments_meta


def extract_printer(cfg: dict[str, Any]) -> None:
    target_dir = PROFILES_ROOT / cfg["printer_id"]
    if target_dir.exists():
        shutil.rmtree(target_dir)
    target_dir.mkdir(parents=True, exist_ok=True)

    machines = extract_machines(cfg, target_dir)
    processes = extract_processes(cfg, target_dir)
    filaments = extract_filaments(cfg, target_dir)

    manifest = {
        "printer_id": cfg["printer_id"],
        "printer_name": cfg["printer_name"],
        "display_order": cfg["display_order"],
        "file_suffix": cfg["file_suffix"],
        "bed_width": cfg["bed_width"],
        "bed_depth": cfg["bed_depth"],
        "bed_height": cfg["bed_height"],
        "bed_origin_x": cfg["bed_origin_x"],
        "bed_origin_y": cfg["bed_origin_y"],
        "physical_extruders": cfg["physical_extruders"],
        "min_filament_slots": cfg["min_filament_slots"],
        "supports_multi_color_hardware": cfg["supports_multi_color_hardware"],
        "plate_spacing_mm": round(cfg["bed_width"] * 1.2, 2),
        "slicer_version": "2.3.2",
        "nozzles": cfg["nozzles"],
        "machines": machines,
        "processes": processes,
        "filaments": filaments,
    }
    (target_dir / "manifest.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    print(
        f"[{cfg['printer_id']}] {len(machines)} maquinas, {len(processes)} procesos, {len(filaments)} filamentos"
    )


def main() -> None:
    for cfg in PRINTER_CONFIGS:
        extract_printer(cfg)


if __name__ == "__main__":
    main()
