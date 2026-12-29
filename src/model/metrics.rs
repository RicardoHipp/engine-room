//! Die gemessenen Werte, so wie die Oberfläche sie anzeigt. Bytes sind immer
//! Bytes, Temperaturen Grad Celsius, Takte MHz.

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Cpu {
    pub name: String,
    pub logical_cores: usize,
    pub load: f32,
    pub per_core: Vec<f32>,
    pub temperature: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Memory {
    pub total: u64,
    pub available: u64,
}

impl Memory {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.available)
    }

    pub fn used_percent(&self) -> f32 {
        if self.total == 0 { 0.0 } else { (self.used() as f64 / self.total as f64 * 100.0) as f32 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum LinkKind {
    Lan,
    Wlan,
    Other,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Network {
    pub interface: String,
    pub kind: LinkKind,
    /// Bytes pro Sekunde; `None`, solange erst eine Messung vorliegt.
    pub received_per_second: Option<f64>,
    pub sent_per_second: Option<f64>,
}

/// Anteil eines Programms an der ganzen Prozessorleistung.
#[derive(Clone, Debug, serde::Serialize)]
pub struct AppLoad {
    pub name: String,
    pub percent: f32,
}

/// Netzwerkverkehr eines Programms in Bytes pro Sekunde.
#[derive(Clone, Debug, serde::Serialize)]
pub struct AppTraffic {
    pub name: String,
    pub received_per_second: f64,
    pub sent_per_second: f64,
}

impl AppTraffic {
    pub fn total(&self) -> f64 {
        self.received_per_second + self.sent_per_second
    }
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Gpu {
    pub vendor: String,
    pub model: String,
    pub load: Option<f32>,
    pub temperature: Option<f32>,
    pub memory_used: Option<u64>,
    pub memory_total: Option<u64>,
    pub core_clock: Option<u32>,
    pub memory_clock: Option<u32>,
}

impl Gpu {
    pub fn is_virtual(&self) -> bool {
        let name = format!("{} {}", self.vendor, self.model).to_lowercase();
        [
            "meta virtual",
            "virtual display",
            "basic render",
            "basic display",
            "indirect display",
            "remote display",
            "mirage",
            "spacedesk",
        ]
        .iter()
        .any(|marker| name.contains(marker))
    }

    pub fn vram_percent(&self) -> Option<f64> {
        let total = self.memory_total.filter(|&total| total > 0)?;
        Some(self.memory_used? as f64 / total as f64 * 100.0)
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Disk {
    pub mount: String,
    pub total: u64,
    pub free: u64,
}

impl Disk {
    pub fn used_percent(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.total.saturating_sub(self.free) as f64 / self.total as f64 * 100.0) as f32
        }
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct DeviceBattery {
    pub name: String,
    pub percent: u8,
    pub charging: bool,
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct SystemInfo {
    pub host_name: String,
    /// z. B. "Microsoft Windows 11 Pro"
    pub os_name: String,
    pub os_version: String,
    pub architecture: String,
    pub uptime_seconds: u64,
}

/// Alles, was regelmäßig neu gemessen wird.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Snapshot {
    pub cpu: Cpu,
    /// Programme mit der höchsten Prozessorlast; `None`, wenn nicht gemessen wird.
    pub top_load: Option<Vec<AppLoad>>,
    pub memory: Memory,
    pub network: Option<Network>,
    /// Programme mit dem meisten Verkehr; `None`, wenn nicht gemessen wird.
    pub top_traffic: Option<Vec<AppTraffic>>,
    pub ping_milliseconds: Option<u32>,
    pub gpus: Vec<Gpu>,
    pub disks: Vec<Disk>,
    pub batteries: Vec<DeviceBattery>,
    pub system: SystemInfo,
}

/// Verlauf eines Messwerts für das Diagramm.
#[derive(Default)]
pub struct History {
    samples: std::collections::VecDeque<f32>,
}

impl History {
    pub const LIMIT: usize = 90;

    pub fn push(&mut self, value: f32) {
        if !value.is_finite() {
            return;
        }
        if self.samples.len() == Self::LIMIT {
            self.samples.pop_front();
        }
        self.samples.push_back(value);
    }

    pub fn samples(&self) -> impl ExactSizeIterator<Item = f32> + '_ {
        self.samples.iter().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_keeps_only_the_newest_values() {
        let mut history = History::default();
        for value in 0..200 {
            history.push(value as f32);
        }
        history.push(f32::NAN);
        assert_eq!(history.samples().len(), History::LIMIT);
        assert_eq!(history.samples().next(), Some(110.0));
    }
}
