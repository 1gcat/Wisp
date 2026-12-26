//! Persistent TOML configuration with atomic writes and corrupt-file recovery.

use std::io::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tracing::warn;

use crate::model::{
    CpuTempProviderPref, LanguagePreference, TemperatureUnit, ThemePreference, TrayMetricMode,
    TrayStyleId,
};

pub const CONFIG_SCHEMA_VERSION: u32 = 1;
pub const MIN_POLL_INTERVAL_MS: u64 = 250;
pub const MAX_POLL_INTERVAL_MS: u64 = 10_000;
pub const DEFAULT_POLL_INTERVAL_MS: u64 = 1_000;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to serialize configuration: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("configuration I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Persisted user configuration stored at `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WispConfig {
    pub schema_version: u32,
    pub language: LanguagePreference,
    pub theme: ThemePreference,
    pub tray_style: TrayStyleId,
    pub tray_metric_mode: TrayMetricMode,
    pub temperature_unit: TemperatureUnit,
    pub poll_interval_ms: u64,
    pub cpu_temp_provider: CpuTempProviderPref,
    pub selected_gpu_id: Option<String>,
    pub check_updates_on_startup: bool,
    pub start_with_windows: bool,
    pub start_minimized: bool,
    pub close_to_tray: bool,
}

impl Default for WispConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            language: LanguagePreference::System,
            theme: ThemePreference::System,
            tray_style: TrayStyleId::WispFlame,
            tray_metric_mode: TrayMetricMode::CpuAndGpu,
            temperature_unit: TemperatureUnit::Celsius,
            poll_interval_ms: DEFAULT_POLL_INTERVAL_MS,
            cpu_temp_provider: CpuTempProviderPref::Auto,
            selected_gpu_id: None,
            check_updates_on_startup: true,
            start_with_windows: false,
            start_minimized: false,
            close_to_tray: true,
        }
    }
}

impl WispConfig {
    /// Clamps numeric fields and normalizes invariants after deserialization or edit.
    pub fn sanitize(&mut self) {
        self.schema_version = CONFIG_SCHEMA_VERSION;
        self.poll_interval_ms = self
            .poll_interval_ms
            .clamp(MIN_POLL_INTERVAL_MS, MAX_POLL_INTERVAL_MS);
        if let Some(id) = &self.selected_gpu_id
            && id.trim().is_empty()
        {
            self.selected_gpu_id = None;
        }
    }

    /// Loads `config.toml`, falling back cleanly to defaults if missing or corrupt.
    /// When corrupt, preserves the bad file as `config.corrupt.toml` so user edits are not lost.
    #[optimize(size)]
    #[must_use]
    pub fn load_or_default(path: &Path) -> Self {
        let raw = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(err) => {
                warn!(path = %path.display(), error = %err, "failed to read config.toml; using defaults");
                return Self::default();
            }
        };

        match toml::from_str::<Self>(&raw) {
            Ok(mut cfg) => {
                cfg.sanitize();
                cfg
            }
            Err(err) => {
                warn!(path = %path.display(), error = %err, "corrupt config.toml detected; backing up and restoring defaults");
                let backup = path.with_file_name("config.corrupt.toml");
                let _ = std::fs::copy(path, &backup);
                Self::default()
            }
        }
    }

    /// Writes `config.toml` atomically (temp file + flush/sync + rename) to avoid partial writes.
    pub fn save_atomic(&self, path: &Path) -> Result<(), ConfigError> {
        let mut normalized = self.clone();
        normalized.sanitize();

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let content = toml::to_string_pretty(&normalized)?;
        let tmp_path = path.with_extension("toml.tmp");
        {
            let mut file = std::fs::File::create(&tmp_path)?;
            file.write_all(content.as_bytes())?;
            file.sync_all()?;
        }

        if path.exists() {
            // Windows `std::fs::rename` replaces existing target atomically via MoveFileExW,
            // but fall back to remove+rename if antivirus briefly holds a lock.
            if let Err(first_err) = std::fs::rename(&tmp_path, path) {
                let _ = std::fs::remove_file(path);
                if let Err(second_err) = std::fs::rename(&tmp_path, path) {
                    let _ = std::fs::remove_file(&tmp_path);
                    return Err(ConfigError::Io(second_err).into_or(first_err));
                }
            }
        } else {
            std::fs::rename(&tmp_path, path)?;
        }

        Ok(())
    }
}

impl ConfigError {
    fn into_or(self, _fallback: std::io::Error) -> Self {
        self
    }
}
