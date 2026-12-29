//! Windows-Audio: Standardgeräte, Lautstärke, Stummschaltung, Gerätewechsel und
//! Lautstärke einzelner Programme. Jeder Thread braucht vorher `initialize_com`.

use std::ffi::c_void;

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, EDataFlow, IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator, eCapture, eCommunications, eConsole, eMultimedia, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, Result, interface};

use super::{processes, wide};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Output,
    Input,
}

impl Direction {
    fn flow(self) -> EDataFlow {
        match self {
            Direction::Output => eRender,
            Direction::Input => eCapture,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
}

/// Zustand des Standardgeräts einer Richtung.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Endpoint {
    pub id: String,
    pub volume: u8,
    pub muted: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioState {
    pub output: Option<Endpoint>,
    pub input: Option<Endpoint>,
    pub output_devices: Vec<Device>,
    pub input_devices: Vec<Device>,
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn default_device(direction: Direction) -> Result<IMMDevice> {
    unsafe { enumerator()?.GetDefaultAudioEndpoint(direction.flow(), eConsole) }
}

fn endpoint_volume(direction: Direction) -> Result<IAudioEndpointVolume> {
    unsafe { default_device(direction)?.Activate(CLSCTX_ALL, None) }
}

fn device_id(device: &IMMDevice) -> Result<String> {
    unsafe {
        let raw = device.GetId()?;
        let id = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(id)
    }
}

fn device_name(device: &IMMDevice) -> Result<String> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ)?;
        Ok(store.GetValue(&PKEY_Device_FriendlyName)?.to_string())
    }
}

fn endpoint(direction: Direction) -> Option<Endpoint> {
    let volume = endpoint_volume(direction).ok()?;
    unsafe {
        Some(Endpoint {
            id: device_id(&default_device(direction).ok()?).ok()?,
            volume: (volume.GetMasterVolumeLevelScalar().ok()? * 100.0).round() as u8,
            muted: volume.GetMute().ok()?.as_bool(),
        })
    }
}

fn devices(direction: Direction) -> Vec<Device> {
    let list = || -> Result<Vec<Device>> {
        unsafe {
            let collection = enumerator()?.EnumAudioEndpoints(direction.flow(), DEVICE_STATE_ACTIVE)?;
            (0..collection.GetCount()?)
                .map(|index| {
                    let device = collection.Item(index)?;
                    Ok(Device { id: device_id(&device)?, name: device_name(&device)? })
                })
                .collect()
        }
    };
    list().unwrap_or_default()
}

pub fn state() -> AudioState {
    AudioState {
        output: endpoint(Direction::Output),
        input: endpoint(Direction::Input),
        output_devices: devices(Direction::Output),
        input_devices: devices(Direction::Input),
    }
}

fn scalar(percent: u8) -> f32 {
    f32::from(percent.min(100)) / 100.0
}

pub fn set_volume(direction: Direction, percent: u8) -> Result<()> {
    unsafe { endpoint_volume(direction)?.SetMasterVolumeLevelScalar(scalar(percent), std::ptr::null()) }
}

pub fn set_muted(direction: Direction, muted: bool) -> Result<()> {
    unsafe { endpoint_volume(direction)?.SetMute(muted, std::ptr::null()) }
}

/// Undokumentierte, seit Windows 7 unveränderte Schnittstelle zum Umstellen des
/// Standardgeräts. Nur `SetDefaultEndpoint` wird benutzt; die Methoden davor
/// stehen als Platzhalter in der Tabelle.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn get_mix_format(&self) -> HRESULT;
    unsafe fn get_device_format(&self) -> HRESULT;
    unsafe fn reset_device_format(&self) -> HRESULT;
    unsafe fn set_device_format(&self) -> HRESULT;
    unsafe fn get_processing_period(&self) -> HRESULT;
    unsafe fn set_processing_period(&self) -> HRESULT;
    unsafe fn get_share_mode(&self) -> HRESULT;
    unsafe fn set_share_mode(&self) -> HRESULT;
    unsafe fn get_property_value(&self) -> HRESULT;
    unsafe fn set_property_value(&self) -> HRESULT;
    unsafe fn set_default_endpoint(&self, device_id: PCWSTR, role: i32) -> HRESULT;
}

const POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

fn policy_config() -> Result<IPolicyConfig> {
    unsafe { CoCreateInstance(&POLICY_CONFIG_CLIENT, None, CLSCTX_ALL) }
}

pub fn set_default_device(id: &str) -> Result<()> {
    let policy = policy_config()?;
    let id = wide(id);
    for role in [eConsole, eMultimedia, eCommunications] {
        unsafe { policy.set_default_endpoint(PCWSTR(id.as_ptr()), role.0).ok()? };
    }
    Ok(())
}

/// Alle Lautstärkeregler, die zu Prozessen mit diesem Namen gehören.
fn application_volumes(process_name: &str) -> Result<Vec<ISimpleAudioVolume>> {
    let mut found = Vec::new();
    unsafe {
        let manager: IAudioSessionManager2 = default_device(Direction::Output)?.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        for index in 0..sessions.GetCount()? {
            let session = sessions.GetSession(index)?;
            let Ok(control) = session.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(process_id) = control.GetProcessId() else {
                continue;
            };
            if processes::name_of(process_id).is_some_and(|name| name.eq_ignore_ascii_case(process_name)) {
                found.push(session.cast()?);
            }
        }
    }
    Ok(found)
}

pub fn application_volume(process_name: &str) -> Option<u8> {
    let volumes = application_volumes(process_name).ok()?;
    let level = unsafe { volumes.first()?.GetMasterVolume() }.ok()?;
    Some((level * 100.0).round() as u8)
}

/// Stellt alle Tonsitzungen des Programms; `false`, wenn es keine gibt.
pub fn set_application_volume(process_name: &str, percent: u8) -> Result<bool> {
    let volumes = application_volumes(process_name)?;
    for volume in &volumes {
        unsafe { volume.SetMasterVolume(scalar(percent), std::ptr::null::<c_void>().cast())? };
    }
    Ok(!volumes.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::initialize_com;

    /// Liest nur; die Lautstärke wird auf den vorhandenen Wert zurückgeschrieben.
    #[test]
    fn reads_devices_and_rewrites_the_current_volume() {
        initialize_com();
        let before = state();
        let Some(output) = before.output.clone() else {
            return;
        };
        assert!(before.output_devices.iter().any(|d| d.id == output.id && !d.name.is_empty()));
        set_volume(Direction::Output, output.volume).unwrap();
        set_muted(Direction::Output, output.muted).unwrap();
        assert_eq!(endpoint(Direction::Output), Some(output));
        // Die Schnittstelle zum Gerätewechsel muss vorhanden sein (ohne Wechsel).
        policy_config().unwrap();
    }
}
