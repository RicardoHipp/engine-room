//! Text in der Zwischenablage.

use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, IsClipboardFormatAvailable,
    OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::core::w;

use super::{from_wide, wide};

/// Ändert sich bei jedem neuen Inhalt; so wird nur bei Bedarf gelesen.
pub fn sequence_number() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

struct Open;

impl Open {
    fn new() -> Option<Self> {
        unsafe { OpenClipboard(None) }.ok().map(|()| Open)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

/// Passwortverwaltungen kennzeichnen Inhalte, die niemand mitlesen soll.
fn is_private() -> bool {
    let marker = w!("ExcludeClipboardContentFromMonitorProcessing");
    unsafe { IsClipboardFormatAvailable(RegisterClipboardFormatW(marker)).is_ok() }
}

/// Aktueller Text, außer er ist als vertraulich gekennzeichnet.
pub fn read_text() -> Option<String> {
    if is_private() {
        return None;
    }
    let format = u32::from(CF_UNICODETEXT.0);
    unsafe {
        IsClipboardFormatAvailable(format).ok()?;
        let _open = Open::new()?;
        let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
        let pointer = GlobalLock(memory).cast::<u16>();
        if pointer.is_null() {
            return None;
        }
        let text = from_wide(std::slice::from_raw_parts(pointer, GlobalSize(memory) / 2));
        let _ = GlobalUnlock(memory);
        Some(text)
    }
}

pub fn write_text(text: &str) -> Result<(), String> {
    let data = wide(text);
    let _open = Open::new().ok_or("Zwischenablage ist belegt")?;
    unsafe {
        EmptyClipboard().map_err(|e| e.message())?;
        let memory = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2).map_err(|e| e.message())?;
        let pointer = GlobalLock(memory).cast::<u16>();
        if pointer.is_null() {
            return Err("Kein Speicher".into());
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), pointer, data.len());
        let _ = GlobalUnlock(memory);
        // Ab hier gehört der Speicher der Zwischenablage.
        SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(memory.0))).map_err(|e| e.message())?;
    }
    Ok(())
}
