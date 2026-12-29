//! Prozesse, Vordergrundfenster, Fenstertitel und Prioritäten.

use std::collections::HashMap;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::Threading::{
    ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, GetPriorityClass, OpenProcess,
    PROCESS_CREATION_FLAGS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    QueryFullProcessImageNameW, SetPriorityClass,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::{BOOL, PCWSTR, PWSTR};

use super::{from_wide, wide};

fn with_process<T>(process_id: u32, work: impl FnOnce(HANDLE) -> Option<T>) -> Option<T> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) }.ok()?;
    let result = work(handle);
    let _ = unsafe { CloseHandle(handle) };
    result
}

pub fn path_of(process_id: u32) -> Option<String> {
    with_process(process_id, |handle| {
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        unsafe { QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut length) }
            .ok()?;
        Some(from_wide(&buffer))
    })
}

fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_string()
}

pub fn name_of(process_id: u32) -> Option<String> {
    path_of(process_id).map(|path| file_name(&path))
}

/// Dateinamen aller Prozesse, auch der Dienste, deren Pfad geschützt ist.
pub fn all_names() -> HashMap<u32, String> {
    let mut names = HashMap::new();
    let Ok(list) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return names;
    };
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut next = unsafe { Process32FirstW(list, &mut entry) };
    while next.is_ok() {
        names.insert(entry.th32ProcessID, from_wide(&entry.szExeFile));
        next = unsafe { Process32NextW(list, &mut entry) };
    }
    let _ = unsafe { CloseHandle(list) };
    names
}

/// Name des Programms, wie ihn der Task-Manager zeigt ("Google Chrome").
pub fn description_of(path: &str) -> Option<String> {
    let path = wide(path);
    let path = PCWSTR(path.as_ptr());
    let size = unsafe { GetFileVersionInfoSizeW(path, None) };
    if size == 0 {
        return None;
    }
    let mut info = vec![0u8; size as usize];
    unsafe { GetFileVersionInfoW(path, None, size, info.as_mut_ptr().cast()) }.ok()?;
    let query = |key: &str| {
        let (mut value, mut length) = (std::ptr::null_mut(), 0u32);
        let found =
            unsafe { VerQueryValueW(info.as_ptr().cast(), PCWSTR(wide(key).as_ptr()), &mut value, &mut length) };
        (found.as_bool() && !value.is_null() && length > 0).then_some((value, length as usize))
    };
    // Die Texte liegen je Sprache und Zeichensatz getrennt; die erste genügt.
    let (translation, bytes) = query("\\VarFileInfo\\Translation")?;
    if bytes < 4 {
        return None;
    }
    let [language, codepage] = unsafe { translation.cast::<[u16; 2]>().read_unaligned() };
    let (text, length) = query(&format!("\\StringFileInfo\\{language:04x}{codepage:04x}\\FileDescription"))?;
    let text = from_wide(unsafe { std::slice::from_raw_parts(text.cast::<u16>(), length) });
    Some(text.trim().to_string()).filter(|text| !text.is_empty())
}

#[derive(Clone, Debug)]
pub struct Foreground {
    pub process_id: u32,
    pub process_name: String,
    pub path: String,
    pub window_title: String,
}

fn window_title(window: HWND) -> String {
    let mut buffer = [0u16; 512];
    unsafe { GetWindowTextW(window, &mut buffer) };
    from_wide(&buffer)
}

fn window_process(window: HWND) -> u32 {
    let mut process_id = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut process_id)) };
    process_id
}

pub fn foreground() -> Option<Foreground> {
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return None;
    }
    let process_id = window_process(window);
    let path = path_of(process_id)?;
    Some(Foreground { process_id, process_name: file_name(&path), path, window_title: window_title(window) })
}

pub fn is_running(process_id: u32) -> bool {
    process_ids().contains(&process_id)
}

fn process_ids() -> Vec<u32> {
    let mut ids = vec![0u32; 4096];
    let mut used = 0u32;
    if unsafe { EnumProcesses(ids.as_mut_ptr(), (ids.len() * 4) as u32, &mut used) }.is_err() {
        return Vec::new();
    }
    ids.truncate(used as usize / 4);
    ids
}

