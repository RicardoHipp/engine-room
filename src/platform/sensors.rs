//! Prozessor, Arbeitsspeicher, Netzwerk, Laufwerke, Akku, Ping und Systemdaten.

use std::time::Instant;

use windows::Wdk::System::SystemInformation::SystemProcessorPerformanceInformation;
use windows::Win32::NetworkManagement::IpHelper::{
    GetBestInterface, GetIfEntry2, ICMP_ECHO_REPLY, IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, MIB_IF_ROW2,
};
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW,
    PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{
    ComputerNameDnsHostname, GetComputerNameExW, GetNativeSystemInfo, GetTickCount64, GlobalMemoryStatusEx,
    MEMORYSTATUSEX, PROCESSOR_ARCHITECTURE_AMD64, PROCESSOR_ARCHITECTURE_ARM64, SYSTEM_INFO,
};
use windows::Win32::System::Threading::GetActiveProcessorGroupCount;
use windows::core::{PCWSTR, PWSTR, w};

use super::{bluetooth, from_wide, registry, wide};
use crate::model::metrics::{Cpu, DeviceBattery, Disk, LinkKind, Memory, Network, SystemInfo};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ProcessorTimes {
    idle: i64,
    /// Enthält die Leerlaufzeit.
    kernel: i64,
    user: i64,
    reserved: [i64; 2],
    interrupt_count: u32,
}

/// Misst die Auslastung als Unterschied zwischen zwei Aufrufen.
pub struct CpuSampler {
    name: String,
    previous: Vec<ProcessorTimes>,
    temperature: Option<TemperatureCounter>,
}

impl CpuSampler {
    pub fn new() -> Self {
        let name = registry::read_string(
            registry::Root::LocalMachine,
            r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            "ProcessorNameString",
        )
        .map(|name| name.trim().to_string())
        .unwrap_or_default();
        Self { name, previous: processor_times(), temperature: TemperatureCounter::open() }
    }

    pub fn sample(&mut self) -> Cpu {
        let current = processor_times();
        let per_core: Vec<f32> = current
            .iter()
            .zip(&self.previous)
            .map(|(now, before)| {
                let total = (now.kernel - before.kernel) + (now.user - before.user);
                let idle = now.idle - before.idle;
                if total <= 0 { 0.0 } else { ((total - idle) as f64 / total as f64 * 100.0).clamp(0.0, 100.0) as f32 }
            })
            .collect();
        self.previous = current;
        let load = if per_core.is_empty() { 0.0 } else { per_core.iter().sum::<f32>() / per_core.len() as f32 };
        Cpu {
            name: self.name.clone(),
            logical_cores: per_core.len(),
            load,
            per_core,
            temperature: self.temperature.as_mut().and_then(TemperatureCounter::read),
        }
    }
}

// Fehlt im Paket `windows`. Wie `NtQuerySystemInformation`, aber mit
// wählbarer Prozessorgruppe.
windows_core::link!("ntdll.dll" "system" fn NtQuerySystemInformationEx(
    class: i32, input: *const u16, input_length: u32, output: *mut ProcessorTimes, output_length: u32, returned: *mut u32
) -> i32);

/// Zeiten aller logischen Kerne. Windows fasst je bis zu 64 zu einer Gruppe
/// zusammen und liefert immer nur eine davon.
fn processor_times() -> Vec<ProcessorTimes> {
    const GROUP_SIZE: usize = 64;
    let groups = unsafe { GetActiveProcessorGroupCount() };
    (0..groups)
        .flat_map(|group| {
            let mut buffer = vec![ProcessorTimes::default(); GROUP_SIZE];
            let mut returned = 0u32;
            let status = unsafe {
                NtQuerySystemInformationEx(
                    SystemProcessorPerformanceInformation.0,
                    &group,
                    size_of::<u16>() as u32,
                    buffer.as_mut_ptr(),
                    (GROUP_SIZE * size_of::<ProcessorTimes>()) as u32,
                    &mut returned,
                )
            };
            buffer.truncate(if status >= 0 { returned as usize / size_of::<ProcessorTimes>() } else { 0 });
            buffer
        })
        .collect()
}

