use std::path::Path;

use wisp_core::model::ResolvedTheme;
use wisp_platform::autostart::format_autostart_command;
use wisp_platform::shell::{InstallerLaunchResult, launch_installer, validate_external_url};
use wisp_platform::theme::{apply_tray_menu_theme, query_system_themes};

#[test]
fn query_system_themes_succeeds_on_windows() {
    let themes = query_system_themes();
    // Both fields should resolve cleanly to Light or Dark without panicking.
    let _ = (themes.app, themes.taskbar);
}

#[cfg(windows)]
#[test]
fn apply_tray_menu_theme_toggles_windows_dark_menu_mode() {
    use windows::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    use windows::core::{PCSTR, w};

    type IsDarkModeAllowedForAppFn = unsafe extern "system" fn() -> bool;

    // SAFETY: Loads system uxtheme.dll and resolves ordinal 139 (IsDarkModeAllowedForApp).
    let is_dark_allowed = || -> Option<bool> {
        unsafe {
            let module =
                LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let proc = GetProcAddress(module, PCSTR::from_raw(139usize as *const u8))?;
            let func: IsDarkModeAllowedForAppFn = std::mem::transmute(proc);
            Some(func())
        }
    };

    let original = query_system_themes().app;

    assert!(apply_tray_menu_theme(ResolvedTheme::Dark));
    assert_eq!(is_dark_allowed(), Some(true));

    assert!(apply_tray_menu_theme(ResolvedTheme::Light));
    assert_eq!(is_dark_allowed(), Some(false));

    assert!(apply_tray_menu_theme(ResolvedTheme::Dark));
    assert_eq!(is_dark_allowed(), Some(true));

    // Restore process menu theme to current OS app theme.
    let _ = apply_tray_menu_theme(original);
}

#[test]
fn autostart_command_quotes_spaces_and_handles_minimized_flag() {
    let exe = Path::new(r"C:\Program Files\Wisp\Wisp.exe");
    assert_eq!(
        format_autostart_command(exe, false),
        r#""C:\Program Files\Wisp\Wisp.exe""#
    );
    assert_eq!(
        format_autostart_command(exe, true),
        r#""C:\Program Files\Wisp\Wisp.exe" --minimized"#
    );
}

#[test]
fn validate_external_url_allows_only_http_and_https() {
    assert!(validate_external_url("https://github.com/1gcat/Wisp/releases").is_ok());
    assert!(validate_external_url("http://example.com").is_ok());
    assert!(validate_external_url("file:///C:/Windows/notepad.exe").is_err());
    assert!(validate_external_url("javascript:alert(1)").is_err());
    assert!(validate_external_url("   ").is_err());
}

#[tokio::test]
async fn launch_installer_waits_for_fresh_signal_and_maps_cancel_codes() {
    let dir = tempfile::tempdir().unwrap();

    // 1. Stale signal file is cleared before spawning; fresh signal resolves ReadyForHostExit.
    let signal = dir.path().join("ready.sig");
    std::fs::write(&signal, b"stale").unwrap();
    let script = dir.path().join("fake-setup.cmd");
    let body = format!(
        "@echo off\r\nping -n 2 127.0.0.1 >nul\r\necho ready>\"{}\"\r\n",
        signal.display()
    );
    std::fs::write(&script, body).unwrap();

    let res = launch_installer(
        Path::new("cmd.exe"),
        &["/C".into(), script.to_string_lossy().into_owned()],
        &signal,
    )
    .await
    .unwrap();
    assert_eq!(res, InstallerLaunchResult::ReadyForHostExit);

    // 2. Inno Setup cancel codes (2, 5) and Win32 ERROR_CANCELLED (1223) -> Cancelled.
    for code in [2, 5, 1223] {
        let sig = dir.path().join(format!("cancel-{code}.sig"));
        let res = launch_installer(
            Path::new("cmd.exe"),
            &["/C".into(), format!("exit /b {code}")],
            &sig,
        )
        .await
        .unwrap();
        assert_eq!(res, InstallerLaunchResult::Cancelled);
    }

    // 3. Non-cancel error code -> Err.
    let sig = dir.path().join("err.sig");
    let err = launch_installer(
        Path::new("cmd.exe"),
        &["/C".into(), "exit /b 1".into()],
        &sig,
    )
    .await;
    assert!(err.is_err());
}
