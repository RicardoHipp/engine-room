//! Windows-Verknüpfungen (.lnk) auslesen.

use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
use windows::Win32::UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink};
use windows::core::{Interface, PCWSTR};

use super::{from_wide, initialize_com, wide};

#[derive(Clone, Debug, Default)]
pub struct Shortcut {
    pub name: String,
    pub path: PathBuf,
    pub target: String,
    pub arguments: String,
    pub icon_location: String,
}

pub fn resolve(path: &Path) -> Option<Shortcut> {
    initialize_com();
    let file = wide(path);
    let read = || -> windows::core::Result<Shortcut> {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.cast::<IPersistFile>()?.Load(PCWSTR(file.as_ptr()), STGM_READ)?;
            let mut target = [0u16; 1024];
            link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
            let mut arguments = [0u16; 2048];
            let _ = link.GetArguments(&mut arguments);
            let mut icon = [0u16; 1024];
            let mut icon_index = 0;
            let _ = link.GetIconLocation(&mut icon, &mut icon_index);
            Ok(Shortcut {
                name: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
                path: path.to_path_buf(),
                target: expand_variables(&from_wide(&target)),
                arguments: from_wide(&arguments),
                icon_location: expand_variables(&from_wide(&icon)),
            })
        }
    };
    read().ok()
}

/// Ersetzt `%NAME%` durch den Wert der Umgebungsvariable.
fn expand_variables(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        let Some(length) = rest[start + 1..].find('%') else {
            break;
        };
        let name = &rest[start + 1..start + 1 + length];
        result.push_str(&rest[..start]);
        match std::env::var(name) {
            Ok(value) => result.push_str(&value),
            Err(_) => result.push_str(&rest[start..start + length + 2]),
        }
        rest = &rest[start + length + 2..];
    }
    result.push_str(rest);
    result
}

/// Alle Verknüpfungen im Startmenü (Benutzer und alle Benutzer).
pub fn start_menu() -> Vec<Shortcut> {
    let mut folders: Vec<PathBuf> = ["APPDATA", "ProgramData"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|base| PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs"))
        .collect();
    let mut shortcuts = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                && let Some(shortcut) = resolve(&path)
            {
                shortcuts.push(shortcut);
            }
        }
    }
    shortcuts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_start_menu() {
        let shortcuts = start_menu();
        assert!(shortcuts.iter().any(|s| s.target.to_lowercase().ends_with(".exe")), "{}", shortcuts.len());
    }

    #[test]
    fn expands_environment_variables() {
        let windows = std::env::var("windir").unwrap();
        assert_eq!(expand_variables(r"%windir%\x"), format!(r"{windows}\x"));
        assert_eq!(expand_variables("100% %unbekannt_xyz%"), "100% %unbekannt_xyz%");
    }
}
