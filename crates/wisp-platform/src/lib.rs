//! Windows OS integration services for **Wisp**:
//! - App & taskbar system theme detection and zero-polling registry change monitoring
//! - Current-user sign-in autostart (`HKCU\...\Run`)
//! - Safe URL/folder opening (`ShellExecuteW`) and non-elevated installer handoff

pub mod autostart;
pub mod shell;
pub mod theme;

use thiserror::Error;

/// Errors originating from Windows platform operations.
#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("disallowed URL `{0}`: only http:// and https:// links may be opened")]
    DisallowedUrl(String),
    #[error("Windows shell operation failed for `{target}`: {reason}")]
    ShellFailed { target: String, reason: String },
    #[error("autostart operation failed: {0}")]
    AutostartFailed(String),
    #[error("theme monitor failed: {0}")]
    ThemeMonitorFailed(String),
}
