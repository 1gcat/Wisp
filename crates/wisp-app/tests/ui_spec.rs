use std::sync::Arc;

use cpui_test::{Harness, Role, Setup};
use wisp_app::WispApp;
use wisp_core::config::WispConfig;
use wisp_core::model::{
    CpuMetrics, CpuTempSource, GpuMetrics, GpuTelemetrySource, GpuVendor, HardwareSnapshot,
    LanguagePreference, ResolvedTheme, ThemePreference, TrayStyleId,
};
use wisp_core::paths::{AppPaths, InstallKind};
use wisp_core::updater::{InstallerAsset, ReleaseInfo, UpdateState};
use wisp_platform::theme::WindowsSystemThemes;

fn sample_snapshot() -> HardwareSnapshot {
    HardwareSnapshot {
        timestamp_ms: 1_766_700_000_000,
        cpu: CpuMetrics {
            name: "12th Gen Intel Core i7-12700F".into(),
            physical_cores: 12,
            logical_processors: 20,
            usage_percent: 34.5,
            temperature_c: Some(54.0),
            temp_source: CpuTempSource::HwInfoSharedMemory,
        },
        gpus: vec![GpuMetrics {
            id: "luid-00000000-00009eb8".into(),
            name: "NVIDIA GeForce RTX 5060".into(),
            vendor: GpuVendor::Nvidia,
            usage_percent: Some(61.0),
            temperature_c: Some(66.0),
            vram_used_mb: Some(2450),
            vram_total_mb: Some(8192),
            source: GpuTelemetrySource::Nvml,
            is_virtual: false,
        }],
        selected_gpu_id: None,
    }
}

fn make_headless_app(
    dir: &std::path::Path,
    install_kind: InstallKind,
    language: LanguagePreference,
    theme: ThemePreference,
) -> WispApp {
    let paths = AppPaths::resolve_with(install_kind, dir, dir);
    let mut cfg = WispConfig {
        language,
        theme,
        check_updates_on_startup: false,
        ..WispConfig::default()
    };
    cfg.sanitize();
    WispApp::new_headless(cfg, paths, sample_snapshot(), ResolvedTheme::Dark)
}

#[test]
fn monitor_view_renders_cpu_and_gpu_telemetry_readouts() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_headless_app(
        dir.path(),
        InstallKind::WindowsInstaller,
        LanguagePreference::English,
        ThemePreference::Dark,
    );
    let harness = Harness::with(Setup::new().size(860, 620), app);

    assert!(
        harness
            .all(Role::Label)
            .into_iter()
            .any(|el| el.name() == Some("54°C"))
    );
    assert!(
        harness
            .all(Role::Label)
            .into_iter()
            .any(|el| el.name() == Some("66°C"))
    );
    assert!(
        harness
            .find(Role::Label, "NVIDIA GeForce RTX 5060")
            .is_some()
    );
}

#[test]
fn switching_tray_style_updates_config_and_persists_to_disk() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_headless_app(
        dir.path(),
        InstallKind::WindowsInstaller,
        LanguagePreference::English,
        ThemePreference::Dark,
    );
    let mut harness = Harness::with(Setup::new().size(860, 620), app);

    // Navigate to Tray & Style tab
    harness.click(Role::Button, "Tray & Style");
    assert!(
        harness
            .find(Role::Heading, "Dynamic Tray Icon Styles")
            .is_some()
    );

    // Pick Digital Duo style
    harness.click(Role::Button, "Digital Duo");
    assert_eq!(harness.app.config().tray_style, TrayStyleId::DigitalDuo);

    // Verify persisted to config.toml
    let saved = WispConfig::load_or_default(&harness.app.paths().config_file);
    assert_eq!(saved.tray_style, TrayStyleId::DigitalDuo);
}

