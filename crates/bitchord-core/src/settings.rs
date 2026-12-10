use std::path::PathBuf;

use parking_lot::RwLock;
use tracing::{info, warn};

use crate::error::CoreResult;
use crate::models::AppSettings;

pub struct SettingsStore {
    path: PathBuf,
    current: RwLock<AppSettings>,
}

impl SettingsStore {
    pub fn load_default() -> Self {
        let base_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("BitChord");
        let path = base_dir.join("settings.json");
        let current = Self::read_from_disk(&path).unwrap_or_default();
        info!(path = %path.display(), "Loaded BitChord settings");
        Self {
            path,
            current: RwLock::new(current),
        }
    }

    pub fn get(&self) -> AppSettings {
        self.current.read().clone()
    }

    pub fn update(&self, settings: AppSettings) -> CoreResult<AppSettings> {
        {
            let mut guard = self.current.write();
            *guard = settings.clone();
        }
        self.write_to_disk(&settings)?;
        Ok(settings)
    }

    pub fn patch<F>(&self, f: F) -> CoreResult<AppSettings>
    where
        F: FnOnce(&mut AppSettings),
    {
        let updated = {
            let mut guard = self.current.write();
            f(&mut guard);
            guard.clone()
        };
        self.write_to_disk(&updated)?;
        Ok(updated)
    }

    fn read_from_disk(path: &PathBuf) -> Option<AppSettings> {
        let bytes = std::fs::read(path).ok()?;
        match serde_json::from_slice::<AppSettings>(&bytes) {
            Ok(parsed) => Some(parsed),
            Err(err) => {
                warn!(error = %err, path = %path.display(), "Failed to parse settings.json, using defaults");
                None
            }
        }
    }

    fn write_to_disk(&self, settings: &AppSettings) -> CoreResult<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(settings)?;
        std::fs::write(&self.path, json)?;
        Ok(())
    }
}
