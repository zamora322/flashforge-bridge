use std::path::Path;
use std::process::Command;

use crate::domain::errors::ConverterError;
use crate::domain::ports::SystemOpener;

/// Implementacion multiplataforma de acciones nativas del sistema (macOS, Windows y Linux).
pub struct NativeSystemOpener;

impl NativeSystemOpener {
    #[cfg(target_os = "windows")]
    fn normalize_windows_path(path: &Path) -> String {
        let raw = path.to_string_lossy().replace('/', "\\");
        raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
    }
}

impl SystemOpener for NativeSystemOpener {
    fn reveal_in_file_manager(&self, path: &Path) -> Result<(), ConverterError> {
        if !path.exists() {
            return Err(ConverterError::SystemCommand(format!(
                "File does not exist: {}",
                path.display()
            )));
        }

        #[cfg(target_os = "macos")]
        {
            Command::new("open")
                .arg("-R")
                .arg(path)
                .spawn()
                .map_err(|e| ConverterError::SystemCommand(e.to_string()))?;
            return Ok(());
        }

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let win_path = Self::normalize_windows_path(path);
            Command::new("explorer")
                .arg(format!("/select,{win_path}"))
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| ConverterError::SystemCommand(e.to_string()))?;
            return Ok(());
        }

        #[cfg(target_os = "linux")]
        {
            let target_dir = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(path);
            Command::new("xdg-open")
                .arg(target_dir)
                .spawn()
                .map_err(|e| ConverterError::SystemCommand(e.to_string()))?;
            return Ok(());
        }

        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        {
            Err(ConverterError::SystemCommand(
                "Unsupported operating system for file manager reveal".to_string(),
            ))
        }
    }

    fn open_in_slicer(&self, path: &Path) -> Result<(), ConverterError> {
        if !path.exists() {
            return Err(ConverterError::SystemCommand(format!(
                "File does not exist: {}",
                path.display()
            )));
        }

        #[cfg(target_os = "macos")]
        {
            let mut candidates: Vec<std::path::PathBuf> = vec![
                "/Applications/Orca-Flashforge.app".into(),
                "/Applications/Flash Studio.app".into(),
                "/Applications/OrcaSlicer.app".into(),
            ];
            if let Ok(home) = std::env::var("HOME") {
                let user_apps = Path::new(&home).join("Applications");
                candidates.push(user_apps.join("Orca-Flashforge.app"));
                candidates.push(user_apps.join("Flash Studio.app"));
                candidates.push(user_apps.join("OrcaSlicer.app"));
            }

            for app in candidates {
                if app.exists() {
                    if Command::new("open")
                        .arg("-a")
                        .arg(&app)
                        .arg(path)
                        .spawn()
                        .is_ok()
                    {
                        return Ok(());
                    }
                }
            }

            Command::new("open")
                .arg(path)
                .spawn()
                .map_err(|e| ConverterError::SystemCommand(e.to_string()))?;
            return Ok(());
        }

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let win_path = Self::normalize_windows_path(path);

            let mut roots = Vec::new();
            for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
                if let Ok(val) = std::env::var(var) {
                    if var == "LOCALAPPDATA" {
                        roots.push(Path::new(&val).join("Programs"));
                    } else {
                        roots.push(std::path::PathBuf::from(val));
                    }
                }
            }

            let rel_exes = [
                r"Orca-Flashforge\orca-flashforge.exe",
                r"Flashforge\Orca-Flashforge\orca-flashforge.exe",
                r"Flash Studio\flash-studio.exe",
                r"OrcaSlicer\orca-slicer.exe",
            ];

            for root in &roots {
                for rel in &rel_exes {
                    let candidate = root.join(rel);
                    if candidate.exists() {
                        if Command::new(&candidate).arg(&win_path).spawn().is_ok() {
                            return Ok(());
                        }
                    }
                }
            }

            Command::new("cmd")
                .args(["/C", "start", "", &win_path])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| ConverterError::SystemCommand(e.to_string()))?;
            return Ok(());
        }

        #[cfg(target_os = "linux")]
        {
            for bin in ["orca-flashforge", "flash-studio", "orca-slicer"] {
                if Command::new(bin).arg(path).spawn().is_ok() {
                    return Ok(());
                }
            }

            Command::new("xdg-open")
                .arg(path)
                .spawn()
                .map_err(|e| ConverterError::SystemCommand(e.to_string()))?;
            return Ok(());
        }

        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        {
            Err(ConverterError::SystemCommand(
                "Unsupported operating system for slicer launch".to_string(),
            ))
        }
    }
}
