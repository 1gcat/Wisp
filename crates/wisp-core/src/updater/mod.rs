//! Version update checker and upgrade orchestration state machine.
//!
//! Inspired by `Hare`:
//! - Checks static HTTPS `latest.json` on GitHub Releases CDN (no GitHub API quota burn).
//! - Installed builds support streaming download -> SHA-256 verification -> silent Inno Setup handoff.
//! - Portable builds surface the release & direct portable archive/release link for manual upgrade.

pub mod download;
pub mod manifest;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::{Mutex, RwLock};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use crate::paths::InstallKind;

use self::download::{DownloadError, default_update_dir, download_verified_installer};
use self::manifest::{
    DEFAULT_MANIFEST_URL, ManifestCheckOutcome, evaluate_manifest_with_url_policy,
    fetch_latest_manifest,
};

/// Resolves the normalized Windows release architecture label (`x64` / `arm64`).
#[must_use]
pub const fn current_arch_label() -> Option<&'static str> {
    if cfg!(target_arch = "x86_64") {
        Some("x64")
    } else if cfg!(target_arch = "aarch64") {
        Some("arm64")
    } else {
        None
    }
}

/// Validated Windows Inno Setup installer asset metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallerAsset {
    pub name: String,
    pub download_url: String,
    pub size: u64,
    pub sha256: String,
}

/// Discovered newer stable release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag_name: String,
    pub release_url: String,
    pub published_at: Option<String>,
    pub notes: String,
    /// `Some` only on `WindowsInstaller` when the matching setup asset passed all security checks.
    pub installer_asset: Option<InstallerAsset>,
    /// Optional direct portable archive URL when running as `WindowsPortable`.
    pub portable_download_url: Option<String>,
}

impl ReleaseInfo {
    /// Best URL to open in a browser for manual / portable upgrades.
    #[must_use]
    pub fn preferred_manual_url(&self) -> &str {
        self.portable_download_url
            .as_deref()
            .unwrap_or(&self.release_url)
    }
}

/// Stage where an update workflow failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateFailureStage {
    Check,
    Download,
    Install,
}

/// Single-authority update state machine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate {
        checked_at_ms: u64,
    },
    Available(ReleaseInfo),
    Downloading {
        release: ReleaseInfo,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
    },
    Installing {
        release: ReleaseInfo,
    },
    Failed {
        stage: UpdateFailureStage,
        message: String,
        release: Option<ReleaseInfo>,
    },
}

/// Origin of an update check (determines failure visibility).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckTrigger {
    /// Silent background startup check: errors quietly reset to `Idle`.
    Startup,
    /// User-initiated check: errors transition to `Failed(Check)`.
    Manual,
}

/// Result returned when an installed update download finishes and is ready for OS handoff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedInstall {
    pub release: ReleaseInfo,
    pub installer_path: PathBuf,
    pub ready_signal_path: PathBuf,
    pub installer_args: Vec<String>,
}

/// Update check & download state machine manager.
pub struct UpdateManager {
    current_version: String,
    install_kind: InstallKind,
    arch_label: Option<&'static str>,
    manifest_urls: Vec<String>,
    update_dir: PathBuf,
    allow_loopback_http: bool,
    client: reqwest::Client,
    state: RwLock<UpdateState>,
    download_cancel: Mutex<Option<CancellationToken>>,
}

impl Default for UpdateManager {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateManager {
    /// Creates the production update manager pointing at GitHub Releases `latest.json`.
    #[must_use]
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .https_only(true)
            .build()
            .expect("build https-only reqwest client");
        Self {
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            install_kind: InstallKind::current(),
            arch_label: current_arch_label(),
            manifest_urls: vec![DEFAULT_MANIFEST_URL.to_string()],
            update_dir: default_update_dir(),
            allow_loopback_http: false,
            client,
            state: RwLock::new(UpdateState::Idle),
            download_cancel: Mutex::new(None),
        }
    }

    /// Creates a test-configured update manager permitting loopback HTTP endpoints.
    #[must_use]
    pub fn new_for_test(
        current_version: &str,
        install_kind: InstallKind,
        arch_label: Option<&'static str>,
        manifest_urls: Vec<String>,
        update_dir: PathBuf,
    ) -> Self {
        Self {
            current_version: current_version.to_string(),
            install_kind,
            arch_label,
            manifest_urls,
            update_dir,
            allow_loopback_http: true,
            client: reqwest::Client::new(),
            state: RwLock::new(UpdateState::Idle),
            download_cancel: Mutex::new(None),
        }
    }

    /// Returns a cloned snapshot of the current update state.
    #[must_use]
    pub fn snapshot(&self) -> UpdateState {
        self.state.read().clone()
    }

    #[must_use]
    pub const fn install_kind(&self) -> InstallKind {
        self.install_kind
    }

    #[must_use]
    pub fn current_version(&self) -> &str {
        &self.current_version
    }

    #[must_use]
    pub fn has_available_update(&self) -> bool {
        matches!(
            *self.state.read(),
            UpdateState::Available(_)
                | UpdateState::Downloading { .. }
                | UpdateState::Installing { .. }
                | UpdateState::Failed {
                    release: Some(_),
                    ..
                }
        )
    }

