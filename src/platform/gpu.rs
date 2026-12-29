//! Grafikkarten: Liste über DXGI, Messwerte über NVML (NVIDIA) und sonst über
//! die Windows-Leistungsindikatoren.

use std::collections::HashMap;

use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};
use windows::Win32::System::Performance::{
    PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW, PdhCloseQuery, PdhOpenQueryW,
};
use windows::core::{PCWSTR, w};

use super::from_wide;
use super::sensors::read_counter_array;
use crate::model::metrics::Gpu;

struct Adapter {
    model: String,
    vendor: &'static str,
    dedicated_memory: u64,
    /// Teil der Instanznamen in den Leistungsindikatoren.
    luid_tag: String,
}

/// Auslastung und Speicher aller Adapter ohne NVML.
struct Counters {
    query: PDH_HQUERY,
    engine: PDH_HCOUNTER,
    memory: PDH_HCOUNTER,
}

impl Counters {
    fn open() -> Option<Self> {
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }
            let (mut engine, mut memory) = (PDH_HCOUNTER::default(), PDH_HCOUNTER::default());
            let engine_path = w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage");
            let memory_path = w!("\\GPU Adapter Memory(*)\\Dedicated Usage");
            if PdhAddEnglishCounterW(query, engine_path, 0, &mut engine) != 0
                || PdhAddEnglishCounterW(query, memory_path, 0, &mut memory) != 0
            {
                PdhCloseQuery(query);
                return None;
            }
            Some(Self { query, engine, memory })
        }
    }

    /// Je Adapter-Kennung die Summe aller Instanzen.
    fn sums(&self, counter: PDH_HCOUNTER) -> HashMap<String, f64> {
        let mut sums = HashMap::new();
        for (name, value) in unsafe { read_counter_array(self.query, counter) }.unwrap_or_default() {
            let name = name.to_lowercase();
            if let Some(start) = name.find("luid_") {
                // "luid_0x00000000_0x0000abcd"
                let tag: String = name[start..].split('_').take(3).collect::<Vec<_>>().join("_");
                *sums.entry(tag).or_insert(0.0) += value;
            }
        }
        sums
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

pub struct GpuSampler {
    adapters: Vec<Adapter>,
    nvml: Option<Nvml>,
    counters: Option<Counters>,
}

impl GpuSampler {
    pub fn new() -> Self {
        let mut adapters = enumerate_adapters();
        let has_nvidia = adapters.iter().any(|a| a.vendor == "NVIDIA");
        let has_other = adapters.iter().any(|a| a.vendor != "NVIDIA");
        let nvml = has_nvidia.then(|| Nvml::init().ok()).flatten();
        // Virtuelle Bildschirme wie spacedesk melden dieselbe Karte bei DXGI
        // mehrfach; NVML kennt die wirkliche Anzahl.
        if let Some(count) = nvml.as_ref().and_then(|nvml| nvml.device_count().ok()) {
            keep_first_of_vendor(&mut adapters, "NVIDIA", count as usize);
        }
        let counters = (has_other || nvml.is_none()).then(Counters::open).flatten();
        Self { adapters, nvml, counters }
    }

    pub fn sample(&mut self) -> Vec<Gpu> {
        let (load, memory) = match &self.counters {
            Some(counters) => (counters.sums(counters.engine), counters.sums(counters.memory)),
            None => Default::default(),
        };
        let mut nvidia_index = 0;
        self.adapters
            .iter()
            .map(|adapter| {
                let mut gpu = Gpu {
                    vendor: adapter.vendor.into(),
                    model: adapter.model.clone(),
                    memory_total: Some(adapter.dedicated_memory).filter(|&bytes| bytes > 0),
                    ..Gpu::default()
                };
                let device = (adapter.vendor == "NVIDIA")
                    .then(|| {
                        let device = self.nvml.as_ref()?.device_by_index(nvidia_index).ok();
                        nvidia_index += 1;
                        device
                    })
                    .flatten();
                match device {
                    Some(device) => {
                        gpu.load = device.utilization_rates().ok().map(|u| u.gpu as f32);
                        gpu.temperature = device.temperature(TemperatureSensor::Gpu).ok().map(|t| t as f32);
                        if let Ok(info) = device.memory_info() {
                            gpu.memory_used = Some(info.used);
                            gpu.memory_total = Some(info.total);
                        }
                        gpu.core_clock = device.clock_info(Clock::Graphics).ok();
                        gpu.memory_clock = device.clock_info(Clock::Memory).ok();
                    }
                    None => {
                        gpu.load = load.get(&adapter.luid_tag).map(|&v| v.clamp(0.0, 100.0) as f32);
                        gpu.memory_used = memory.get(&adapter.luid_tag).map(|&v| v as u64);
                    }
                }
                gpu
            })
            .collect()
    }
}

fn keep_first_of_vendor(adapters: &mut Vec<Adapter>, vendor: &str, count: usize) {
    let mut seen = 0;
    adapters.retain(|adapter| {
        seen += usize::from(adapter.vendor == vendor);
        adapter.vendor != vendor || seen <= count
    });
}

fn enumerate_adapters() -> Vec<Adapter> {
    let mut adapters = Vec::new();
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return adapters;
    };
    for index in 0.. {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else {
            break;
        };
        let Ok(description) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        if description.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        adapters.push(Adapter {
            model: from_wide(&description.Description).trim().to_string(),
            vendor: match description.VendorId {
                0x10DE => "NVIDIA",
                0x1002 | 0x1022 => "AMD",
                0x8086 => "Intel",
                _ => "",
            },
            dedicated_memory: description.DedicatedVideoMemory as u64,
            luid_tag: format!(
                "luid_0x{:08x}_0x{:08x}",
                description.AdapterLuid.HighPart, description.AdapterLuid.LowPart
            ),
        });
    }
    adapters
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_graphics_card() {
        let mut sampler = GpuSampler::new();
        let gpus = sampler.sample();
        assert!(!gpus.is_empty());
        // Die Rechner bei GitHub haben keine echte Grafikkarte.
        if std::env::var_os("GITHUB_ACTIONS").is_none() {
            assert!(gpus.iter().any(|gpu| !gpu.is_virtual()), "{gpus:?}");
        }
    }
}
