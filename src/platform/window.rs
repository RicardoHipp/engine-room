//! Bildschirme, Einzelinstanz und das Symbol im Infobereich.

use std::cell::RefCell;

use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Shell::{
    ITaskbarList2, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW, TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DispatchMessageW, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZESTART, FindWindowW, GA_ROOT, GetAncestor,
    GetClassNameW, GetCursorPos, GetMessageW, GetWindowRect, HMENU, HWND_NOTOPMOST, HWND_TOPMOST, LR_DEFAULTCOLOR,
    MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MONITORINFOF_PRIMARY, MSG, PostMessageW, RegisterClassW,
    RegisterWindowMessageW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow,
    SetWindowPos, ShowWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WINEVENT_OUTOFCONTEXT,
    WM_APP, WM_DISPLAYCHANGE, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW, WS_EX_TOOLWINDOW, WS_OVERLAPPED, WindowFromPoint,
};
use windows::core::{BOOL, PCWSTR, w};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::{from_wide, wide};
use crate::model::settings::TargetDisplay;

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    /// Name des Bildschirms laut Windows; virtuelle Bildschirme haben oft keinen.
    pub label: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

impl Monitor {
    /// Beschriftung für Menü und Einstellungen.
    pub fn title(&self) -> String {
        let name = if self.label.is_empty() { "Unbenannt" } else { &self.label };
        format!("{name} ({}×{})", self.width, self.height)
    }

    pub fn describe(&self) -> TargetDisplay {
        TargetDisplay { label: self.label.clone(), width: self.width, height: self.height }
    }

    pub fn matches(&self, wanted: &TargetDisplay) -> bool {
        self.label == wanted.label && self.width == wanted.width && self.height == wanted.height
    }
}

unsafe extern "system" fn collect_monitor(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
    unsafe {
        let list = &mut *(list.0 as *mut Vec<(String, Monitor)>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(monitor, std::ptr::from_mut(&mut info).cast()).as_bool() {
            let area = info.monitorInfo.rcMonitor;
            list.push((
                from_wide(&info.szDevice),
                Monitor {
                    label: String::new(),
                    x: area.left,
                    y: area.top,
                    width: (area.right - area.left) as u32,
                    height: (area.bottom - area.top) as u32,
                    primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                },
            ));
        }
    }
    true.into()
}

/// Gerätename (`\\.\DISPLAY1`) → Anzeigename.
fn friendly_names() -> Vec<(String, String)> {
    let mut names = Vec::new();
    unsafe {
        let (mut path_count, mut mode_count) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count).is_err() {
            return names;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        let queried = QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            None,
        );
        if queried.is_err() {
            return names;
        }
        for path in &paths[..path_count as usize] {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            source.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            source.header.adapterId = path.sourceInfo.adapterId;
            source.header.id = path.sourceInfo.id;
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            target.header.adapterId = path.targetInfo.adapterId;
            target.header.id = path.targetInfo.id;
            if DisplayConfigGetDeviceInfo(&mut source.header) == 0
                && DisplayConfigGetDeviceInfo(&mut target.header) == 0
            {
                names.push((from_wide(&source.viewGdiDeviceName), from_wide(&target.monitorFriendlyDeviceName)));
            }
        }
    }
    names
}

pub fn monitors() -> Vec<Monitor> {
    let mut found: Vec<(String, Monitor)> = Vec::new();
    let list = LPARAM(std::ptr::from_mut(&mut found) as isize);
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(collect_monitor), list) };
    let names = friendly_names();
    found
        .into_iter()
        .map(|(device, mut monitor)| {
            monitor.label = names.iter().find(|(d, _)| *d == device).map(|(_, n)| n.clone()).unwrap_or_default();
            monitor
        })
        .collect()
}

/// Holt ein minimiertes Fenster zurück, ohne ihm den Fokus zu geben.
pub fn unminimize(window: &impl HasWindowHandle) {
    if let Some(window) = native_handle(window) {
        let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
    }
}

/// Legt das Fenster ohne Fokus wieder nach oben, falls der Desktop es verdeckt.
pub fn raise_above_desktop(window: &impl HasWindowHandle) {
    let Some(window) = native_handle(window) else {
        return;
    };
    unsafe {
        let mut area = RECT::default();
        if GetWindowRect(window, &mut area).is_err() {
            return;
        }
        let center = POINT { x: (area.left + area.right) / 2, y: (area.top + area.bottom) / 2 };
        if !is_desktop(GetAncestor(WindowFromPoint(center), GA_ROOT)) {
            return;
        }
        // Der Umweg über "immer im Vordergrund" klappt auch ohne Fokus.
        for level in [HWND_TOPMOST, HWND_NOTOPMOST] {
            let _ = SetWindowPos(window, Some(level), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

fn is_desktop(window: HWND) -> bool {
    let mut class = [0u16; 32];
    unsafe { GetClassNameW(window, &mut class) };
    matches!(from_wide(&class).as_str(), "Progman" | "WorkerW")
}

/// Meldet, wenn der Desktop den Fokus bekommt oder ein Fenster minimiert wird:
/// Beides passiert bei "Desktop anzeigen".
unsafe extern "system" fn on_window_event(_: HWINEVENTHOOK, event: u32, window: HWND, _: i32, _: i32, _: u32, _: u32) {
    if event == EVENT_SYSTEM_MINIMIZESTART || is_desktop(window) {
        emit(TrayEvent::DesktopMayCover);
    }
}

fn native_handle(window: &impl HasWindowHandle) -> Option<HWND> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as *mut _)),
        _ => None,
    }
}