    /// Runs an async update check, updating internal state safely with re-entrancy guards.
    pub async fn check_now(&self, trigger: CheckTrigger) -> UpdateState {
        {
            let mut guard = self.state.write();
            if trigger == CheckTrigger::Startup && !matches!(*guard, UpdateState::Idle) {
                return guard.clone();
            }
            if matches!(
                *guard,
                UpdateState::Checking
                    | UpdateState::Downloading { .. }
                    | UpdateState::Installing { .. }
            ) {
                return guard.clone();
            }
            *guard = UpdateState::Checking;
        }

        let outcome =
            fetch_latest_manifest(&self.client, &self.manifest_urls, &self.current_version)
                .await
                .and_then(|manifest| {
                    evaluate_manifest_with_url_policy(
                        &manifest,
                        &self.current_version,
                        self.install_kind,
                        self.arch_label,
                        self.allow_loopback_http,
                    )
                });

        let next_state = match outcome {
            Ok(ManifestCheckOutcome::UpToDate) => {
                info!(current = %self.current_version, "update check complete: up to date");
                UpdateState::UpToDate {
                    checked_at_ms: unix_now_ms(),
                }
            }
            Ok(ManifestCheckOutcome::Available(release)) => {
                info!(
                    current = %self.current_version,
                    latest = %release.version,
                    kind = ?self.install_kind,
                    "new stable version available"
                );
                UpdateState::Available(*release)
            }
            Err(error) => {
                warn!(trigger = ?trigger, error = %error, "update check failed");
                match trigger {
                    CheckTrigger::Startup => UpdateState::Idle,
                    CheckTrigger::Manual => UpdateState::Failed {
                        stage: UpdateFailureStage::Check,
                        message: error,
                        release: None,
                    },
                }
            }
        };

        *self.state.write() = next_state.clone();
        next_state
    }

    /// Downloads and verifies the Windows installer, transitioning through `Downloading` -> `Installing`.
    /// Calls `on_state_change` whenever progress or state transitions occur so UI can repaint.
    pub async fn download_for_install<F>(&self, mut on_state_change: F) -> Option<PreparedInstall>
    where
        F: FnMut(),
    {
        if !self.install_kind.supports_auto_install() {
            return None;
        }

        let (release, asset) = {
            let mut guard = self.state.write();
            let candidate = match &*guard {
                UpdateState::Available(r) => Some(r.clone()),
                UpdateState::Failed {
                    release: Some(r), ..
                } => Some(r.clone()),
                _ => None,
            }?;
            let asset = candidate.installer_asset.clone()?;
            *guard = UpdateState::Downloading {
                release: candidate.clone(),
                downloaded_bytes: 0,
                total_bytes: Some(asset.size),
            };
            (candidate, asset)
        };
        on_state_change();

        let cancel = CancellationToken::new();
        *self.download_cancel.lock() = Some(cancel.clone());

        let result = download_verified_installer(
            &self.client,
            &asset,
            &self.update_dir,
            cancel,
            |progress| {
                *self.state.write() = UpdateState::Downloading {
                    release: release.clone(),
                    downloaded_bytes: progress.downloaded_bytes,
                    total_bytes: progress.total_bytes,
                };
                on_state_change();
            },
        )
        .await;

        *self.download_cancel.lock() = None;

        let installer_path = match result {
            Ok(path) => path,
            Err(DownloadError::Cancelled) => {
                info!(version = %release.version, "installer download cancelled by user");
                *self.state.write() = UpdateState::Available(release);
                on_state_change();
                return None;
            }
            Err(err) => {
                warn!(version = %release.version, error = %err, "installer download failed");
                *self.state.write() = UpdateState::Failed {
                    stage: UpdateFailureStage::Download,
                    message: err.to_string(),
                    release: Some(release),
                };
                on_state_change();
                return None;
            }
        };

        *self.state.write() = UpdateState::Installing {
            release: release.clone(),
        };
        on_state_change();

        let pid = std::process::id();
        let ready_signal_path = self
            .update_dir
            .join(format!("ready-{pid}-{}.sig", uuid::Uuid::new_v4()));
        let installer_args = vec![
            "/SILENT".to_string(),
            "/CLOSEAPPLICATIONS".to_string(),
            "/NORESTART".to_string(),
            "/RELAUNCH".to_string(),
            format!("/WISP_READY_FILE={}", ready_signal_path.display()),
            format!("/WISP_PID={pid}"),
        ];

        Some(PreparedInstall {
            release,
            installer_path,
            ready_signal_path,
            installer_args,
        })
    }

    /// Transitions state after installer handoff was cancelled by user (e.g. UAC declined).
    pub fn mark_install_cancelled(&self, release: ReleaseInfo) {
        *self.state.write() = UpdateState::Available(release);
    }

    /// Transitions state when launching the installer failed.
    pub fn mark_install_failed(&self, release: ReleaseInfo, message: String) {
        *self.state.write() = UpdateState::Failed {
            stage: UpdateFailureStage::Install,
            message,
            release: Some(release),
        };
    }

    /// Cancels an active download if one is running.
    pub fn cancel_download(&self) {
        if let Some(token) = self.download_cancel.lock().as_ref() {
            token.cancel();
        }
    }
}

fn unix_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
