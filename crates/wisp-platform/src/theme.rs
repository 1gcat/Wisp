//! Windows system app theme & taskbar theme queries, native Win32 tray menu theming,
//! and zero-polling `RegNotifyChangeKeyValue` theme change watcher.

use std::sync::{Arc, OnceLock};

use tracing::error;
use wisp_core::model::ResolvedTheme;

use crate::PlatformError;

const PERSONALIZE_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
#[cfg(any(windows, test))]
const WIN10_1809_BUILD: u32 = 17_763;
#[cfg(any(windows, test))]
const WIN10_1903_BUILD: u32 = 18_362;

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

/// Windows 10 1903+ `uxtheme.dll` `PreferredAppMode` enum (ordinal 135).
#[cfg(any(windows, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
enum PreferredAppMode {
    Default = 0,
    #[allow(dead_code)]
    AllowDark = 1,
    ForceDark = 2,
    ForceLight = 3,
}

/// Selected `uxtheme.dll` strategy for a given Windows version, target theme, and accessibility state.
#[cfg(any(windows, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NativeMenuThemeAction {
    /// Pre-1809 Windows: do not invoke undocumented dark mode ordinals.
    Unsupported,
    /// Windows 10 1809 (`17763..18362`): `AllowDarkModeForApp(BOOL)` (ordinal 135).
    AllowDarkModeForApp(bool),
    /// Windows 10 1903+ / Windows 11 (`>= 18362`): `SetPreferredAppMode(PreferredAppMode)` (ordinal 135).
    SetPreferredAppMode(PreferredAppMode),
}

#[cfg(any(windows, test))]
fn select_native_menu_theme_action(
    os_major: u32,
    os_build: u32,
    theme: ResolvedTheme,
    high_contrast: bool,
) -> NativeMenuThemeAction {
    if os_major < 10 || (os_major == 10 && os_build < WIN10_1809_BUILD) {
        return NativeMenuThemeAction::Unsupported;
    }
    if os_major == 10 && os_build < WIN10_1903_BUILD {
        let allow_dark = !high_contrast && matches!(theme, ResolvedTheme::Dark);
        return NativeMenuThemeAction::AllowDarkModeForApp(allow_dark);
    }
    let mode = if high_contrast {
        PreferredAppMode::Default
    } else {
        match theme {
            ResolvedTheme::Dark => PreferredAppMode::ForceDark,
            ResolvedTheme::Light => PreferredAppMode::ForceLight,
        }
    };
    NativeMenuThemeAction::SetPreferredAppMode(mode)
}

/// Applies `theme` to Win32 native popup menus (including the system tray right-click menu)
/// by configuring Windows `uxtheme.dll` preferred app mode and flushing cached menu themes.
///
/// Returns `true` when the OS menu theme API was invoked.
pub fn apply_tray_menu_theme(theme: ResolvedTheme) -> bool {
    #[cfg(windows)]
    {
        apply_windows_tray_menu_theme(theme)
    }
    #[cfg(not(windows))]
    {
        let _ = theme;
        false
    }
}