/// ACPI-Temperaturzone. Viele Mainboards melden hier nichts; dann bleibt die
/// Anzeige verborgen.
struct TemperatureCounter {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl TemperatureCounter {
    fn open() -> Option<Self> {
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }
            let mut counter = PDH_HCOUNTER::default();
            let path = w!("\\Thermal Zone Information(*)\\High Precision Temperature");
            if PdhAddEnglishCounterW(query, path, 0, &mut counter) != 0 {
                PdhCloseQuery(query);
                return None;
            }
            Some(Self { query, counter })
        }
    }

    fn read(&mut self) -> Option<f32> {
        // Zehntel-Kelvin; die höchste Zone zählt.
        let hottest = unsafe { read_counter_array(self.query, self.counter) }?
            .into_iter()
            .map(|(_, value)| value)
            .fold(f64::MIN, f64::max);
        let celsius = (hottest / 10.0 - 273.15) as f32;
        (celsius > 0.0 && celsius <= 125.0).then_some(celsius)
    }
}

impl Drop for TemperatureCounter {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// Sammelt und liest einen Zähler mit mehreren Instanzen als (Name, Wert).
///
/// # Safety
/// `query` und `counter` müssen gültige, offene PDH-Handles sein.
pub unsafe fn read_counter_array(query: PDH_HQUERY, counter: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
    unsafe {
        if PdhCollectQueryData(query) != 0 {
            return None;
        }
        let (mut size, mut count) = (0u32, 0u32);
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None) != PDH_MORE_DATA {
            return None;
        }
        // u64-Puffer, damit die Einträge richtig ausgerichtet sind.
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items)) != 0 {
            return None;
        }
        let entries = std::slice::from_raw_parts(items, count as usize);
        Some(
            entries
                .iter()
                .map(|item| (item.szName.to_string().unwrap_or_default(), item.FmtValue.Anonymous.doubleValue))
                .collect(),
        )
    }
}

pub fn memory() -> Memory {
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut status) }.is_err() {
        return Memory::default();
    }
    Memory { total: status.ullTotalPhys, available: status.ullAvailPhys }
}

/// Schnittstelle mit der Standardroute und ihre Datenraten.
#[derive(Default)]
pub struct NetworkSampler {
    previous: Option<(u32, Instant, u64, u64)>,
}

impl NetworkSampler {
    pub fn sample(&mut self) -> Option<Network> {
        const ETHERNET: u32 = 6;
        const WIRELESS: u32 = 71;
        let mut index = 0u32;
        // Route nach 1.1.1.1 in Netzwerk-Byte-Reihenfolge.
        if unsafe { GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut index) } != 0 {
            self.previous = None;
            return None;
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: index, ..Default::default() };
        if unsafe { GetIfEntry2(&mut row) }.is_err() {
            self.previous = None;
            return None;
        }
        let now = Instant::now();
        let rates = self.previous.and_then(|(old_index, at, received, sent)| {
            let seconds = now.duration_since(at).as_secs_f64();
            // Adapterwechsel oder lange Pause (Ruhezustand) ergeben keine Rate.
            (old_index == index && seconds > 0.0 && seconds < 90.0).then(|| {
                (
                    row.InOctets.saturating_sub(received) as f64 / seconds,
                    row.OutOctets.saturating_sub(sent) as f64 / seconds,
                )
            })
        });
        self.previous = Some((index, now, row.InOctets, row.OutOctets));
        Some(Network {
            interface: from_wide(&row.Alias),
            kind: match row.Type {
                ETHERNET => LinkKind::Lan,
                WIRELESS => LinkKind::Wlan,
                _ => LinkKind::Other,
            },
            received_per_second: rates.map(|(received, _)| received),
            sent_per_second: rates.map(|(_, sent)| sent),
        })
    }
}

/// Antwortzeit von 1.1.1.1 in Millisekunden.
pub fn ping() -> Option<u32> {
    const TIMEOUT_MILLISECONDS: u32 = 2000;
    let payload = [0u8; 8];
    let mut reply = [0u64; 32];
    unsafe {
        let handle = IcmpCreateFile().ok()?;
        let replies = IcmpSendEcho(
            handle,
            u32::from_ne_bytes([1, 1, 1, 1]),
            payload.as_ptr().cast(),
            payload.len() as u16,
            None,
            reply.as_mut_ptr().cast(),
            size_of_val(&reply) as u32,
            TIMEOUT_MILLISECONDS,
        );
        let _ = IcmpCloseHandle(handle);
        let echo = &*reply.as_ptr().cast::<ICMP_ECHO_REPLY>();
        (replies > 0 && echo.Status == 0).then_some(echo.RoundTripTime)
    }
}

