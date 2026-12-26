//! Unprivileged Windows user sign-in autostart via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

use std::path::Path;

use crate::PlatformError;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const STARTUP_APPROVED_RUN_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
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

/// Returns `true` when an autostart command line explicitly passes the `--minimized` argument.
#[must_use]
pub fn command_has_minimized_flag(command: &str) -> bool {
    command
        .split_whitespace()
        .any(|token| token.eq_ignore_ascii_case("--minimized"))
}

/// Interprets Windows `Explorer\StartupApproved\Run` `REG_BINARY` bytes.
///
/// Windows Task Manager and Settings record disabled startup items with an odd status byte
/// (typically `0x03` or `0x07`) while keeping the `Run` value intact; even bytes (`0x02` / `0x06`)
/// indicate an enabled startup item.
#[must_use]
pub fn is_startup_approved_bytes(bytes: &[u8]) -> bool {
    bytes.first().is_none_or(|&status| (status & 1) == 0)
}

#[cfg(windows)]
fn is_startup_approved_in_registry(hkcu: &winreg::RegKey) -> bool {
    use winreg::enums::KEY_READ;

    let Ok(approved_key) = hkcu.open_subkey_with_flags(STARTUP_APPROVED_RUN_SUBKEY, KEY_READ)
    else {
        return true;
    };
    match approved_key.get_raw_value(RUN_VALUE_NAME) {
        Ok(val) => is_startup_approved_bytes(&val.bytes),
        Err(_) => true,
    }
}

#[cfg(windows)]
fn clear_startup_disabled_override(hkcu: &winreg::RegKey) {
    use winreg::enums::{KEY_READ, KEY_WRITE};

    let Ok(approved_key) =
        hkcu.open_subkey_with_flags(STARTUP_APPROVED_RUN_SUBKEY, KEY_READ | KEY_WRITE)
    else {
        return;
    };
    let disabled = approved_key
        .get_raw_value(RUN_VALUE_NAME)
        .is_ok_and(|val| !is_startup_approved_bytes(&val.bytes));
    if disabled {
        let _ = approved_key.delete_value(RUN_VALUE_NAME);
    }
}

/// Checks whether Wisp is currently registered and approved to launch at Windows sign-in.
pub fn is_autostart_enabled() -> Result<bool, PlatformError> {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = match hkcu.open_subkey_with_flags(RUN_SUBKEY, KEY_READ) {
            Ok(k) => k,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(err) => return Err(PlatformError::AutostartFailed(err.to_string())),
        };
        match key.get_value::<String, _>(RUN_VALUE_NAME) {
            Ok(v) if !v.trim().is_empty() => Ok(is_startup_approved_in_registry(&hkcu)),
            Ok(_) => Ok(false),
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
            clear_startup_disabled_override(&hkcu);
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