#[cfg(windows)]
fn apply_windows_tray_menu_theme(theme: ResolvedTheme) -> bool {
    use std::sync::Mutex;

    use windows::core::BOOL;

    static MENU_THEME_LOCK: Mutex<()> = Mutex::new(());

    let Some((major, build)) = query_windows_version() else {
        return false;
    };
    let action = select_native_menu_theme_action(major, build, theme, is_high_contrast_enabled());
    if matches!(action, NativeMenuThemeAction::Unsupported) {
        return false;
    }

    let Some(ux) = uxtheme_menu_apis() else {
        return false;
    };

    let _guard = MENU_THEME_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    match action {
        NativeMenuThemeAction::Unsupported => return false,
        NativeMenuThemeAction::AllowDarkModeForApp(allow) => {
            // SAFETY: On Windows 10 1809 (builds 17763..18362), uxtheme ordinal 135 is
            // `BOOL WINAPI AllowDarkModeForApp(BOOL allow)`.
            let allow_dark: unsafe extern "system" fn(BOOL) -> BOOL =
                unsafe { std::mem::transmute(ux.ordinal_135) };
            unsafe {
                let _ = allow_dark(BOOL::from(allow));
            }
        }
        NativeMenuThemeAction::SetPreferredAppMode(mode) => {
            // SAFETY: On Windows 10 1903+ and Windows 11 (builds >= 18362), uxtheme ordinal 135
            // is `PreferredAppMode WINAPI SetPreferredAppMode(PreferredAppMode appMode)`.
            let set_mode: unsafe extern "system" fn(i32) -> i32 =
                unsafe { std::mem::transmute(ux.ordinal_135) };
            unsafe {
                let _ = set_mode(mode as i32);
            }
        }
    }

    if let Some(refresh_policy) = ux.refresh_immersive_color_policy_state {
        // SAFETY: uxtheme ordinal 104 `void WINAPI RefreshImmersiveColorPolicyState(void)`.
        unsafe {
            refresh_policy();
        }
    }

    if let Some(flush_menus) = ux.flush_menu_themes {
        // SAFETY: uxtheme ordinal 136 `void WINAPI FlushMenuThemes(void)` invalidates cached
        // Win32 menu themes process-wide so the next TrackPopupMenuEx paints with the new theme.
        unsafe {
            flush_menus();
        }
    }

    true
}

#[cfg(windows)]
struct UxThemeMenuApis {
    ordinal_135: unsafe extern "system" fn() -> isize,
    flush_menu_themes: Option<unsafe extern "system" fn()>,
    refresh_immersive_color_policy_state: Option<unsafe extern "system" fn()>,
}

#[cfg(windows)]
fn uxtheme_menu_apis() -> Option<&'static UxThemeMenuApis> {
    use windows::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    use windows::core::{PCSTR, w};

    static APIS: OnceLock<Option<UxThemeMenuApis>> = OnceLock::new();
    APIS.get_or_init(|| {
        // SAFETY: Loads system uxtheme.dll from System32 and keeps it loaded for process lifetime
        // because the resolved function pointers remain valid in this static `OnceLock`.
        let module =
            unsafe { LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
                .ok()?;

        // SAFETY: Ordinal lookup in system uxtheme.dll (135 = SetPreferredAppMode /
        // AllowDarkModeForApp, 136 = FlushMenuThemes, 104 = RefreshImmersiveColorPolicyState).
        let ordinal_135 =
            unsafe { GetProcAddress(module, PCSTR::from_raw(135usize as *const u8)) }?;
        let flush_menu_themes =
            unsafe { GetProcAddress(module, PCSTR::from_raw(136usize as *const u8)) }.map(|f| {
                // SAFETY: uxtheme ordinal 136 has signature `void WINAPI FlushMenuThemes(void)`.
                unsafe {
                    std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "system" fn(),
                    >(f)
                }
            });
        let refresh_immersive_color_policy_state =
            unsafe { GetProcAddress(module, PCSTR::from_raw(104usize as *const u8)) }.map(|f| {
                // SAFETY: uxtheme ordinal 104 has signature `void WINAPI RefreshImmersiveColorPolicyState(void)`.
                unsafe {
                    std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "system" fn(),
                    >(f)
                }
            });

        Some(UxThemeMenuApis {
            ordinal_135,
            flush_menu_themes,
            refresh_immersive_color_policy_state,
        })
    })
    .as_ref()
}

#[cfg(windows)]
fn query_windows_version() -> Option<(u32, u32)> {
    use windows::Win32::Foundation::NTSTATUS;
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
    use windows::core::{s, w};

    type RtlGetVersionFn = unsafe extern "system" fn(*mut OSVERSIONINFOW) -> NTSTATUS;

    static VERSION: OnceLock<Option<(u32, u32)>> = OnceLock::new();
    *VERSION.get_or_init(|| {
        // SAFETY: `ntdll.dll` is always mapped in every Win32 process; `RtlGetVersion` reports the
        // true OS major/build version regardless of compatibility manifest.
        let ntdll = unsafe { GetModuleHandleW(w!("ntdll.dll")) }.ok()?;
        let proc = unsafe { GetProcAddress(ntdll, s!("RtlGetVersion")) }?;
        let rtl_get_version: RtlGetVersionFn = unsafe { std::mem::transmute(proc) };

        let mut info = OSVERSIONINFOW {
            dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
            ..Default::default()
        };
        let status = unsafe { rtl_get_version(&mut info) };
        if status.0 >= 0 {
            Some((info.dwMajorVersion, info.dwBuildNumber))
        } else {
            None
        }
    })
}