/// Sagt der Taskleiste, dass sie diesem Fenster Platz machen soll.
pub fn mark_fullscreen(window: &impl HasWindowHandle, fullscreen: bool) {
    let Some(window) = native_handle(window) else {
        return;
    };
    unsafe {
        let taskbar: windows::core::Result<ITaskbarList2> = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER);
        if let Ok(taskbar) = taskbar
            && taskbar.HrInit().is_ok()
        {
            let _ = taskbar.MarkFullscreenWindow(window, fullscreen);
        }
    }
}

const SHOW_MESSAGE: PCWSTR = w!("EngineRoom.Anzeigen");

/// Sorgt dafür, dass je Datenordner nur ein Programm läuft.
pub struct InstanceLock(HANDLE);

impl InstanceLock {
    /// `None`, wenn schon eine Instanz läuft; diese wird dann nach vorn geholt.
    pub fn acquire(key: &str) -> Option<Self> {
        unsafe {
            let name = wide(format!("Local\\EngineRoom-{key}"));
            let handle = CreateMutexW(None, false, PCWSTR(name.as_ptr())).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let class = wide(tray_class(key));
                if let Ok(window) = FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) {
                    let message = RegisterWindowMessageW(SHOW_MESSAGE);
                    let _ = PostMessageW(Some(window), message, WPARAM(0), LPARAM(0));
                }
                let _ = CloseHandle(handle);
                return None;
            }
            Some(Self(handle))
        }
    }
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn tray_class(key: &str) -> String {
    format!("EngineRoomTray-{key}")
}

/// Was der Nutzer im Infobereich ausgelöst hat.
#[derive(Clone, Debug)]
pub enum TrayEvent {
    Show,
    ChooseDisplay(Option<TargetDisplay>),
    DisplaysChanged,
    /// Der Desktop könnte gleich über dem Fenster liegen.
    DesktopMayCover,
    Quit,
}

/// Beschriftungen und Auswahl des Menüs, vom Programm gesetzt.
#[derive(Clone, Debug, Default)]
pub struct TrayMenu {
    pub show_label: String,
    pub display_label: String,
    pub none_label: String,
    pub quit_label: String,
    pub chosen: Option<TargetDisplay>,
}

struct TrayState {
    menu: std::sync::Arc<std::sync::Mutex<TrayMenu>>,
    handler: Box<dyn Fn(TrayEvent)>,
    icon_png: &'static [u8],
    show_message: u32,
    /// Windows meldet damit, dass die Taskleiste neu gestartet ist.
    taskbar_message: u32,
}

thread_local! {
    static TRAY: RefCell<Option<TrayState>> = const { RefCell::new(None) };
}

const ICON_MESSAGE: u32 = WM_APP + 1;
const ID_SHOW: usize = 1;
const ID_QUIT: usize = 2;
const ID_NO_DISPLAY: usize = 3;
const ID_FIRST_DISPLAY: usize = 100;

fn append(menu: HMENU, checked: bool, id: usize, text: &str) {
    let text = wide(text);
    let flags = if checked { MF_STRING | MF_CHECKED } else { MF_STRING };
    let _ = unsafe { AppendMenuW(menu, flags, id, PCWSTR(text.as_ptr())) };
}

