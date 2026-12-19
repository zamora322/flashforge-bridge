# Flashforge Bridge — 3MF Converter for Flashforge Printers

[Leer en Espanol](README.es.md)

Desktop application built with **Rust + Tauri v2 + React + TypeScript + Three.js** for **macOS, Windows, and Linux** to convert `.3mf` project files downloaded from MakerWorld, Bambu Studio, Printables, or OrcaSlicer for **Flashforge Creator 5, Creator 5 Pro, AD5X, Adventurer 5M, and Adventurer 5M Pro**, preserving the author's print settings and running 100% locally.

## Demo

![Flashforge Bridge conversion workflow demo (2x speed)](docs/images/demo.webp)

## Screenshots

### Home Screen and Printer Selection

![Flashforge Bridge home screen with printer selector and 3MF drop zone](docs/images/home-screen.webp)

### Interactive 3D Plate Preview and Multi-Color Mapping

![Interactive 3D plate preview showing a 7-color model with dimensions and filament swap mapping](docs/images/preview-3d-multicolor.webp)

## Key Features

- **Embedded official profiles**: bundles official machine, process, and filament profiles for **Creator 5**, **Creator 5 Pro**, **AD5X**, **Adventurer 5M**, and **Adventurer 5M Pro** (`0.25`, `0.4`, `0.6`, and `0.8 mm` nozzles) extracted from Orca-Flashforge.
- **Preserves designer settings**: keeps layer height, wall loops, infill density/pattern, supports (including tree supports), brim, ironing, seams, build plates, and custom temperatures via `different_settings_to_system`.
- **Full multi-color support (including 5+ colors)**:
  - Projects with fewer than 4 filaments are padded to match the 4 physical extruders of the Creator 5.
  - Projects with 5 or more colors/filaments keep **all** colors and purge matrices intact so the printer can manage filament swaps.
- **Smart material mapping**: maps Bambu/MakerWorld filament profiles (`PLA`, `PLA Matte`, `PLA Silk`, `PETG`, `ABS`, `ASA`, `TPU`, `PA-CF`, etc.) to the closest `Generic @FF C5` or `Flashforge @FF C5` profile.
- **Plate spacing and recentering**: remaps multi-plate spacing to `306 mm` (Orca-Flashforge / OrcaSlicer) and optionally recenters models sourced from smaller beds (such as Bambu Lab A1 mini `180 x 180 mm`).
- **Interactive 3D plate viewer**: renders each plate on a virtual `256 x 256 mm` PEI build plate with millimeter dimension callouts, per-side clearance calculation, plate thumbnails, and camera presets.
- **Single and batch workflow**: drag-and-drop one or multiple `.3mf` files, export `Name_CREATOR5.3mf`, and open directly in your system file manager or installed slicer (macOS, Windows, and Linux).
- **Multi-language UI**: auto-detects the OS language (falling back to English), includes an interactive language selector in the header, and supports importing custom `.json` language files at runtime.

## Installation

