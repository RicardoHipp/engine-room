//! Alle direkten Zugriffe auf Windows.

pub mod audio;
pub mod bluetooth;
pub mod clipboard;
pub mod cpu_usage;
pub mod dialogs;
pub mod dpapi;
pub mod gpu;
pub mod icons;
pub mod network_rights;
pub mod network_usage;
pub mod processes;
pub mod program_names;
pub mod registry;
pub mod sensors;
pub mod shell;
pub mod shortcuts;
pub mod window;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

/// Nullterminierter UTF-16-Text für die Windows-API.
pub fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

/// Liest bis zur ersten Null.
pub fn from_wide(buffer: &[u16]) -> String {
    let length = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..length])
}

/// Initialisiert COM für den aktuellen Thread (mehrfacher Aufruf ist unschädlich).
pub fn initialize_com() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // Ergebnis bewusst ignoriert: "schon initialisiert" ist kein Fehler.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
}
