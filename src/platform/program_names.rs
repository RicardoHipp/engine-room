//! Namen von Programmen, wie sie auch der Task-Manager zeigt.

use std::collections::HashMap;

use super::processes;

/// Eigene Namen, die sich übersetzen lassen.
pub const WINDOWS_SERVICES: &str = "Windows-Dienste";
pub const CLOSED_PROGRAM: &str = "Beendetes Programm";

const SYSTEM_PROCESS: u32 = 4;

/// Merkt sich den Anzeigenamen je Programmdatei.
#[derive(Default)]
pub struct ProgramNames {
    by_path: HashMap<String, String>,
}

impl ProgramNames {
    /// `file_name` springt ein, wenn der Pfad geschützt ist, etwa bei Diensten.
    pub fn of(&mut self, process: u32, file_name: impl FnOnce() -> Option<String>) -> String {
        if process == SYSTEM_PROCESS {
            return "Windows".into();
        }
        let Some(path) = processes::path_of(process).or_else(file_name) else {
            return CLOSED_PROGRAM.into();
        };
        let name = self.by_path.entry(path).or_insert_with_key(|path| {
            let file = path.rsplit('\\').next().unwrap_or(path);
            if file.eq_ignore_ascii_case("svchost.exe") {
                return WINDOWS_SERVICES.into();
            }
            processes::description_of(path).unwrap_or_else(|| file.trim_end_matches(".exe").to_string())
        });
        name.clone()
    }
}
