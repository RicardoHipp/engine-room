//! Akkustände verbundener Bluetooth-Geräte, wie sie auch die Windows-Einstellungen zeigen.

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GETIDLIST_FILTER_ENUMERATOR, CM_GETIDLIST_FILTER_PRESENT, CM_Get_DevNode_PropertyW, CM_Get_Device_ID_List_SizeW,
    CM_Get_Device_ID_ListW, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CR_SUCCESS,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_ContainerId, DEVPKEY_Device_FriendlyName, DEVPROP_TYPE_BOOLEAN, DEVPROP_TYPE_BYTE,
    DEVPROP_TYPE_GUID, DEVPROP_TYPE_STRING, DEVPROPTYPE,
};
use windows::Win32::Foundation::DEVPROPKEY;
use windows::core::{GUID, PCWSTR, w};

use super::{from_wide, wide};
use crate::model::metrics::DeviceBattery;

/// Akkustand in Prozent. Steht nicht in den Windows-Headern.
const BATTERY_PERCENT: DEVPROPKEY =
    DEVPROPKEY { fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), pid: 2 };
/// Ob das Gerät gerade verbunden ist.
const IS_CONNECTED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), pid: 15 };

/// Eintrag im Geräte-Manager. Ein Gerät kann mehrere davon haben, die sich
/// den Container teilen.
struct Node {
    id: String,
    container: Vec<u8>,
    name: String,
    percent: Option<u8>,
    is_connected: bool,
}

pub fn batteries() -> Vec<DeviceBattery> {
    let nodes: Vec<Node> =
        [w!("BTHLE"), w!("BTHENUM")].into_iter().flat_map(device_ids).filter_map(read_node).collect();
    connected_batteries(&nodes)
}

/// Windows merkt sich den letzten Stand auch bei getrennten Geräten, die
/// fallen hier heraus.
fn connected_batteries(nodes: &[Node]) -> Vec<DeviceBattery> {
    let mut seen: Vec<&[u8]> = Vec::new();
    let mut batteries = Vec::new();
    for node in nodes {
        let Some(percent) = node.percent.filter(|percent| *percent <= 100) else { continue };
        let siblings = || nodes.iter().filter(|other| other.container == node.container);
        if seen.contains(&node.container.as_slice()) || !siblings().any(|other| other.is_connected) {
            continue;
        }
        seen.push(&node.container);
        // Bei Kopfhörern hängt der Akku an einem Dienst mit sperrigem Namen.
        let device = siblings().find(|other| other.id.contains(r"\DEV_") && !other.name.is_empty()).unwrap_or(node);
        batteries.push(DeviceBattery { name: device.name.clone(), percent, charging: false });
    }
    batteries
}

fn device_ids(enumerator: PCWSTR) -> Vec<String> {
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let mut length = 0;
    if unsafe { CM_Get_Device_ID_List_SizeW(&mut length, enumerator, flags) } != CR_SUCCESS {
        return Vec::new();
    }
    let mut buffer = vec![0u16; length as usize];
    if unsafe { CM_Get_Device_ID_ListW(enumerator, &mut buffer, flags) } != CR_SUCCESS {
        return Vec::new();
    }
    buffer.split(|unit| *unit == 0).filter(|id| !id.is_empty()).map(String::from_utf16_lossy).collect()
}

fn read_node(id: String) -> Option<Node> {
    let path = wide(&id);
    let mut device = 0;
    if unsafe { CM_Locate_DevNodeW(&mut device, PCWSTR(path.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) } != CR_SUCCESS {
        return None;
    }
    let name = property(device, &DEVPKEY_Device_FriendlyName, DEVPROP_TYPE_STRING).unwrap_or_default();
    let name: Vec<u16> = name.as_chunks().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    Some(Node {
        container: property(device, &DEVPKEY_Device_ContainerId, DEVPROP_TYPE_GUID)?,
        name: from_wide(&name).trim().to_string(),
        percent: property(device, &BATTERY_PERCENT, DEVPROP_TYPE_BYTE).and_then(|value| value.first().copied()),
        is_connected: property(device, &IS_CONNECTED, DEVPROP_TYPE_BOOLEAN)
            .is_some_and(|value| value.first().is_some_and(|flag| *flag != 0)),
        id,
    })
}

fn property(device: u32, key: &DEVPROPKEY, expected: DEVPROPTYPE) -> Option<Vec<u8>> {
    let mut kind = DEVPROPTYPE::default();
    let mut buffer = [0u8; 1024];
    let mut size = buffer.len() as u32;
    let result = unsafe { CM_Get_DevNode_PropertyW(device, key, &mut kind, Some(buffer.as_mut_ptr()), &mut size, 0) };
    (result == CR_SUCCESS && kind == expected).then(|| buffer[..size as usize].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, container: u8, name: &str, percent: Option<u8>, is_connected: bool) -> Node {
        Node { id: id.into(), container: vec![container], name: name.into(), percent, is_connected }
    }

    #[test]
    fn shows_only_connected_devices_with_their_short_name() {
        let nodes = [
            node(r"BTHLE\DEV_01\1", 1, "Maus", Some(90), false),
            node(r"BTHLE\DEV_02\1", 2, "Maus", Some(95), true),
            node(r"BTHENUM\{0000111E}\1", 3, "Kopfhörer Hands-Free AG", Some(100), false),
            node(r"BTHENUM\DEV_03\1", 3, "Kopfhörer", None, true),
            node(r"BTHENUM\{0000111E}\2", 3, "Kopfhörer Hands-Free", Some(100), false),
            node(r"BTHLE\DEV_04\1", 4, "Kaputt", Some(255), true),
            node(r"BTHLE\DEV_05\1", 5, "Ohne Akku", None, true),
        ];
        let found: Vec<_> =
            connected_batteries(&nodes).into_iter().map(|battery| (battery.name, battery.percent)).collect();
        assert_eq!(found, [("Maus".to_string(), 95), ("Kopfhörer".to_string(), 100)]);
    }

    /// Hängt an der Hardware: `cargo test asks_this_pc -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn asks_this_pc() {
        let start = std::time::Instant::now();
        println!("{:?} in {:?}", batteries(), start.elapsed());
    }
}
