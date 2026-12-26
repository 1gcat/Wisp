//! Safe external URL/folder opening and non-elevated Windows installer handoff.

use std::path::Path;
use std::time::Duration;

use tracing::warn;

use crate::PlatformError;

/// Outcome of handing off a silent update to the Inno Setup installer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallerLaunchResult {
    /// Installer passed UAC and wrote the ready handshake file; host should exit cleanly now.
    ReadyForHostExit,
    /// User cancelled UAC or setup before installation began.
    Cancelled,
}

/// Validates that `raw` is a clean `http://` or `https://` URL before passing it to the OS shell.
pub fn validate_external_url(raw: &str) -> Result<&str, PlatformError> {
    let trimmed = raw.trim();
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        Ok(trimmed)
    } else {
        Err(PlatformError::DisallowedUrl(raw.to_string()))
    }
}

/// Opens a validated `http(s)` URL in the user's default browser via `ShellExecuteW`.
pub fn open_url(url: &str) -> Result<(), PlatformError> {
    let valid = validate_external_url(url)?;
    shell_execute_open(valid)
}

/// Opens an existing local folder in Windows Explorer via `ShellExecuteW`.
pub fn open_folder(path: &Path) -> Result<(), PlatformError> {
    let target = path.to_string_lossy();
    shell_execute_open(&target)
}

#[cfg(windows)]
fn shell_execute_open(target: &str) -> Result<(), PlatformError> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt as _;
    use windows::Win32::Foundation::GetLastError;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PCWSTR;

    let wide: Vec<u16> = OsStr::new(target)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: `wide` is a valid NUL-terminated UTF-16 buffer for the duration of the call.
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR::null(),
            PCWSTR::from_raw(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };

    if (result.0 as isize) <= 32 {
        // SAFETY: Reading thread-local Win32 last error immediately after failure.
        let err = unsafe { GetLastError() };
        Err(PlatformError::ShellFailed {
            target: target.to_string(),
            reason: format!("ShellExecuteW failed with error code {}", err.0),
        })
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn shell_execute_open(target: &str) -> Result<(), PlatformError> {
    Err(PlatformError::ShellFailed {
        target: target.to_string(),
        reason: "unsupported platform".to_string(),
    })
}

/// Launches the verified installer non-elevated and waits for either its ready handshake file
/// or an early exit/cancellation (preserving `SetupLdr` so Inno Setup `runasoriginaluser` works).
pub async fn launch_installer(
    installer_path: &Path,
    args: &[String],
    ready_signal_path: &Path,
) -> Result<InstallerLaunchResult, PlatformError> {
    if let Err(err) = std::fs::remove_file(ready_signal_path)
        && err.kind() != std::io::ErrorKind::NotFound
    {
        warn!(
            path = %ready_signal_path.display(),
            error = %err,
            "failed to remove stale installer ready signal"
        );
    }

    let mut cmd = tokio::process::Command::new(installer_path);
    cmd.args(args).kill_on_drop(false);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|err| PlatformError::ShellFailed {
        target: installer_path.display().to_string(),
        reason: format!("failed to spawn installer: {err}"),
    })?;

    let mut ticker = tokio::time::interval(Duration::from_millis(100));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    ticker.tick().await;

    loop {
        tokio::select! {
            wait_res = child.wait() => {
                if ready_signal_path.exists() {
                    let _ = std::fs::remove_file(ready_signal_path);
                    return Ok(InstallerLaunchResult::ReadyForHostExit);
                }
                let status = wait_res.map_err(|err| PlatformError::ShellFailed {
                    target: installer_path.display().to_string(),
                    reason: format!("failed awaiting installer exit: {err}"),
                })?;
                return match status.code() {
                    // Inno Setup cancel exit codes (2, 5) and Win32 ERROR_CANCELLED (1223).
                    Some(2 | 5 | 1223) => Ok(InstallerLaunchResult::Cancelled),
                    other => Err(PlatformError::ShellFailed {
                        target: installer_path.display().to_string(),
                        reason: format!("installer exited unexpectedly (code: {other:?})"),
                    }),
                };
            }
            _ = ticker.tick() => {
                if ready_signal_path.exists() {
                    let _ = std::fs::remove_file(ready_signal_path);
                    return Ok(InstallerLaunchResult::ReadyForHostExit);
                }
            }
        }
    }
}