/// Feste Platten, Wechseldatenträger und Netzlaufwerke mit Medium.
pub fn disks() -> Vec<Disk> {
    const REMOVABLE: u32 = 2;
    const FIXED: u32 = 3;
    const REMOTE: u32 = 4;
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|bit| mask & (1 << bit) != 0)
        .filter_map(|bit| {
            let mount = format!("{}:", (b'A' + bit) as char);
            let root = wide(format!("{mount}\\"));
            let kind = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
            if ![REMOVABLE, FIXED, REMOTE].contains(&kind) {
                return None;
            }
            let (mut total, mut free) = (0u64, 0u64);
            unsafe { GetDiskFreeSpaceExW(PCWSTR(root.as_ptr()), None, Some(&mut total), Some(&mut free)) }.ok()?;
            (total > 0).then_some(Disk { mount, total, free })
        })
        .collect()
}

/// Akku des Computers und verbundener Bluetooth-Geräte.
pub fn batteries() -> Vec<DeviceBattery> {
    system_battery().into_iter().chain(bluetooth::batteries()).collect()
}

fn system_battery() -> Option<DeviceBattery> {
    const NO_SYSTEM_BATTERY: u8 = 128;
    const CHARGING: u8 = 8;
    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) }.is_err()
        || status.BatteryFlag == 255
        || status.BatteryFlag & NO_SYSTEM_BATTERY != 0
        || status.BatteryLifePercent > 100
    {
        return None;
    }
    Some(DeviceBattery {
        name: "Systemakku".into(),
        percent: status.BatteryLifePercent,
        charging: status.BatteryFlag & CHARGING != 0,
    })
}

pub fn system_info() -> SystemInfo {
    let version_key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let read = |name| registry::read_string(registry::Root::LocalMachine, version_key, name).unwrap_or_default();
    let build = read("CurrentBuildNumber");
    let mut product = read("ProductName");
    // Windows 11 nennt sich in der Registry noch "Windows 10".
    if build.parse::<u32>().is_ok_and(|number| number >= 22000) {
        product = product.replace("Windows 10", "Windows 11");
    }
    let mut host = [0u16; 256];
    let mut length = host.len() as u32;
    let _ = unsafe { GetComputerNameExW(ComputerNameDnsHostname, Some(PWSTR(host.as_mut_ptr())), &mut length) };
    let mut info = SYSTEM_INFO::default();
    unsafe { GetNativeSystemInfo(&mut info) };
    let architecture = match unsafe { info.Anonymous.Anonymous.wProcessorArchitecture } {
        PROCESSOR_ARCHITECTURE_AMD64 => "x64",
        PROCESSOR_ARCHITECTURE_ARM64 => "arm64",
        _ => "x86",
    };
    SystemInfo {
        host_name: from_wide(&host),
        os_name: if product.starts_with("Microsoft") { product } else { format!("Microsoft {product}") },
        os_version: format!("10.0.{build}"),
        architecture: architecture.into(),
        uptime_seconds: uptime_seconds(),
    }
}

/// Ortszeit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LocalTime {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    /// 0 = Sonntag
    pub weekday: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub millisecond: u16,
}

pub fn local_time() -> LocalTime {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    LocalTime {
        year: now.wYear,
        month: now.wMonth,
        day: now.wDay,
        weekday: now.wDayOfWeek,
        hour: now.wHour,
        minute: now.wMinute,
        second: now.wSecond,
        millisecond: now.wMilliseconds,
    }
}

pub fn uptime_seconds() -> u64 {
    unsafe { GetTickCount64() / 1000 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_real_values_from_this_machine() {
        let mut cpu = CpuSampler::new();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let sample = cpu.sample();
        assert!(!sample.name.is_empty());
        assert_eq!(sample.logical_cores, std::thread::available_parallelism().unwrap().get());
        assert!((0.0..=100.0).contains(&sample.load));

        let memory = memory();
        assert!(memory.total > memory.available && memory.available > 0);
        assert!(disks().iter().any(|disk| disk.mount == "C:"));
        assert!(system_info().os_name.contains("Windows"));
    }

    #[test]
    fn network_rate_needs_two_samples() {
        let mut sampler = NetworkSampler::default();
        if let Some(first) = sampler.sample() {
            assert!(first.received_per_second.is_none());
            std::thread::sleep(std::time::Duration::from_millis(100));
            assert!(sampler.sample().unwrap().received_per_second.is_some());
        }
    }
}
