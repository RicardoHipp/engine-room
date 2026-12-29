//! Öffnen, Starten, Medientasten, Verknüpfungen auf dem Desktop und Autostart.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Com::{CoTaskMemFree, IPersistFile};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_SHIFT,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellExecuteW, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow};
use windows::core::{Interface, PCWSTR, w};

use super::{registry, wide};

/// Öffnet eine Datei, Verknüpfung oder Protokoll-Adresse mit dem Standardprogramm.
pub fn open(target: &str) -> Result<(), String> {
    let target = wide(target);
    let result = unsafe {
        ShellExecuteW(None, w!("open"), PCWSTR(target.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
    };
    // Werte bis 32 sind Fehlercodes.
    if result.0 as usize > 32 { Ok(()) } else { Err(format!("Windows-Fehler {}", result.0 as usize)) }
}

/// Öffnet ausschließlich http(s)-Adressen.
pub fn open_web(url: &str) -> Result<(), String> {
    let safe = crate::model::format::web_url(url).ok_or("Ungültige Web-Adresse")?;
    open(&safe)
}

pub fn open_task_manager() -> Result<(), String> {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    open(&format!(r"{root}\System32\Taskmgr.exe"))
}

pub fn open_temp_folder() -> Result<(), String> {
    open(&std::env::temp_dir().to_string_lossy())
}

#[derive(Clone, Copy)]
pub enum MediaKey {
    Previous,
    PlayPause,
    Next,
}

fn key_input(key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, dwFlags: flags, ..Default::default() } },
    }
}

/// Drückt die Tasten gemeinsam und lässt sie in umgekehrter Reihenfolge los.
fn press(keys: &[VIRTUAL_KEY]) {
    let down = keys.iter().map(|&key| key_input(key, KEYBD_EVENT_FLAGS(0)));
    let up = keys.iter().rev().map(|&key| key_input(key, KEYEVENTF_KEYUP));
    let inputs: Vec<INPUT> = down.chain(up).collect();
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

/// Medientaste, ohne ein Fenster in den Vordergrund zu holen.
pub fn send_media_key(key: MediaKey) {
    press(&[match key {
        MediaKey::Previous => VK_MEDIA_PREV_TRACK,
        MediaKey::PlayPause => VK_MEDIA_PLAY_PAUSE,
        MediaKey::Next => VK_MEDIA_NEXT_TRACK,
    }]);
}

/// Holt Discord nach vorn und drückt Strg+Umschalt+Buchstabe.
pub fn send_discord_shortcut(window: Option<HWND>, letter: u8) {
    if let Some(window) = window {
        unsafe {
            let _ = ShowWindow(window, SW_RESTORE);
            let _ = SetForegroundWindow(window);
        }
        std::thread::sleep(std::time::Duration::from_millis(120));
    }
    press(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(u16::from(letter.to_ascii_uppercase()))]);
}

pub fn desktop_directory() -> Option<PathBuf> {
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let path = PathBuf::from(raw.to_string().ok()?);
        CoTaskMemFree(Some(raw.0.cast()));
        Some(path)
    }
}

pub const DESKTOP_SHORTCUT_NAME: &str = "Engine Room.lnk";

/// Legt die Verknüpfung in `directory` an oder entfernt sie.
pub fn set_shortcut(directory: &Path, program: &Path, enabled: bool) -> Result<(), String> {
    let shortcut = directory.join(DESKTOP_SHORTCUT_NAME);
    if !enabled {
        return match std::fs::remove_file(&shortcut) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        };
    }
    super::initialize_com();
    let target = wide(program);
    let folder = wide(program.parent().unwrap_or(program));
    let destination = wide(&shortcut);
    let create = || -> windows::core::Result<()> {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(PCWSTR(target.as_ptr()))?;
            link.SetWorkingDirectory(PCWSTR(folder.as_ptr()))?;
            link.SetIconLocation(PCWSTR(target.as_ptr()), 0)?;
            link.SetDescription(w!("Engine Room"))?;
            link.cast::<IPersistFile>()?.Save(PCWSTR(destination.as_ptr()), true)
        }
    };
    create().map_err(|e| e.message())
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Engine Room";
/// Argument beim Start durch Windows.
pub const AUTOSTART_ARGUMENT: &str = "--autostart";

pub fn autostart_enabled() -> bool {
    registry::read_string(registry::Root::CurrentUser, RUN_KEY, RUN_VALUE).is_some()
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    if !enabled {
        return registry::delete_value(registry::Root::CurrentUser, RUN_KEY, RUN_VALUE);
    }
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let command = format!("\"{}\" {AUTOSTART_ARGUMENT}", program.display());
    registry::write_string(registry::Root::CurrentUser, RUN_KEY, RUN_VALUE, &command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_removes_a_shortcut() {
        let folder = std::env::temp_dir().join(format!("dashboard-lnk-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = std::env::current_exe().unwrap();
        set_shortcut(&folder, &program, true).unwrap();
        let resolved = crate::platform::shortcuts::resolve(&folder.join(DESKTOP_SHORTCUT_NAME)).unwrap();
        assert!(resolved.target.eq_ignore_ascii_case(&program.to_string_lossy()), "{}", resolved.target);
        set_shortcut(&folder, &program, false).unwrap();
        set_shortcut(&folder, &program, false).unwrap();
        assert!(!folder.join(DESKTOP_SHORTCUT_NAME).exists());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