/// Läuft ein Programm, und wie heißt sein Hauptfenster?
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaApp {
    pub running: bool,
    pub window_title: String,
    pub path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaApps {
    pub spotify: MediaApp,
    pub discord: MediaApp,
}

struct WindowSearch {
    spotify_ids: Vec<u32>,
    discord_ids: Vec<u32>,
    spotify_window: Option<isize>,
    discord_window: Option<isize>,
}

unsafe extern "system" fn collect_media_window(window: HWND, parameter: LPARAM) -> BOOL {
    let search = unsafe { &mut *(parameter.0 as *mut WindowSearch) };
    if unsafe { IsWindowVisible(window) }.as_bool() && !window_title(window).is_empty() {
        let process_id = window_process(window);
        if search.spotify_window.is_none() && search.spotify_ids.contains(&process_id) {
            search.spotify_window = Some(window.0 as isize);
        }
        if search.discord_window.is_none() && search.discord_ids.contains(&process_id) {
            search.discord_window = Some(window.0 as isize);
        }
    }
    true.into()
}

fn search_media_windows() -> WindowSearch {
    let mut search =
        WindowSearch { spotify_ids: Vec::new(), discord_ids: Vec::new(), spotify_window: None, discord_window: None };
    for process_id in process_ids() {
        match name_of(process_id).map(|name| name.to_lowercase()).as_deref() {
            Some("spotify.exe") => search.spotify_ids.push(process_id),
            Some("discord.exe") => search.discord_ids.push(process_id),
            _ => {}
        }
    }
    if !search.spotify_ids.is_empty() || !search.discord_ids.is_empty() {
        let parameter = LPARAM(std::ptr::from_mut(&mut search) as isize);
        let _ = unsafe { EnumWindows(Some(collect_media_window), parameter) };
    }
    search
}

pub fn media_apps() -> MediaApps {
    let search = search_media_windows();
    let describe = |ids: &[u32], window: Option<isize>| MediaApp {
        running: !ids.is_empty(),
        window_title: window.map(|w| window_title(HWND(w as *mut _))).unwrap_or_default(),
        path: ids.first().and_then(|&id| path_of(id)),
    };
    MediaApps {
        spotify: describe(&search.spotify_ids, search.spotify_window),
        discord: describe(&search.discord_ids, search.discord_window),
    }
}

/// Hauptfenster von Discord, falls sichtbar.
pub fn discord_window() -> Option<HWND> {
    search_media_windows().discord_window.map(|w| HWND(w as *mut _))
}

fn set_priority(process: HANDLE, class: PROCESS_CREATION_FLAGS) {
    let _ = unsafe { SetPriorityClass(process, class) };
}

/// Spielmodus: eigene Priorität senken, die des Spiels anheben. Beim Verwerfen
/// wird beides zurückgestellt.
pub struct GamePriority {
    own_before: PROCESS_CREATION_FLAGS,
    game: Option<(u32, PROCESS_CREATION_FLAGS)>,
}

impl GamePriority {
    pub fn apply(game_process_id: Option<u32>) -> Self {
        unsafe {
            let own_before = PROCESS_CREATION_FLAGS(GetPriorityClass(GetCurrentProcess()));
            set_priority(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
            let game = game_process_id.and_then(|process_id| {
                let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION;
                let handle = OpenProcess(access, false, process_id).ok()?;
                let before = PROCESS_CREATION_FLAGS(GetPriorityClass(handle));
                set_priority(handle, ABOVE_NORMAL_PRIORITY_CLASS);
                let _ = CloseHandle(handle);
                Some((process_id, before))
            });
            Self { own_before, game }
        }
    }
}

impl Drop for GamePriority {
    fn drop(&mut self) {
        set_priority(unsafe { GetCurrentProcess() }, self.own_before);
        if let Some((process_id, before)) = self.game
            && let Ok(handle) = unsafe { OpenProcess(PROCESS_SET_INFORMATION, false, process_id) }
        {
            set_priority(handle, before);
            let _ = unsafe { CloseHandle(handle) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_own_process() {
        let name = name_of(std::process::id()).unwrap();
        assert!(name.to_lowercase().starts_with("engine"), "{name}");
        assert!(is_running(std::process::id()));
    }

    #[test]
    fn programs_have_readable_names() {
        assert!(all_names()[&std::process::id()].to_lowercase().starts_with("engine"));
        let explorer = format!("{}\\explorer.exe", std::env::var("WINDIR").unwrap());
        assert!(description_of(&explorer).unwrap().contains("Explorer"));
        assert_eq!(description_of("C:\\gibt-es-nicht.exe"), None);
    }

    #[test]
    fn game_priority_is_restored() {
        let own = || unsafe { GetPriorityClass(GetCurrentProcess()) };
        let before = own();
        let priority = GamePriority::apply(None);
        assert_eq!(own(), BELOW_NORMAL_PRIORITY_CLASS.0);
        drop(priority);
        assert_eq!(own(), before);
    }
}
