//! Unprivileged Windows user sign-in autostart via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

use std::path::Path;

use crate::PlatformError;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE_NAME: &str = "Wisp";

/// Formats a safe quoted command line for the Windows Run registry key.
#[must_use]
pub fn format_autostart_command(exe_path: &Path, start_minimized: bool) -> String {
    let exe = exe_path.to_string_lossy();
    if start_minimized {
        format!("\"{exe}\" --minimized")
    } else {
        format!("\"{exe}\"")
    }
}

/// Checks whether Wisp is currently registered to launch at Windows sign-in.
pub fn is_autostart_enabled() -> Result<bool, PlatformError> {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey_with_flags(RUN_SUBKEY, KEY_READ)
            .map_err(|e| PlatformError::AutostartFailed(e.to_string()))?;
        match key.get_value::<String, _>(RUN_VALUE_NAME) {
            Ok(v) => Ok(!v.trim().is_empty()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(err) => Err(PlatformError::AutostartFailed(err.to_string())),
        }
    }
    #[cfg(not(windows))]
    {
        Ok(false)
    }
}

/// Enables or disables Wisp sign-in autostart for the current user.
pub fn set_autostart_enabled(
    enabled: bool,
    exe_path: &Path,
    start_minimized: bool,
) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, KEY_WRITE};

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if enabled {
            let (key, _) = hkcu
                .create_subkey(RUN_SUBKEY)
                .map_err(|e| PlatformError::AutostartFailed(e.to_string()))?;
            let cmd = format_autostart_command(exe_path, start_minimized);
            key.set_value(RUN_VALUE_NAME, &cmd)
                .map_err(|e| PlatformError::AutostartFailed(e.to_string()))?;
        } else {
            let key = match hkcu.open_subkey_with_flags(RUN_SUBKEY, KEY_WRITE) {
                Ok(k) => k,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(err) => return Err(PlatformError::AutostartFailed(err.to_string())),
            };
            match key.delete_value(RUN_VALUE_NAME) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => return Err(PlatformError::AutostartFailed(err.to_string())),
            }
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (enabled, exe_path, start_minimized);
        Ok(())
    }
}
