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

/// Returns the native physical pixel edge length of a Windows system tray icon (`SM_CXSMICON`),
/// clamped to at least 16px.
///
/// Rendering tray artwork directly at this size lets `cpui-desktop` pass the RGBA buffer through
/// 1:1 into `CreateIconIndirect`, avoiding secondary non-integer downsampling blur on 125%/150%/175%
/// DPI displays.
#[must_use]
pub fn query_tray_icon_size() -> u32 {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};

        // SAFETY: `GetSystemMetrics` takes a constant system metric index with no memory safety preconditions.
        let raw = unsafe { GetSystemMetrics(SM_CXSMICON) };
        u32::try_from(raw).unwrap_or(16).clamp(16, 128)
    }
    #[cfg(not(windows))]
    {
        32
    }
}
