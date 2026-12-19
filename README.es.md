# Flashforge Bridge — Conversor 3MF para Impresoras Flashforge

[Read in English](README.md)

Aplicacion de escritorio desarrollada con **Rust + Tauri v2 + React + TypeScript + Three.js** para **macOS, Windows y Linux**, pensada para convertir archivos de proyecto `.3mf` descargados de MakerWorld, Bambu Studio, Printables u OrcaSlicer hacia **Flashforge Creator 5, Creator 5 Pro, AD5X, Adventurer 5M y Adventurer 5M Pro**, conservando los ajustes del autor y funcionando 100% de forma local.

## Demo

![Demostracion del flujo de conversion en Flashforge Bridge (velocidad 2x)](docs/images/demo.webp)

## Capturas de pantalla

### Pantalla de inicio y seleccion de impresora

![Pantalla de inicio de Flashforge Bridge con selector de impresora y zona para arrastrar archivos 3MF](docs/images/home-screen.webp)

### Visor 3D interactivo y mapeo multicolor

![Visor 3D interactivo mostrando un modelo de 7 colores con cotas en milimetros y gestion de cambio de filamento](docs/images/preview-3d-multicolor.webp)

## Caracteristicas principales

- **Perfiles oficiales embebidos**: incluye los perfiles de maquina, proceso y filamentos de **Creator 5**, **Creator 5 Pro**, **AD5X**, **Adventurer 5M** y **Adventurer 5M Pro** (boquillas `0.25`, `0.4`, `0.6` y `0.8 mm`) extraidos de Orca-Flashforge.
- **Conservacion de ajustes del disenador**: mantiene altura de capa, perimetros, relleno, soportes (incluyendo tree supports), brim, planchado, costuras, placas y temperaturas personalizadas mediante `different_settings_to_system`.
- **Gestion multicolor completa (incluyendo 5+ colores)**:
  - Cuando el proyecto tiene menos de 4 filamentos, completa los 4 slots fisicos de la Creator 5.
  - Cuando el proyecto tiene 5 o mas colores/filamentos, **conserva todos sin truncarlos**, permitiendo que la impresora gestione el cambio de filamento.
- **Mapeo inteligente de materiales**: convierte perfiles de Bambu/MakerWorld (`PLA`, `PLA Matte`, `PLA Silk`, `PETG`, `ABS`, `ASA`, `TPU`, `PA-CF`, entre otros) al perfil equivalente `Generic @FF C5` o `Flashforge @FF C5`.
- **Remapeo de placas y re-centrado**: ajusta el espaciado entre placas hacia `306 mm` (Orca-Flashforge / OrcaSlicer) y permite re-centrar modelos provenientes de camas mas pequenas (por ejemplo, Bambu Lab A1 mini de `180 x 180 mm`).
- **Visor 3D interactivo por placa**: renderiza cada placa sobre una cama PEI virtual de `256 x 256 mm` con cotas en milimetros, calculo de margen libre por lado, selector de miniaturas y controles de camara.
- **Flujo individual y por lotes**: arrastrar y soltar uno o varios `.3mf`, generacion de salida `Nombre_CREATOR5.3mf` y acciones directas para mostrar en la carpeta del sistema o abrir en el slicer instalado (macOS, Windows y Linux).
- **Interfaz multi-idioma**: detecta automaticamente el idioma del sistema (con respaldo en ingles), incluye selector de idioma en la barra superior y permite importar archivos `.json` de idioma en tiempo real.

## Instalacion

