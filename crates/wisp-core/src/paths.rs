//! Compile-time distribution kind and user data directory resolution.
//!
//! - Installed builds store configuration and logs in `%USERPROFILE%\.Wisp`.
//! - Portable builds (`--features portable`) store configuration and logs in the executable root directory.

use std::path::{Path, PathBuf};

use thiserror::Error;

/// Installed user data folder name inside `%USERPROFILE%`.
pub const INSTALLED_DIR_NAME: &str = ".Wisp";

/// Compile-time distribution mode (single source of truth; never persisted).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    /// Windows Inno Setup installer edition (supports in-app silent upgrade).
    WindowsInstaller,
    /// Windows portable archive (`portable` Cargo feature; opens download link for updates).
    WindowsPortable,
}

impl InstallKind {
    /// Returns the distribution kind baked into this binary at compile time.
    #[must_use]
    pub const fn current() -> Self {
        #[cfg(feature = "portable")]
        {
            Self::WindowsPortable
        }
        #[cfg(not(feature = "portable"))]
        {
            Self::WindowsInstaller
        }
    }

    /// Whether this edition supports one-click in-app installer download and handoff.
    #[must_use]
    pub const fn supports_auto_install(self) -> bool {
        matches!(self, Self::WindowsInstaller)
    }

    /// Whether this edition runs in portable mode.
    #[must_use]
    pub const fn is_portable(self) -> bool {
        matches!(self, Self::WindowsPortable)
    }

    /// Returns the static `latest.json` asset key for the given architecture (`x64` / `arm64`).
    #[must_use]
    pub fn asset_key(self, arch: &str) -> String {
        match self {
            Self::WindowsInstaller => format!("windows-{arch}-installer"),
            Self::WindowsPortable => format!("windows-{arch}-portable"),
        }
    }
}

/// Errors encountered while resolving or initializing application paths.
#[derive(Debug, Error)]
pub enum PathsError {
    #[error("failed to resolve home directory for installed mode")]
    MissingHomeDir,
    #[error("failed to resolve executable directory for portable mode: {0}")]
    MissingExeDir(String),
    #[error("failed to create application directory `{path}`: {source}")]
    CreateDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Canonical filesystem layout for Wisp configuration, logs, and update staging.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub install_kind: InstallKind,
    pub root_dir: PathBuf,
    pub config_file: PathBuf,
    pub logs_dir: PathBuf,
    pub updates_dir: PathBuf,
}

impl AppPaths {
    /// Resolves paths for the current process and compile-time [`InstallKind`].
    #[optimize(size)]
    pub fn resolve() -> Result<Self, PathsError> {
        let kind = InstallKind::current();
        let home_dir = dirs::home_dir().ok_or(PathsError::MissingHomeDir)?;
        let exe_dir = std::env::current_exe()
            .and_then(|p| {
                p.parent()
                    .map(Path::to_path_buf)
                    .ok_or_else(|| std::io::Error::other("executable has no parent directory"))
            })
            .map_err(|e| PathsError::MissingExeDir(e.to_string()))?;
        Ok(Self::resolve_with(kind, &home_dir, &exe_dir))
    }

    /// Pure deterministic path resolver for tests and explicit injection.
    #[must_use]
    pub fn resolve_with(install_kind: InstallKind, home_dir: &Path, exe_dir: &Path) -> Self {
        let root_dir = match install_kind {
            InstallKind::WindowsInstaller => home_dir.join(INSTALLED_DIR_NAME),
            InstallKind::WindowsPortable => exe_dir.to_path_buf(),
        };
        let config_file = root_dir.join("config.toml");
        let logs_dir = root_dir.join("logs");
        let updates_dir = std::env::temp_dir().join("wisp-updates");
        Self {
            install_kind,
            root_dir,
            config_file,
            logs_dir,
            updates_dir,
        }
    }

    /// Creates the data root and logs directories if they do not yet exist.
    pub fn ensure_dirs(&self) -> Result<(), PathsError> {
        for dir in [&self.root_dir, &self.logs_dir] {
            std::fs::create_dir_all(dir).map_err(|source| PathsError::CreateDir {
                path: dir.clone(),
                source,
            })?;
        }
        Ok(())
    }
}
