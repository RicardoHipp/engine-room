//! Prozessorlast je Programm. Die Prozessliste von Windows nennt die Zeiten
//! aller Prozesse auf einmal, auch die der Dienste und ohne besondere Rechte.

use std::collections::HashMap;
use std::time::Instant;

use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::STATUS_INFO_LENGTH_MISMATCH;
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;

use super::program_names::ProgramNames;
use crate::model::metrics::AppLoad;

pub const TOP_COUNT: usize = 5;
/// Darunter stünde nur "0,0 %" da.
const MIN_PERCENT: f32 = 0.05;

struct Process {
    id: u32,
    /// Unterscheidet Prozesse, die nacheinander dieselbe Nummer bekommen.
    created: i64,
    file_name: String,
    /// Rechenzeit in 100 Nanosekunden, über alle Kerne zusammen.
    busy: i64,
}

/// Rechenzeit je Prozess, erkannt an Nummer und Startzeit.
type BusyTimes = HashMap<(u32, i64), i64>;

/// Misst wie [`super::sensors::CpuSampler`] den Unterschied zwischen zwei Aufrufen.
#[derive(Default)]
pub struct AppLoadSampler {
    previous: Option<(Instant, BusyTimes)>,
    names: ProgramNames,
}

impl AppLoadSampler {
    /// Programme mit der höchsten Last; `None` ohne Vergleichswert.
    pub fn sample(&mut self, is_wanted: bool, cores: usize) -> Option<Vec<AppLoad>> {
        if !is_wanted {
            self.previous = None;
            return None;
        }
        let processes = processes()?;
        let busy = processes.iter().map(|process| ((process.id, process.created), process.busy)).collect();
        let (since, before) = self.previous.replace((Instant::now(), busy))?;
        let available = since.elapsed().as_secs_f64() * 1e7 * cores.max(1) as f64;
        let mut apps: HashMap<String, f64> = HashMap::new();
        for process in processes {
            // Neue Prozesse zählen von Anfang an mit.
            let used = process.busy - before.get(&(process.id, process.created)).copied().unwrap_or(0);
            if used > 0 {
                let name = self.names.of(process.id, || Some(process.file_name));
                *apps.entry(name).or_default() += used as f64 / available * 100.0;
            }
        }
        Some(top_apps(apps))
    }
}

fn top_apps(apps: HashMap<String, f64>) -> Vec<AppLoad> {
    let mut apps: Vec<AppLoad> = apps
        .into_iter()
        .map(|(name, percent)| AppLoad { name, percent: percent.min(100.0) as f32 })
        .filter(|app| app.percent >= MIN_PERCENT)
        .collect();
    apps.sort_by(|a, b| b.percent.total_cmp(&a.percent).then_with(|| a.name.cmp(&b.name)));
    apps.truncate(TOP_COUNT);
    apps
}

fn processes() -> Option<Vec<Process>> {
    let mut size = 512 * 1024;
    // u64, damit die Einträge richtig ausgerichtet sind.
    let mut buffer: Vec<u64>;
    loop {
        buffer = vec![0; size / 8];
        let mut needed = 0u32;
        let status = unsafe {
            NtQuerySystemInformation(SystemProcessInformation, buffer.as_mut_ptr().cast(), size as u32, &mut needed)
        };
        if status == STATUS_INFO_LENGTH_MISMATCH {
            // Bis zum nächsten Versuch können Prozesse dazukommen.
            size = (needed as usize).max(size) + 64 * 1024;
            continue;
        }
        if status.is_err() {
            return None;
        }
        break;
    }
    let mut processes = Vec::new();
    let mut entry = buffer.as_ptr().cast::<u8>();
    loop {
        // Windows verkettet die Einträge über ihren Abstand; der letzte hat 0.
        let info = unsafe { &*entry.cast::<SYSTEM_PROCESS_INFORMATION>() };
        let id = info.UniqueProcessId.0 as usize as u32;
        const IDLE_PROCESS: u32 = 0;
        if id != IDLE_PROCESS {
            // Erstellt, Benutzer- und Kernelzeit; in den Windows-Headern nur "reserviert".
            let time =
                |offset: usize| i64::from_le_bytes(info.Reserved1[offset..offset + 8].try_into().expect("acht Bytes"));
            let file_name = unsafe { info.ImageName.Buffer.to_string() }.unwrap_or_default();
            processes.push(Process { id, created: time(24), file_name, busy: time(32) + time(40) });
        }
        if info.NextEntryOffset == 0 {
            return Some(processes);
        }
        entry = unsafe { entry.add(info.NextEntryOffset as usize) };
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn busiest_apps_come_first() {
        let apps = [("a", 1.0), ("b", 9.0), ("c", 0.01), ("d", 5.0), ("e", 7.0), ("f", 2.0), ("g", 3.0)];
        let top = top_apps(apps.map(|(name, percent)| (name.to_string(), percent)).into());
        assert_eq!(top.iter().map(|app| app.name.as_str()).collect::<Vec<_>>(), ["b", "e", "d", "g", "f"]);
    }

    #[test]
    fn a_busy_thread_uses_about_one_core() {
        let own = std::process::id();
        let busy = || processes().unwrap().into_iter().find(|process| process.id == own).unwrap().busy;
        let before = busy();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(400) {
            std::hint::spin_loop();
        }
        let milliseconds = (busy() - before) / 10_000;
        // Andere Tests laufen im selben Prozess mit, ein ausgelasteter PC bremst.
        assert!(milliseconds >= 100, "{milliseconds} ms");
    }

    #[test]
    fn needs_two_measurements_and_forgets_when_unwanted() {
        let mut sampler = AppLoadSampler::default();
        assert!(sampler.sample(true, 4).is_none());
        std::thread::sleep(Duration::from_millis(50));
        assert!(sampler.sample(true, 4).is_some());
        assert!(sampler.sample(false, 4).is_none());
        assert!(sampler.sample(true, 4).is_none());
    }

    /// `cargo test shows_this_pc -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn shows_this_pc() {
        let cores = std::thread::available_parallelism().unwrap().get();
        let mut sampler = AppLoadSampler::default();
        for _ in 0..4 {
            let start = Instant::now();
            let apps = sampler.sample(true, cores);
            println!("{:?} {apps:?}", start.elapsed());
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}