#[cfg(windows)]
fn is_high_contrast_enabled() -> bool {
    use std::ffi::c_void;

    use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };

    let mut hc = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: `hc` is initialized with `cbSize` matching its exact byte size.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some((&raw mut hc).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    ok.is_ok() && hc.dwFlags.contains(HCF_HIGHCONTRASTON)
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
    use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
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

    // SAFETY: Standard auto-reset anonymous Win32 event creation.
    let event = match unsafe { CreateEventW(None, false, false, PCWSTR::null()) } {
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

            // Arm the one-shot registry notification before reading so sequential value updates
            // (e.g., Windows updating AppsUseLightTheme and SystemUsesLightTheme back-to-back)
            // are never dropped between reads.
            let arm = || {
                // SAFETY: `key` and `event` remain valid for the lifetime of this thread.
                unsafe {
                    RegNotifyChangeKeyValue(
                        key,
                        false,
                        REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME,
                        Some(event),
                        true,
                    )
                }
            };

            let status = arm();
            if status != ERROR_SUCCESS {
                error!(
                    ?status,
                    "RegNotifyChangeKeyValue failed; stopping theme watcher"
                );
            } else {
                loop {
                    // SAFETY: `event` is a valid Win32 auto-reset event handle.
                    let wait = unsafe { WaitForSingleObject(event, INFINITE) };
                    if wait != WAIT_OBJECT_0 {
                        error!(?wait, "WaitForSingleObject failed; stopping theme watcher");
                        break;
                    }

                    // Re-arm BEFORE querying the registry so changes made while reading
                    // immediately signal the next wait.
                    let status = arm();
                    if status != ERROR_SUCCESS {
                        error!(
                            ?status,
                            "RegNotifyChangeKeyValue failed; stopping theme watcher"
                        );
                        break;
                    }

                    let current = query_system_themes();
                    if current != last {
                        last = current;
                        callback(current);
                    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_native_menu_theme_action_handles_os_builds_and_high_contrast() {
        // Pre-1809 Windows must not call undocumented ordinals.
        assert_eq!(
            select_native_menu_theme_action(10, 17_134, ResolvedTheme::Dark, false),
            NativeMenuThemeAction::Unsupported
        );
        assert_eq!(
            select_native_menu_theme_action(6, 9_600, ResolvedTheme::Dark, false),
            NativeMenuThemeAction::Unsupported
        );

        // Windows 10 1809 uses AllowDarkModeForApp(BOOL).
        assert_eq!(
            select_native_menu_theme_action(10, 17_763, ResolvedTheme::Dark, false),
            NativeMenuThemeAction::AllowDarkModeForApp(true)
        );
        assert_eq!(
            select_native_menu_theme_action(10, 17_763, ResolvedTheme::Light, false),
            NativeMenuThemeAction::AllowDarkModeForApp(false)
        );
        assert_eq!(
            select_native_menu_theme_action(10, 17_763, ResolvedTheme::Dark, true),
            NativeMenuThemeAction::AllowDarkModeForApp(false)
        );

        // Windows 10 1903+ and Windows 11 use SetPreferredAppMode(ForceDark / ForceLight / Default).
        assert_eq!(
            select_native_menu_theme_action(10, 18_362, ResolvedTheme::Dark, false),
            NativeMenuThemeAction::SetPreferredAppMode(PreferredAppMode::ForceDark)
        );
        assert_eq!(
            select_native_menu_theme_action(10, 26_300, ResolvedTheme::Light, false),
            NativeMenuThemeAction::SetPreferredAppMode(PreferredAppMode::ForceLight)
        );
        assert_eq!(
            select_native_menu_theme_action(10, 26_300, ResolvedTheme::Dark, true),
            NativeMenuThemeAction::SetPreferredAppMode(PreferredAppMode::Default)
        );
    }
}