/// Zeigt das Kontextmenü und liefert die Auswahl.
unsafe fn show_menu(window: HWND, content: &TrayMenu) -> Option<TrayEvent> {
    unsafe {
        let displays = monitors();
        let menu = CreatePopupMenu().ok()?;
        let submenu = CreatePopupMenu().ok()?;
        append(submenu, content.chosen.is_none(), ID_NO_DISPLAY, &content.none_label);
        for (index, monitor) in displays.iter().enumerate() {
            let checked = content.chosen.as_ref().is_some_and(|wanted| monitor.matches(wanted));
            append(submenu, checked, ID_FIRST_DISPLAY + index, &monitor.title());
        }
        append(menu, false, ID_SHOW, &content.show_label);
        let title = wide(&content.display_label);
        let _ = AppendMenuW(menu, MF_POPUP, submenu.0 as usize, PCWSTR(title.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        append(menu, false, ID_QUIT, &content.quit_label);

        let mut point = POINT::default();
        let _ = GetCursorPos(&mut point);
        // Ohne Vordergrund schließt sich das Menü nicht beim Klick daneben.
        let _ = SetForegroundWindow(window);
        let choice = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, point.x, point.y, None, window, None).0;
        let _ = DestroyMenu(menu);
        match choice as usize {
            ID_SHOW => Some(TrayEvent::Show),
            ID_QUIT => Some(TrayEvent::Quit),
            ID_NO_DISPLAY => Some(TrayEvent::ChooseDisplay(None)),
            id if id >= ID_FIRST_DISPLAY => {
                displays.get(id - ID_FIRST_DISPLAY).map(|m| TrayEvent::ChooseDisplay(Some(m.describe())))
            }
            _ => None,
        }
    }
}

fn emit(event: TrayEvent) {
    TRAY.with_borrow(|state| {
        if let Some(state) = state {
            (state.handler)(event);
        }
    });
}

unsafe extern "system" fn tray_procedure(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let (show_message, taskbar_message) =
        TRAY.with_borrow(|state| state.as_ref().map_or((0, 0), |s| (s.show_message, s.taskbar_message)));
    match message {
        ICON_MESSAGE if lparam.0 as u32 == WM_LBUTTONUP => emit(TrayEvent::Show),
        ICON_MESSAGE if lparam.0 as u32 == WM_RBUTTONUP => {
            let content = TRAY.with_borrow(|state| Some(state.as_ref()?.menu.lock().ok()?.clone()));
            if let Some(content) = content
                && let Some(event) = unsafe { show_menu(window, &content) }
            {
                emit(event);
            }
        }
        WM_DISPLAYCHANGE => emit(TrayEvent::DisplaysChanged),
        _ if message == show_message && show_message != 0 => emit(TrayEvent::Show),
        _ if message == taskbar_message && taskbar_message != 0 => {
            TRAY.with_borrow(|state| {
                if let Some(state) = state {
                    unsafe { add_icon(window, state.icon_png) };
                }
            });
        }
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    LRESULT(0)
}

unsafe fn add_icon(window: HWND, icon_png: &[u8]) {
    unsafe {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: ICON_MESSAGE,
            ..Default::default()
        };
        data.hIcon = CreateIconFromResourceEx(icon_png, true, 0x0003_0000, 32, 32, LR_DEFAULTCOLOR).unwrap_or_default();
        for (slot, character) in data.szTip.iter_mut().zip("Engine Room".encode_utf16()) {
            *slot = character;
        }
        let _ = Shell_NotifyIconW(NIM_ADD, &data);
    }
}

/// Startet das Tray-Symbol in einem eigenen Thread. `icon_png` ist das Bild dazu.
pub fn start_tray(
    key: &str,
    icon_png: &'static [u8],
    menu: std::sync::Arc<std::sync::Mutex<TrayMenu>>,
    handler: impl Fn(TrayEvent) + Send + 'static,
) -> TrayHandle {
    let class_name = tray_class(key);
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let show_message = RegisterWindowMessageW(SHOW_MESSAGE);
        let taskbar_message = RegisterWindowMessageW(w!("TaskbarCreated"));
        TRAY.set(Some(TrayState { menu, handler: Box::new(handler), icon_png, show_message, taskbar_message }));
        let class = wide(&class_name);
        let instance = GetModuleHandleW(None).unwrap_or_default();
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(tray_procedure),
            hInstance: instance.into(),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        });
        // Unsichtbares Hauptfenster (kein Message-only-Fenster), damit auch
        // WM_DISPLAYCHANGE ankommt.
        let Ok(window) = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            PCWSTR(class.as_ptr()),
            w!("Engine Room"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        ) else {
            return;
        };
        add_icon(window, icon_png);
        for event in [EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZESTART] {
            SetWinEventHook(event, event, None, Some(on_window_event), 0, 0, WINEVENT_OUTOFCONTEXT);
        }
        let _ = sender.send(window.0 as isize);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    });
    TrayHandle { window: receiver.recv_timeout(std::time::Duration::from_secs(5)).unwrap_or(0) }
}

/// Entfernt das Symbol beim Beenden.
pub struct TrayHandle {
    window: isize,
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        let data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: HWND(self.window as *mut _),
            uID: 1,
            ..Default::default()
        };
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_monitors_with_exactly_one_primary() {
        let list = monitors();
        assert_eq!(list.iter().filter(|m| m.primary).count(), 1, "{list:?}");
    }

    #[test]
    fn second_instance_is_refused_per_key() {
        let key = format!("test-{}", std::process::id());
        let first = InstanceLock::acquire(&key).unwrap();
        assert!(InstanceLock::acquire(&key).is_none());
        assert!(InstanceLock::acquire(&format!("{key}-anders")).is_some());
        drop(first);
        assert!(InstanceLock::acquire(&key).is_some());
    }
}