#[test]
fn switching_language_and_theme_updates_ui_immediately() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_headless_app(
        dir.path(),
        InstallKind::WindowsInstaller,
        LanguagePreference::English,
        ThemePreference::Light,
    );
    let mut harness = Harness::with(Setup::new().size(860, 620), app);

    assert!(!harness.ctx.theme().is_dark());

    // Switch to Appearance tab, select Dark theme and Chinese language
    harness.click(Role::Button, "Tray & Style");
    harness.click(Role::RadioButton, "Dark");
    assert!(harness.ctx.theme().is_dark());

    harness.click(Role::RadioButton, "简体中文");
    assert!(
        harness
            .find(Role::Heading, "动态高精度托盘图标风格")
            .is_some()
    );
}

#[test]
fn updates_view_distinguishes_installed_auto_upgrade_from_portable_download_link() {
    let release = ReleaseInfo {
        version: "0.2.0".into(),
        tag_name: "v0.2.0".into(),
        release_url: "https://github.com/1gcat/Wisp/releases/tag/v0.2.0".into(),
        published_at: Some("2026-12-26T00:00:00Z".into()),
        notes: "- Faster GPU polling".into(),
        installer_asset: Some(InstallerAsset {
            name: "Wisp-0.2.0-windows-x64-setup.exe".into(),
            download_url: "https://github.com/1gcat/Wisp/releases/download/v0.2.0/Wisp-0.2.0-windows-x64-setup.exe".into(),
            size: 10 * 1024 * 1024,
            sha256: "a".repeat(64),
        }),
        portable_download_url: Some(
            "https://github.com/1gcat/Wisp/releases/download/v0.2.0/Wisp-0.2.0-windows-x64-portable.zip".into(),
        ),
    };

    let dir = tempfile::tempdir().unwrap();
    let mut installed_app = make_headless_app(
        dir.path(),
        InstallKind::WindowsInstaller,
        LanguagePreference::English,
        ThemePreference::Dark,
    );
    installed_app.set_update_state_for_test(UpdateState::Available(release.clone()));
    let mut h1 = Harness::with(Setup::new().size(860, 620), installed_app);
    h1.click(Role::Button, "Sensors & Updates •");
    assert!(h1.find(Role::Button, "Download & Install").is_some());

    let mut portable_release = release;
    portable_release.installer_asset = None;
    let mut portable_app = make_headless_app(
        dir.path(),
        InstallKind::WindowsPortable,
        LanguagePreference::English,
        ThemePreference::Dark,
    );
    portable_app.set_update_state_for_test(UpdateState::Available(portable_release));
    let mut h2 = Harness::with(Setup::new().size(860, 620), portable_app);
    h2.click(Role::Button, "Sensors & Updates •");
    assert!(h2.find(Role::Button, "Open Download Page").is_some());
    assert!(h2.find(Role::Button, "Download & Install").is_none());
    let _ = Arc::new(());
}

#[test]
fn tray_menu_theme_follows_ui_theme_switches_and_header_toggle() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_headless_app(
        dir.path(),
        InstallKind::WindowsInstaller,
        LanguagePreference::English,
        ThemePreference::Light,
    );
    assert_eq!(app.applied_tray_menu_theme(), Some(ResolvedTheme::Light));

    let mut harness = Harness::with(Setup::new().size(860, 620), app);

    // Header 1-click theme button toggles Light -> Dark.
    harness.click(Role::Button, "Theme");
    assert_eq!(
        harness.app.applied_tray_menu_theme(),
        Some(ResolvedTheme::Dark)
    );
    assert!(harness.ctx.theme().is_dark());

    // Appearance tab segmented control switches Dark -> Light -> System (OS is Dark).
    harness.click(Role::Button, "Tray & Style");
    harness.click(Role::RadioButton, "Light");
    assert_eq!(
        harness.app.applied_tray_menu_theme(),
        Some(ResolvedTheme::Light)
    );

    let theme_system = harness
        .all(Role::RadioButton)
        .into_iter()
        .find(|el| el.name() == Some("System"))
        .expect("Theme System radio button");
    harness.click_at(theme_system.center());
    assert_eq!(harness.app.config().theme, ThemePreference::System);
    assert_eq!(
        harness.app.applied_tray_menu_theme(),
        Some(ResolvedTheme::Dark)
    );
}

