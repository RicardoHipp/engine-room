//! Erlaubnis, den Netzwerkverkehr je Programm mitzulesen: Das Konto muss in der
//! Windows-Gruppe "Leistungsprotokollbenutzer" sein. Nur das Aufnehmen braucht
//! Adminrechte; dafür startet sich das Programm einmal kurz selbst als Admin.

use windows::Win32::Foundation::{
    CloseHandle, ERROR_CANCELLED, ERROR_MEMBER_IN_ALIAS, ERROR_SUCCESS, HANDLE, HLOCAL, LocalFree,
};
use windows::Win32::NetworkManagement::NetManagement::{
    LOCALGROUP_MEMBERS_INFO_0, MAX_PREFERRED_LENGTH, NetApiBufferFree, NetLocalGroupAddMembers, NetLocalGroupGetMembers,
};
use windows::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSidToSidW};
use windows::Win32::Security::{
    CheckTokenMembership, EqualSid, GetTokenInformation, LookupAccountSidW, PSID, SID_NAME_USE, TOKEN_QUERY,
    TOKEN_USER, TokenUser,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcessToken, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{BOOL, HRESULT, PCWSTR, PWSTR, w};

use super::{from_wide, wide};

/// Aufruf des eigenen Programms mit Adminrechten; dahinter steht das Konto.
pub const GRANT_ARGUMENT: &str = "--allow-network-usage";
/// "Leistungsprotokollbenutzer"; der Name hängt von der Sprache ab, die Kennung nicht.
const GROUP: &str = "S-1-5-32-559";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TrafficAccess {
    #[default]
    Allowed,
    Missing,
    /// Erteilt, gilt aber erst ab der nächsten Anmeldung.
    NeedsSignIn,
}

/// Kennung eines Kontos oder einer Gruppe.
struct Sid(PSID);

impl Sid {
    fn parse(text: &str) -> Option<Self> {
        let mut sid = PSID::default();
        unsafe { ConvertStringSidToSidW(PCWSTR(wide(text).as_ptr()), &mut sid) }.ok()?;
        Some(Self(sid))
    }
}

impl Drop for Sid {
    fn drop(&mut self) {
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

pub fn access() -> TrafficAccess {
    let Some(group) = Sid::parse(GROUP) else {
        return TrafficAccess::Missing;
    };
    let mut is_active = BOOL::default();
    if unsafe { CheckTokenMembership(None, group.0, &mut is_active) }.is_ok() && is_active.as_bool() {
        return TrafficAccess::Allowed;
    }
    let is_member = own_account().and_then(|account| Some(has_member(&group_name(&group)?, &Sid::parse(&account)?)));
    if is_member == Some(true) { TrafficAccess::NeedsSignIn } else { TrafficAccess::Missing }
}

fn own_account() -> Option<String> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.ok()?;
    // Als Zeigergrößen angelegt, damit `TOKEN_USER` richtig ausgerichtet ist.
    let mut buffer = [0usize; 32];
    let mut used = 0;
    let size = size_of_val(&buffer) as u32;
    let result = unsafe { GetTokenInformation(token, TokenUser, Some(buffer.as_mut_ptr().cast()), size, &mut used) };
    let _ = unsafe { CloseHandle(token) };
    result.ok()?;
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    let mut text = PWSTR::null();
    unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text) }.ok()?;
    let account = unsafe { text.to_string() }.ok();
    unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    account
}

fn group_name(group: &Sid) -> Option<Vec<u16>> {
    let (mut name, mut domain) = ([0u16; 256], [0u16; 256]);
    let (mut name_length, mut domain_length) = (name.len() as u32, domain.len() as u32);
    let mut kind = SID_NAME_USE::default();
    unsafe {
        LookupAccountSidW(
            None,
            group.0,
            Some(PWSTR(name.as_mut_ptr())),
            &mut name_length,
            Some(PWSTR(domain.as_mut_ptr())),
            &mut domain_length,
            &mut kind,
        )
    }
    .ok()?;
    Some(wide(from_wide(&name)))
}

fn has_member(group: &[u16], account: &Sid) -> bool {
    let mut members = std::ptr::null_mut::<u8>();
    let (mut count, mut total) = (0, 0);
    let result = unsafe {
        NetLocalGroupGetMembers(
            None,
            PCWSTR(group.as_ptr()),
            0,
            &mut members,
            MAX_PREFERRED_LENGTH,
            &mut count,
            &mut total,
            None,
        )
    };
    if result != ERROR_SUCCESS.0 || members.is_null() {
        return false;
    }
    let list = unsafe { std::slice::from_raw_parts(members.cast::<LOCALGROUP_MEMBERS_INFO_0>(), count as usize) };
    let found = list.iter().any(|member| unsafe { EqualSid(member.lgrmi0_sid, account.0) }.is_ok());
    unsafe { NetApiBufferFree(Some(members.cast())) };
    found
}

/// Fragt über Windows nach Adminrechten und nimmt das eigene Konto auf.
/// Wartet, bis die Frage beantwortet ist.
pub fn request() -> Result<TrafficAccess, String> {
    let account = own_account().ok_or("Das Windows-Konto wurde nicht gefunden.")?;
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let (program, arguments) = (wide(program), wide(format!("{GRANT_ARGUMENT} {account}")));
    let mut start = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(program.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut start) }.map_err(|error| {
        if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
            "Abgebrochen. Es wurde nichts geändert.".to_string()
        } else {
            error.message()
        }
    })?;
    let mut code = u32::MAX;
    unsafe {
        WaitForSingleObject(start.hProcess, INFINITE);
        let _ = GetExitCodeProcess(start.hProcess, &mut code);
        let _ = CloseHandle(start.hProcess);
    }
    if code == 0 { Ok(access()) } else { Err(format!("Windows-Fehler {code}")) }
}

/// Der Teil mit Adminrechten: nimmt `account` in die Gruppe auf und liefert den
/// Fehlercode von Windows, 0 bei Erfolg.
pub fn grant(account: &str) -> u32 {
    const INVALID_ACCOUNT: u32 = 1332;
    let (Some(account), Some(group)) = (Sid::parse(account), Sid::parse(GROUP)) else {
        return INVALID_ACCOUNT;
    };
    let Some(name) = group_name(&group) else {
        return INVALID_ACCOUNT;
    };
    let member = LOCALGROUP_MEMBERS_INFO_0 { lgrmi0_sid: account.0 };
    let result = unsafe { NetLocalGroupAddMembers(None, PCWSTR(name.as_ptr()), 0, (&raw const member).cast(), 1) };
    if result == ERROR_MEMBER_IN_ALIAS.0 { 0 } else { result }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_and_groups_are_found() {
        let account = own_account().unwrap();
        assert!(account.starts_with("S-1-"), "{account}");
        assert!(Sid::parse(&account).is_some());
        assert!(Sid::parse("Unsinn").is_none());
        assert!(group_name(&Sid::parse(GROUP).unwrap()).unwrap().len() > 1);
        assert_ne!(grant("Unsinn"), 0);
        let guests = group_name(&Sid::parse("S-1-5-32-546").unwrap()).unwrap();
        assert!(!has_member(&guests, &Sid::parse(&account).unwrap()));
    }
}
