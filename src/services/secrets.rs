//! Verschlüsselte JSON-Datei, lesbar nur mit dem Windows-Benutzerkonto.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::platform::dpapi;

#[derive(Clone)]
pub struct SecretFile {
    path: PathBuf,
}

impl SecretFile {
    pub fn new(data_directory: &Path, name: &str) -> Self {
        Self { path: data_directory.join(name) }
    }

    /// Fehlende Datei ergibt den Standardwert, eine unlesbare einen Fehler,
    /// damit sie nicht versehentlich überschrieben wird.
    pub fn load<T: DeserializeOwned + Default>(&self) -> Result<T, String> {
        let sealed = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(T::default()),
            Err(error) => return Err(error.to_string()),
        };
        let plain = dpapi::unprotect(&sealed)
            .map_err(|_| "Die lokal verschlüsselten Daten konnten nicht gelesen werden.".to_string())?;
        serde_json::from_slice(&plain).map_err(|error| error.to_string())
    }

    pub fn save<T: Serialize>(&self, value: &T) -> Result<(), String> {
        let plain = serde_json::to_vec(value).map_err(|error| error.to_string())?;
        let sealed = dpapi::protect(&plain)?;
        let temporary = self.path.with_extension("tmp");
        std::fs::write(&temporary, sealed).map_err(|error| error.to_string())?;
        std::fs::rename(&temporary, &self.path).map_err(|error| error.to_string())
    }

    pub fn delete(&self) -> Result<(), String> {
        match std::fs::remove_file(&self.path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        }
    }
}