Descarga el instalador mas reciente para tu sistema operativo desde [GitHub Releases](https://github.com/zamora322/flashforge-bridge/releases/latest).

### macOS (Aviso de Gatekeeper)

Al ser una aplicacion gratuita y de codigo abierto (sin firma de pago de Apple Developer), macOS mostrara el aviso **"Apple could not verify Flashforge Bridge.app"** la primera vez que la abras. Solo necesitas autorizarla una vez con cualquiera de estas dos opciones:

1. **Ajustes del Sistema**: haz clic en **Done** (no en *Move to Trash*), abre **Ajustes del Sistema > Privacidad y seguridad**, baja hasta **Seguridad** y haz clic en **Abrir de todos modos** (*Open Anyway*).
2. **Terminal (despues de mover la app a Aplicaciones)**:
   ```bash
   xattr -cr "/Applications/Flashforge Bridge.app"
   ```

### Windows (Aviso de SmartScreen)

Si Windows Defender SmartScreen muestra **"Windows protegio tu PC"**, haz clic en **Mas informacion** y luego en **Ejecutar de todas formas**.

### Linux

Ejecuta el archivo AppImage directamente o instala el paquete `.deb`:

```bash
chmod +x Flashforge*.AppImage
# o
sudo dpkg -i Flashforge*.deb
```

## Como agregar un nuevo idioma (Traducciones)

Flashforge Bridge admite agregar idiomas de dos formas:

### Opcion 1: Contribuir mediante Pull Request en GitHub

1. Copia [`src/i18n/locales/en.json`](src/i18n/locales/en.json) a `src/i18n/locales/<codigo>.json` (por ejemplo, `fr.json`, `de.json`, `pt.json`).
2. Actualiza el bloque `_meta` al inicio del archivo:
   ```json
   "_meta": {
     "code": "fr",
     "name": "French",
     "nativeName": "Français"
   }
   ```
3. Traduce todos los textos conservando las claves y los marcadores `{{placeholder}}`.
4. Abre un Pull Request. Vite descubre automaticamente cualquier archivo `*.json` dentro de `src/i18n/locales/` sin modificar codigo TypeScript.

### Opcion 2: Cargar un archivo de idioma desde la aplicacion (sin recompilar)

1. Descarga o crea un archivo `.json` basado en [`src/i18n/locales/en.json`](src/i18n/locales/en.json).
2. Abre el selector de idioma en la barra superior y elige **`+ Agregar idioma (.json)...`** (o **`+ Add language (.json)...`**).
3. Selecciona tu archivo `.json`. La aplicacion lo valida, lo guarda localmente y lo activa al instante. Si falta alguna clave, usa ingles como respaldo automatico.

## Arquitectura

### Backend Rust (`src-tauri/src/`) — Principios SOLID

- `domain/`: entidades (`models.rs`), errores tipados (`errors.rs`) e interfaces/puertos (`ports.rs`).
- `infrastructure/`: repositorio de perfiles embebidos (`embedded_profiles.rs`), lectura/escritura ZIP (`zip_archive.rs`), parser XML y extractor de mallas (`xml_parser.rs`) e integracion con macOS (`system_opener.rs`).
- `application/`: transformador de configuracion (`settings_converter.rs`), reescritor XML (`xml_rewriter.rs`), servicio de inspeccion (`inspect_service.rs`) y servicio de conversion (`convert_service.rs`).
- `presentation/`: comandos Tauri e inyeccion de dependencias (`commands.rs`).

### Frontend React (`src/`) — Atomic Design

- `src/components/atoms/`: `AppLogo`, `Button`, `Badge`, `ColorSwatch`, `SelectControl`, `ToggleSwitch`, `Spinner`.
- `src/components/molecules/`: `DropZone`, `LanguageSelector`, `PlateThumbnailButton`, `FilamentChip`, `SettingRow`, `CameraControlBar`, `FileQueueItem`, `WarningBanner`, `DesignerSummaryGrid`.
- `src/components/organisms/`: `HeaderBar`, `FileQueuePanel`, `InspectorPanel`, `PlateSelectorStrip`, `PlateViewport3D`.
- `src/components/templates/`: `ConverterWorkspaceTemplate`.
- `src/pages/`: `HomePage`.
- `src/i18n/`: `I18nContext.tsx`, `loader.ts`, `types.ts` y `locales/*.json`.

## Requisitos previos

- **Node.js 22+**
- **Rust y Cargo** (`1.77+`)
- **Requisitos por sistema operativo**:
  - **macOS**: Xcode Command Line Tools (`xcode-select --install`).
  - **Windows**: Microsoft C++ Build Tools (Visual Studio Build Tools) y WebView2 Runtime (incluido en Windows 10/11).
  - **Linux (Ubuntu/Debian)**: `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, `libssl-dev`, `libxdo-dev`.

## Compilacion multiplataforma en GitHub Releases

El repositorio incluye workflows de GitHub Actions en `.github/workflows/`:

- `ci.yml`: verifica la compilacion del frontend, paridad de archivos de idioma y `cargo test` en Ubuntu, macOS y Windows.
- `release.yml`: compila los instaladores nativos (un unico `.dmg` universal para macOS Apple Silicon e Intel, `.exe`/`.msi` para Windows x64 y `.AppImage`/`.deb`/`.rpm` para Linux x64) en un borrador de GitHub Release al publicar un tag de version:

```bash
git tag v0.1.0
git push origin v0.1.0
```

## Comandos utiles

### Instalar dependencias frontend

```bash
npm install
```

### Ejecutar en modo desarrollo (Tauri)

```bash
npm run tauri dev
```

### Ejecutar pruebas automatizadas del motor Rust

```bash
cd src-tauri
cargo test
```

### Compilar frontend y aplicacion de escritorio

```bash
npm run build
npm run tauri build
```

### Regenerar perfiles embebidos desde Orca-Flashforge (opcional)

```bash
python3 scripts/extract_profiles.py
```

## Licencia

Este proyecto esta licenciado bajo la Licencia Apache 2.0. Consulta el archivo [LICENSE](LICENSE) para mas detalles.
