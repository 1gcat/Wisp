//! Windows system app theme & taskbar theme queries + zero-polling `RegNotifyChangeKeyValue` watcher.

use std::sync::{Arc, OnceLock};

use tracing::error;
use wisp_core::model::ResolvedTheme;

use crate::PlatformError;

const PERSONALIZE_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Snapshot of Windows system themes (Windows allows independent app vs taskbar themes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowsSystemThemes {
    /// Theme for application windows (`AppsUseLightTheme`).
    pub app: ResolvedTheme,
    /// Theme for Windows taskbar & notification area (`SystemUsesLightTheme`).
    pub taskbar: ResolvedTheme,
}

impl Default for WindowsSystemThemes {
    fn default() -> Self {
        Self {
            app: ResolvedTheme::Dark,
            taskbar: ResolvedTheme::Dark,
        }
    }
}

/// Queries Windows Personalize registry values for both app and taskbar themes.
#[must_use]
pub fn query_system_themes() -> WindowsSystemThemes {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let Ok(key) = hkcu.open_subkey(PERSONALIZE_SUBKEY) else {
            return WindowsSystemThemes::default();
        };
        let app = match key.get_value::<u32, _>("AppsUseLightTheme") {
            Ok(0) => ResolvedTheme::Dark,
            Ok(_) => ResolvedTheme::Light,
            Err(_) => ResolvedTheme::Dark,
        };
        let taskbar = match key.get_value::<u32, _>("SystemUsesLightTheme") {
            Ok(0) => ResolvedTheme::Dark,
            Ok(_) => ResolvedTheme::Light,
            Err(_) => app,
        };
        WindowsSystemThemes { app, taskbar }
    }
    #[cfg(not(windows))]
    {
        WindowsSystemThemes::default()
    }
}

/// Starts a process-wide zero-polling Windows registry watcher for theme changes.
///
/// The callback executes on a dedicated background thread and must return promptly.
pub fn start_theme_watcher(
    callback: impl Fn(WindowsSystemThemes) + Send + Sync + 'static,
) -> Result<(), PlatformError> {
    static WATCHER: OnceLock<Result<(), String>> = OnceLock::new();
    let res = WATCHER.get_or_init(|| spawn_windows_theme_watcher(Arc::new(callback)));
    match res {
        Ok(()) => Ok(()),
        Err(msg) => Err(PlatformError::ThemeMonitorFailed(msg.clone())),
    }
}

#[cfg(windows)]
fn spawn_windows_theme_watcher(
    callback: Arc<dyn Fn(WindowsSystemThemes) + Send + Sync>,
) -> Result<(), String> {
    use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME,
        REG_SAM_FLAGS, RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, INFINITE, ResetEvent, WaitForSingleObject,
    };
    use windows::core::PCWSTR;

    let path_wide: Vec<u16> = PERSONALIZE_SUBKEY
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut key = HKEY::default();
    // SAFETY: `path_wide` is NUL-terminated UTF-16 and `key` is a valid out-pointer.
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR::from_raw(path_wide.as_ptr()),
            None,
            REG_SAM_FLAGS(KEY_NOTIFY.0),
            &mut key,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("RegOpenKeyExW failed: {status:?}"));
    }

    // SAFETY: Standard manual-reset anonymous Win32 event creation.
    let event = match unsafe { CreateEventW(None, true, false, PCWSTR::null()) } {
        Ok(ev) => ev,
        Err(err) => {
            // SAFETY: `key` was opened by `RegOpenKeyExW` above and is not shared.
            let _ = unsafe { RegCloseKey(key) };
            return Err(format!("CreateEventW failed: {err}"));
        }
    };

    let key_raw = key.0 as usize;
    let event_raw = event.0 as usize;

    std::thread::Builder::new()
        .name("wisp-theme-watcher".to_string())
        .spawn(move || {
            let key = HKEY(key_raw as *mut _);
            let event = HANDLE(event_raw as *mut _);
            let mut last = query_system_themes();

            loop {
                // SAFETY: `key` and `event` remain valid for the lifetime of this thread.
                let status = unsafe {
                    RegNotifyChangeKeyValue(
                        key,
                        false,
                        REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME,
                        Some(event),
                        true,
                    )
                };
                if status != ERROR_SUCCESS {
                    error!(
                        ?status,
                        "RegNotifyChangeKeyValue failed; stopping theme watcher"
                    );
                    break;
                }
                // SAFETY: `event` is a valid Win32 event handle.
                let wait = unsafe { WaitForSingleObject(event, INFINITE) };
                if wait != WAIT_OBJECT_0 {
                    error!(?wait, "WaitForSingleObject failed; stopping theme watcher");
                    break;
                }
                // SAFETY: `event` is a valid manual-reset Win32 event handle.
                let _ = unsafe { ResetEvent(event) };

                let current = query_system_themes();
                if current != last {
                    last = current;
                    callback(current);
                }
            }

            // SAFETY: Handles are exclusively owned by this thread and closed once on exit.
            unsafe {
                let _ = RegCloseKey(key);
                let _ = CloseHandle(event);
            }
        })
        .map_err(|e| format!("failed to spawn theme watcher thread: {e}"))?;

    Ok(())
}

#[cfg(not(windows))]
fn spawn_windows_theme_watcher(
    _callback: Arc<dyn Fn(WindowsSystemThemes) + Send + Sync>,
) -> Result<(), String> {
    Ok(())
}