#[test]
fn tray_menu_theme_follows_system_theme_changes_even_when_minimized() {
    let dir = tempfile::tempdir().unwrap();
    let mut system_app = make_headless_app(
        dir.path(),
        InstallKind::WindowsInstaller,
        LanguagePreference::English,
        ThemePreference::System,
    );
    assert_eq!(
        system_app.applied_tray_menu_theme(),
        Some(ResolvedTheme::Dark)
    );

    // No UI frame rendered (simulates minimized-to-tray background mode).
    system_app.apply_system_themes(WindowsSystemThemes {
        app: ResolvedTheme::Light,
        taskbar: ResolvedTheme::Light,
    });
    assert_eq!(
        system_app.applied_tray_menu_theme(),
        Some(ResolvedTheme::Light)
    );

    system_app.apply_system_themes(WindowsSystemThemes {
        app: ResolvedTheme::Dark,
        taskbar: ResolvedTheme::Dark,
    });
    assert_eq!(
        system_app.applied_tray_menu_theme(),
        Some(ResolvedTheme::Dark)
    );

    // Explicit Light preference ignores OS dark/light flips.
    let mut pinned_app = make_headless_app(
        dir.path(),
        InstallKind::WindowsInstaller,
        LanguagePreference::English,
        ThemePreference::Light,
    );
    assert_eq!(
        pinned_app.applied_tray_menu_theme(),
        Some(ResolvedTheme::Light)
    );
    pinned_app.apply_system_themes(WindowsSystemThemes {
        app: ResolvedTheme::Dark,
        taskbar: ResolvedTheme::Dark,
    });
    assert_eq!(
        pinned_app.applied_tray_menu_theme(),
        Some(ResolvedTheme::Light)
    );
}

#[test]
fn startup_autostart_reconciliation_syncs_installer_registry_state_to_settings_ui() {
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths::resolve_with(InstallKind::WindowsInstaller, dir.path(), dir.path());

    // Installer checked autostart -> HKCU\...\Run\Wisp exists, while config.toml is absent/default (false).
    let mut cfg = WispConfig {
        language: LanguagePreference::English,
        theme: ThemePreference::Dark,
        check_updates_on_startup: false,
        ..WispConfig::default()
    };
    assert!(!cfg.start_with_windows);
    assert!(WispApp::reconcile_autostart_state(&mut cfg, Some(true)));
    assert!(cfg.start_with_windows);
    // Manual launch after install must still show main window (do not force start_minimized on).
    assert!(!cfg.start_minimized);

    // Repeating with the same OS state reports no further change.
    assert!(!WispApp::reconcile_autostart_state(&mut cfg, Some(true)));

    // Render Appearance & Behavior tab and verify the Launch at Windows sign-in switch is checked.
    let app = WispApp::new_headless(cfg.clone(), paths, sample_snapshot(), ResolvedTheme::Dark);
    let mut harness = Harness::with(Setup::new().size(860, 620), app);
    harness.click(Role::Button, "Tray & Style");
    let switch = harness
        .find(Role::Switch, "Launch at Windows sign-in")
        .expect("autostart switch");
    assert_eq!(switch.node.toggled(), Some(cpui::accesskit::Toggled::True));

    // If the user disables Wisp externally (e.g. Task Manager), reconciliation turns it back off.
    assert!(WispApp::reconcile_autostart_state(&mut cfg, Some(false)));
    assert!(!cfg.start_with_windows);

    // A transient OS query error (`None`) leaves persisted config untouched.
    cfg.start_with_windows = true;
    assert!(!WispApp::reconcile_autostart_state(&mut cfg, None));
    assert!(cfg.start_with_windows);
}
