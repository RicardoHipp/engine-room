//! Die Dateidialoge von Windows. Sie blockieren und gehören in eigene Threads.

use std::path::PathBuf;

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FileOpenDialog, FileSaveDialog, IFileDialog, SIGDN_FILESYSPATH};
use windows::core::{PCWSTR, Result};

use super::{initialize_com, wide};

/// Dateityp als (Bezeichnung, Muster), z. B. ("JSON", "*.json").
pub type FileKind<'a> = (&'a str, &'a str);

pub fn open_file(kind: FileKind) -> Option<PathBuf> {
    initialize_com();
    let dialog: IFileDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }.ok()?;
    show(&dialog, kind).ok()
}

pub fn save_file(kind: FileKind, suggested_name: &str, extension: &str) -> Option<PathBuf> {
    initialize_com();
    let (name, extension) = (wide(suggested_name), wide(extension));
    unsafe {
        let dialog: IFileDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog.SetFileName(PCWSTR(name.as_ptr())).ok()?;
        dialog.SetDefaultExtension(PCWSTR(extension.as_ptr())).ok()?;
        show(&dialog, kind).ok()
    }
}

/// Zeigt den Dialog; ein Abbruch kommt als Fehler zurück.
fn show(dialog: &IFileDialog, (label, pattern): FileKind) -> Result<PathBuf> {
    let (label, pattern) = (wide(label), wide(pattern));
    let filter = [COMDLG_FILTERSPEC { pszName: PCWSTR(label.as_ptr()), pszSpec: PCWSTR(pattern.as_ptr()) }];
    unsafe {
        dialog.SetFileTypes(&filter)?;
        dialog.Show(None)?;
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(name.to_string().unwrap_or_default());
        CoTaskMemFree(Some(name.0.cast()));
        Ok(path)
    }
}
