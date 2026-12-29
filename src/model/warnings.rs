//! Systemwarnungen: Grenzwerte und Auswertung.

use std::collections::BTreeMap;

use super::metrics::{Gpu, Snapshot};
use super::settings::WarningSetting;

pub struct WarningDefinition {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub default_threshold: i32,
    pub min_threshold: i32,
    pub max_threshold: i32,
    pub unit: &'static str,
}

const fn definition(
    id: &'static str,
    label: &'static str,
    description: &'static str,
    (default_threshold, min_threshold, max_threshold): (i32, i32, i32),
    unit: &'static str,
) -> WarningDefinition {
    WarningDefinition { id, label, description, default_threshold, min_threshold, max_threshold, unit }
}

pub const DEFINITIONS: [WarningDefinition; 7] = [
    definition("cpuLoad", "CPU-Auslastung", "Hohe Prozessorlast", (90, 50, 100), "%"),
    definition("cpuTemperature", "CPU-Temperatur", "Hohe Prozessortemperatur", (90, 60, 110), "°C"),
    definition("gpuLoad", "GPU-Auslastung", "Hohe Grafikkartenlast", (95, 50, 100), "%"),
    definition("gpuTemperature", "GPU-Temperatur", "Hohe Grafikkartentemperatur", (85, 60, 110), "°C"),
    definition("vramUsage", "VRAM-Auslastung", "Knapp werdender Grafikspeicher", (90, 50, 100), "%"),
    definition("memoryUsage", "Arbeitsspeicher (RAM)", "Knapp werdender Arbeitsspeicher", (90, 50, 100), "%"),
    definition("diskUsage", "Datenträger", "Fast vollständig belegter Speicherplatz", (90, 50, 100), "%"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Warning {
    pub label: String,
    pub value: f64,
    pub threshold: i32,
    pub unit: &'static str,
}

impl WarningDefinition {
    pub fn is_enabled(&self, settings: &BTreeMap<String, WarningSetting>) -> bool {
        settings.get(self.id).and_then(|setting| setting.enabled) != Some(false)
    }

    pub fn threshold(&self, settings: &BTreeMap<String, WarningSetting>) -> i32 {
        settings
            .get(self.id)
            .and_then(|setting| setting.threshold)
            .filter(|value| value.is_finite())
            .map_or(self.default_threshold, |value| value.round() as i32)
            .clamp(self.min_threshold, self.max_threshold)
    }

    /// Messwerte, die diese Warnung prüft, als (Bezeichnung, Wert).
    fn readings(&self, snapshot: &Snapshot, selected: &[&Gpu]) -> Vec<(String, f64)> {
        let one = |label: &str, value: Option<f64>| value.map(|v| (label.to_string(), v)).into_iter().collect();
        match self.id {
            "cpuLoad" => one("CPU-Auslastung", Some(snapshot.cpu.load.into())),
            "cpuTemperature" => one("CPU-Temperatur", snapshot.cpu.temperature.map(f64::from)),
            "gpuLoad" => selected
                .iter()
                .enumerate()
                .filter_map(|(index, gpu)| Some((format!("GPU {}-Auslastung", index + 1), gpu.load?.into())))
                .collect(),
            "gpuTemperature" => one("GPU-Temperatur", selected.first().and_then(|g| g.temperature).map(f64::from)),
            "vramUsage" => one("VRAM-Auslastung", selected.first().and_then(|g| g.vram_percent())),
            "memoryUsage" => one("RAM-Auslastung", Some(snapshot.memory.used_percent().into())),
            "diskUsage" => snapshot
                .disks
                .iter()
                .map(|disk| (format!("Datenträger {}", disk.mount), disk.used_percent().into()))
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// `selected` sind die angezeigten Grafikkarten.
pub fn active_warnings(
    snapshot: &Snapshot,
    selected: &[&Gpu],
    settings: &BTreeMap<String, WarningSetting>,
) -> Vec<Warning> {
    let mut warnings = Vec::new();
    for definition in DEFINITIONS.iter().filter(|d| d.is_enabled(settings)) {
        let threshold = definition.threshold(settings);
        for (label, value) in definition.readings(snapshot, selected) {
            if value >= f64::from(threshold) {
                warnings.push(Warning { label, value, threshold, unit: definition.unit });
            }
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::metrics::{Disk, Memory};

    fn snapshot() -> Snapshot {
        let mut snapshot = Snapshot::default();
        snapshot.cpu.load = 90.0;
        snapshot.memory = Memory { total: 100, available: 50 };
        snapshot.disks = vec![Disk { mount: "C:".into(), total: 100, free: 5 }];
        snapshot
    }

    #[test]
    fn warns_at_the_threshold_and_respects_disabled() {
        let mut settings = BTreeMap::new();
        let found = active_warnings(&snapshot(), &[], &settings);
        assert_eq!(found.iter().map(|w| w.label.as_str()).collect::<Vec<_>>(), ["CPU-Auslastung", "Datenträger C:"]);
        settings.insert("cpuLoad".into(), WarningSetting { enabled: Some(false), threshold: None });
        settings.insert("diskUsage".into(), WarningSetting { enabled: None, threshold: Some(99.0) });
        assert!(active_warnings(&snapshot(), &[], &settings).is_empty());
    }

    #[test]
    fn threshold_is_clamped() {
        let mut settings = BTreeMap::new();
        settings.insert("cpuLoad".into(), WarningSetting { enabled: None, threshold: Some(3.0) });
        assert_eq!(DEFINITIONS[0].threshold(&settings), 50);
    }

    #[test]
    fn gpu_warnings_use_the_selected_card() {
        let hot = Gpu { temperature: Some(99.0), memory_used: Some(95), memory_total: Some(100), ..Gpu::default() };
        let found = active_warnings(&Snapshot::default(), &[&hot], &BTreeMap::new());
        assert_eq!(found.len(), 2);
    }
}