Download the latest installer for your operating system from [GitHub Releases](https://github.com/zamora322/flashforge-bridge/releases/latest).

### macOS (Gatekeeper Notice)

Because Flashforge Bridge is free and open source (not notarized with a paid Apple Developer certificate), macOS will show an **"Apple could not verify Flashforge Bridge.app"** warning on first launch. You only need to allow it once using either method:

1. **System Settings**: click **Done** (not *Move to Trash*), open **System Settings > Privacy & Security**, scroll down to **Security**, and click **Open Anyway**.
2. **Terminal (after dragging the app to Applications)**:
   ```bash
   xattr -cr "/Applications/Flashforge Bridge.app"
   ```

### Windows (SmartScreen Notice)

If Windows Defender SmartScreen displays **"Windows protected your PC"**, click **More info** and then **Run anyway**.

### Linux

Run the AppImage directly or install the `.deb` package:

```bash
chmod +x Flashforge*.AppImage
# or
sudo dpkg -i Flashforge*.deb
```

## Adding a New Language (Translations)

Flashforge Bridge supports adding new languages in two ways:

### Option 1: Contribute via GitHub Pull Request

1. Copy [`src/i18n/locales/en.json`](src/i18n/locales/en.json) to `src/i18n/locales/<code>.json` (for example, `fr.json`, `de.json`, `pt.json`).
2. Update the `_meta` block at the top of your file:
   ```json
   "_meta": {
     "code": "fr",
     "name": "French",
     "nativeName": "Français"
   }
   ```
3. Translate all string values while keeping keys and `{{placeholder}}` tokens intact.
4. Open a Pull Request. Vite automatically discovers every `*.json` file in `src/i18n/locales/` without modifying TypeScript code.

### Option 2: Load a Language File Directly in the App (No Rebuild Needed)

1. Download or create a `.json` translation file based on [`src/i18n/locales/en.json`](src/i18n/locales/en.json).
2. Open the language dropdown in the top header bar and choose **`+ Add language (.json)...`**.
3. Select your `.json` file. It is validated, saved locally, and activated immediately. Any missing keys automatically fall back to English.

## Architecture

### Rust Backend (`src-tauri/src/`) — SOLID Principles

- `domain/`: core entities (`models.rs`), typed errors (`errors.rs`), and repository/service traits (`ports.rs`).
- `infrastructure/`: embedded profile repository (`embedded_profiles.rs`), ZIP container store (`zip_archive.rs`), XML parser and 3D mesh extractor (`xml_parser.rs`), and macOS native opener (`system_opener.rs`).
- `application/`: project settings transformer (`settings_converter.rs`), XML rewriter (`xml_rewriter.rs`), inspection service (`inspect_service.rs`), and conversion service (`convert_service.rs`).
- `presentation/`: Tauri IPC commands and dependency injection container (`commands.rs`).

### React Frontend (`src/`) — Atomic Design

- `src/components/atoms/`: `AppLogo`, `Button`, `Badge`, `ColorSwatch`, `SelectControl`, `ToggleSwitch`, `Spinner`.
- `src/components/molecules/`: `DropZone`, `LanguageSelector`, `PlateThumbnailButton`, `FilamentChip`, `SettingRow`, `CameraControlBar`, `FileQueueItem`, `WarningBanner`, `DesignerSummaryGrid`.
- `src/components/organisms/`: `HeaderBar`, `FileQueuePanel`, `InspectorPanel`, `PlateSelectorStrip`, `PlateViewport3D`.
- `src/components/templates/`: `ConverterWorkspaceTemplate`.
- `src/pages/`: `HomePage`.
- `src/i18n/`: `I18nContext.tsx`, `loader.ts`, `types.ts`, and `locales/*.json`.

## Prerequisites

- **Node.js 22+**
- **Rust and Cargo** (`1.77+`)
- **Platform prerequisites**:
  - **macOS**: Xcode Command Line Tools (`xcode-select --install`).
  - **Windows**: Microsoft C++ Build Tools (Visual Studio Build Tools) and WebView2 Runtime (included on Windows 10/11).
  - **Linux (Ubuntu/Debian)**: `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, `libssl-dev`, `libxdo-dev`.

## Cross-Platform GitHub Releases

This repository includes GitHub Actions workflows in `.github/workflows/`:

- `ci.yml`: runs frontend builds, locale parity checks, and `cargo test` on Ubuntu, macOS, and Windows.
- `release.yml`: builds native installers (a single universal `.dmg` for macOS Apple Silicon & Intel, `.exe`/`.msi` for Windows x64, and `.AppImage`/`.deb`/`.rpm` for Linux x64) as a draft GitHub Release whenever a version tag is pushed:

```bash
git tag v0.1.0
git push origin v0.1.0
```

## Commands

### Install frontend dependencies

```bash
npm install
```

### Run in development mode (Tauri)

```bash
npm run tauri dev
```

### Run Rust engine unit and integration tests

```bash
cd src-tauri
cargo test
```

### Build frontend and desktop application

```bash
npm run build
npm run tauri build
```

### Regenerate embedded profiles from Orca-Flashforge (optional)

```bash
python3 scripts/extract_profiles.py
```

## License

This project is licensed under the Apache License 2.0. See the [LICENSE](LICENSE) file for details.
