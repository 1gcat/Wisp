use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::{Router, body::Body, http::StatusCode, routing::get};
use sha2::{Digest as _, Sha256};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use wisp_core::config::WispConfig;
use wisp_core::i18n::{I18n, TextKey};
use wisp_core::logging::prune_old_logs;
use wisp_core::model::{
    CpuMetrics, CpuTempProviderPref, GpuMetrics, GpuTelemetrySource, GpuVendor, HardwareSnapshot,
    Language, LanguagePreference, MetricPoint, MetricSeries, TemperatureUnit, ThemePreference,
    ThermalStage, TrayMetricMode, TrayStyleId, UtilizationStage,
};
use wisp_core::paths::{AppPaths, InstallKind};
use wisp_core::updater::download::{DownloadError, download_verified_installer};
use wisp_core::updater::manifest::{
    ManifestAsset, ManifestCheckOutcome, UpdateManifest, evaluate_manifest,
    expected_windows_installer_name, expected_windows_portable_name, trim_release_notes,
};
use wisp_core::updater::{
    CheckTrigger, InstallerAsset, UpdateFailureStage, UpdateManager, UpdateState,
};

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn thermal_and_utilization_stages_classify_boundaries_and_nan() {
    assert_eq!(ThermalStage::from_celsius(None), ThermalStage::Unknown);
    assert_eq!(
        ThermalStage::from_celsius(Some(f32::NAN)),
        ThermalStage::Unknown
    );
    assert_eq!(ThermalStage::from_celsius(Some(32.0)), ThermalStage::Cool);
    assert_eq!(ThermalStage::from_celsius(Some(44.9)), ThermalStage::Cool);
    assert_eq!(ThermalStage::from_celsius(Some(45.0)), ThermalStage::Normal);
    assert_eq!(ThermalStage::from_celsius(Some(64.9)), ThermalStage::Normal);
    assert_eq!(
        ThermalStage::from_celsius(Some(65.0)),
        ThermalStage::Elevated
    );
    assert_eq!(
        ThermalStage::from_celsius(Some(77.9)),
        ThermalStage::Elevated
    );
    assert_eq!(ThermalStage::from_celsius(Some(78.0)), ThermalStage::Hot);
    assert_eq!(ThermalStage::from_celsius(Some(87.9)), ThermalStage::Hot);
    assert_eq!(
        ThermalStage::from_celsius(Some(88.0)),
        ThermalStage::Critical
    );

    assert_eq!(UtilizationStage::from_percent(0.0), UtilizationStage::Idle);
    assert_eq!(UtilizationStage::from_percent(14.9), UtilizationStage::Idle);
    assert_eq!(
        UtilizationStage::from_percent(15.0),
        UtilizationStage::Light
    );
    assert_eq!(
        UtilizationStage::from_percent(40.0),
        UtilizationStage::Moderate
    );
    assert_eq!(
        UtilizationStage::from_percent(70.0),
        UtilizationStage::Heavy
    );
    assert_eq!(
        UtilizationStage::from_percent(90.0),
        UtilizationStage::Saturated
    );
    assert_eq!(
        UtilizationStage::from_percent(f32::NAN),
        UtilizationStage::Idle
    );
}

#[test]
fn temperature_unit_converts_and_formats() {
    assert_eq!(TemperatureUnit::Celsius.format_short(Some(52.4)), "52°C");
    assert_eq!(TemperatureUnit::Fahrenheit.format_short(Some(0.0)), "32°F");
    assert_eq!(
        TemperatureUnit::Fahrenheit.format_short(Some(100.0)),
        "212°F"
    );
    assert_eq!(TemperatureUnit::Celsius.format_short(None), "--°C");
    assert_eq!(TemperatureUnit::Fahrenheit.format_short(None), "--°F");
}

#[test]
fn metric_series_evicts_oldest_and_computes_clean_stats() {
    let mut series = MetricSeries::with_capacity(3);
    series.push(MetricPoint::new(1, Some(10.0), Some(40.0)));
    series.push(MetricPoint::new(2, Some(20.0), Some(50.0)));
    series.push(MetricPoint::new(3, Some(30.0), None));
    series.push(MetricPoint::new(4, Some(50.0), Some(70.0)));

    assert_eq!(series.len(), 3);
    assert_eq!(series.points().front().unwrap().timestamp_ms, 2);

    let stats = series.stats();
    assert_eq!(stats.usage_min, Some(20.0));
    assert_eq!(stats.usage_max, Some(50.0));
    assert!((stats.usage_avg.unwrap() - (100.0 / 3.0)).abs() < 0.01);
    assert_eq!(stats.temp_min, Some(50.0));
    assert_eq!(stats.temp_max, Some(70.0));
    assert_eq!(stats.temp_avg, Some(60.0));
}

#[test]
fn hardware_snapshot_prioritizes_real_hardware_gpu_over_virtual() {
    let virtual_gpu = GpuMetrics {
        id: "virt-0".into(),
        name: "GameViewer Virtual Display Adapter".into(),
        vendor: GpuVendor::Other,
        usage_percent: None,
        temperature_c: None,
        vram_used_mb: None,
        vram_total_mb: None,
        source: GpuTelemetrySource::Unavailable,
        is_virtual: true,
    };
    let discrete_gpu = GpuMetrics {
        id: "nv-0".into(),
        name: "NVIDIA GeForce RTX 5060".into(),
        vendor: GpuVendor::Nvidia,
        usage_percent: Some(24.0),
        temperature_c: Some(46.0),
        vram_used_mb: Some(1536),
        vram_total_mb: Some(8192),
        source: GpuTelemetrySource::Nvml,
        is_virtual: false,
    };
    let snapshot = HardwareSnapshot {
        timestamp_ms: 1000,
        cpu: CpuMetrics::placeholder(),
        gpus: vec![virtual_gpu.clone(), discrete_gpu.clone()],
        selected_gpu_id: None,
    };
    assert_eq!(snapshot.active_gpu().unwrap().id, "nv-0");

    let explicit = HardwareSnapshot {
        selected_gpu_id: Some("virt-0".into()),
        ..snapshot
    };
    assert_eq!(explicit.active_gpu().unwrap().id, "virt-0");
}

#[test]
fn paths_respect_installed_and_portable_conventions() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let exe_dir = dir.path().join("portable-bin");

    let installed = AppPaths::resolve_with(InstallKind::WindowsInstaller, &home, &exe_dir);
    assert_eq!(installed.root_dir, home.join(".Wisp"));
    assert_eq!(
        installed.config_file,
        home.join(".Wisp").join("config.toml")
    );
    assert_eq!(installed.logs_dir, home.join(".Wisp").join("logs"));
    assert!(!installed.install_kind.is_portable());

    let portable = AppPaths::resolve_with(InstallKind::WindowsPortable, &home, &exe_dir);
    assert_eq!(portable.root_dir, exe_dir);
    assert_eq!(portable.config_file, exe_dir.join("config.toml"));
    assert_eq!(portable.logs_dir, exe_dir.join("logs"));
    assert!(portable.install_kind.is_portable());

    installed.ensure_dirs().unwrap();
    assert!(installed.root_dir.is_dir());
    assert!(installed.logs_dir.is_dir());

    #[cfg(feature = "portable")]
    assert_eq!(InstallKind::current(), InstallKind::WindowsPortable);
    #[cfg(not(feature = "portable"))]
    assert_eq!(InstallKind::current(), InstallKind::WindowsInstaller);
}

#[test]
fn config_roundtrip_sanitization_and_corrupt_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");

    // Missing file returns sensible defaults
    let def = WispConfig::load_or_default(&path);
    assert_eq!(def.language, LanguagePreference::System);
    assert_eq!(def.theme, ThemePreference::System);
    assert_eq!(def.tray_style, TrayStyleId::WispFlame);
    assert_eq!(def.tray_metric_mode, TrayMetricMode::CpuAndGpu);
    assert!(def.check_updates_on_startup);
    assert_eq!(def.poll_interval_ms, 1000);

    // Save + reload roundtrip with clamping
    let custom = WispConfig {
        language: LanguagePreference::ChineseSimplified,
        theme: ThemePreference::Dark,
        tray_style: TrayStyleId::DigitalDuo,
        tray_metric_mode: TrayMetricMode::CpuOnly,
        temperature_unit: TemperatureUnit::Fahrenheit,
        poll_interval_ms: 50, // below min 250 -> clamped
        cpu_temp_provider: CpuTempProviderPref::HwInfoOnly,
        selected_gpu_id: Some("nv-0".into()),
        check_updates_on_startup: false,
        start_with_windows: true,
        start_minimized: true,
        close_to_tray: false,
        ..WispConfig::default()
    };
    custom.save_atomic(&path).unwrap();
    let loaded = WispConfig::load_or_default(&path);
    assert_eq!(loaded.language, LanguagePreference::ChineseSimplified);
    assert_eq!(loaded.theme, ThemePreference::Dark);
    assert_eq!(loaded.tray_style, TrayStyleId::DigitalDuo);
    assert_eq!(loaded.poll_interval_ms, 250);
    assert!(!loaded.check_updates_on_startup);

    // Corrupt TOML recovers to defaults and backs up corrupt copy
    std::fs::write(&path, "not valid = [ toml :::").unwrap();
    let recovered = WispConfig::load_or_default(&path);
    assert_eq!(recovered.tray_style, TrayStyleId::WispFlame);
    assert!(dir.path().join("config.corrupt.toml").exists());
}

#[test]
fn i18n_resolves_system_locale_and_covers_all_keys() {
    assert_eq!(
        Language::resolve(LanguagePreference::System, Some("zh-CN")),
        Language::ChineseSimplified
    );
    assert_eq!(
        Language::resolve(LanguagePreference::System, Some("zh_Hans_SG")),
        Language::ChineseSimplified
    );
    assert_eq!(
        Language::resolve(LanguagePreference::System, Some("en-US")),
        Language::English
    );
    assert_eq!(
        Language::resolve(LanguagePreference::System, None),
        Language::English
    );
    assert_eq!(
        Language::resolve(LanguagePreference::English, Some("zh-CN")),
        Language::English
    );

    let en = I18n::new(Language::English);
    let zh = I18n::new(Language::ChineseSimplified);
    for &key in TextKey::ALL {
        assert!(!en.t(key).trim().is_empty(), "empty en string for {key:?}");
        assert!(!zh.t(key).trim().is_empty(), "empty zh string for {key:?}");
    }
}

#[test]
fn logging_prunes_old_rolling_files_only() {
    let dir = tempfile::tempdir().unwrap();
    let names = [
        "wisp.log.2026-12-20",
        "wisp.log.2026-12-21",
        "wisp.log.2026-12-22",
        "wisp.log.2026-12-23",
        "wisp.log.2026-12-24",
    ];
    for name in names {
        std::fs::write(dir.path().join(name), b"log").unwrap();
    }
    std::fs::write(dir.path().join("keep-me.txt"), b"other").unwrap();

    prune_old_logs(dir.path(), 3);

    assert!(!dir.path().join("wisp.log.2026-12-20").exists());
    assert!(!dir.path().join("wisp.log.2026-12-21").exists());
    assert!(dir.path().join("wisp.log.2026-12-22").exists());
    assert!(dir.path().join("wisp.log.2026-12-23").exists());
    assert!(dir.path().join("wisp.log.2026-12-24").exists());
    assert!(dir.path().join("keep-me.txt").exists());
}

fn sample_manifest(version: &str, prerelease: bool) -> UpdateManifest {
    let mut assets = HashMap::new();
    assets.insert(
        "windows-x64-installer".into(),
        ManifestAsset {
            name: expected_windows_installer_name(version, "x64"),
            url: format!(
                "https://github.com/1gcat/Wisp/releases/download/v{version}/Wisp-{version}-windows-x64-setup.exe"
            ),
            size: 1024 * 1024,
            sha256: "a".repeat(64),
        },
    );
    assets.insert(
        "windows-x64-portable".into(),
        ManifestAsset {
            name: expected_windows_portable_name(version, "x64"),
            url: format!(
                "https://github.com/1gcat/Wisp/releases/download/v{version}/Wisp-{version}-windows-x64-portable.zip"
            ),
            size: 512 * 1024,
            sha256: "b".repeat(64),
        },
    );
    UpdateManifest {
        schema_version: 1,
        version: version.into(),
        tag_name: format!("v{version}"),
        prerelease,
        published_at: Some("2026-12-26T00:00:00Z".into()),
        release_url: format!("https://github.com/1gcat/Wisp/releases/tag/v{version}"),
        notes: "## What's Changed\n- Initial release\n\n## Artifacts\n- setup.exe".into(),
        assets,
    }
}

#[test]
fn updater_manifest_evaluation_enforces_security_and_install_kind() {
    let m = sample_manifest("0.2.0", false);
    let installed = evaluate_manifest(&m, "0.1.0", InstallKind::WindowsInstaller, Some("x64"))
        .expect("valid manifest");
    match installed {
        ManifestCheckOutcome::Available(info) => {
            assert_eq!(info.version, "0.2.0");
            assert!(info.installer_asset.is_some());
            assert!(!info.notes.contains("## Artifacts"));
        }
        ManifestCheckOutcome::UpToDate => panic!("expected update"),
    }

    let portable = evaluate_manifest(&m, "0.1.0", InstallKind::WindowsPortable, Some("x64"))
        .expect("portable valid");
    match portable {
        ManifestCheckOutcome::Available(info) => {
            assert!(info.installer_asset.is_none());
            assert!(info.portable_download_url.is_some());
        }
        ManifestCheckOutcome::UpToDate => panic!("expected update"),
    }

    // Prerelease & older ignored
    assert_eq!(
        evaluate_manifest(
            &sample_manifest("0.2.0", true),
            "0.1.0",
            InstallKind::WindowsInstaller,
            Some("x64")
        )
        .unwrap(),
        ManifestCheckOutcome::UpToDate
    );
    assert_eq!(
        evaluate_manifest(
            &sample_manifest("0.2.0-rc.1", false),
            "0.1.0",
            InstallKind::WindowsInstaller,
            Some("x64")
        )
        .unwrap(),
        ManifestCheckOutcome::UpToDate
    );

    // Path traversal degrades installer asset to None
    let mut bad = sample_manifest("0.2.0", false);
    bad.assets.get_mut("windows-x64-installer").unwrap().name = "../evil.exe".into();
    assert!(matches!(
        evaluate_manifest(&bad, "0.1.0", InstallKind::WindowsInstaller, Some("x64")).unwrap(),
        ManifestCheckOutcome::Available(info) if info.installer_asset.is_none()
    ));

    // HTTP release_url rejected
    let mut bad_url = sample_manifest("0.2.0", false);
    bad_url.release_url = "http://github.com/1gcat/Wisp/releases/tag/v0.2.0".into();
    assert!(
        evaluate_manifest(
            &bad_url,
            "0.1.0",
            InstallKind::WindowsInstaller,
            Some("x64")
        )
        .is_err()
    );

    let trimmed = trim_release_notes("Line 1\n\n\nLine 2\n\n## 产物说明\nfoo");
    assert_eq!(trimmed, "Line 1\n\nLine 2");
}

#[tokio::test]
async fn updater_downloader_verifies_sha256_caches_and_cancels_cleanly() {
    let payload = vec![0x42_u8; 32 * 1024];
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_clone = hits.clone();
    let payload_clone = payload.clone();

    let app = Router::new()
        .route(
            "/setup.exe",
            get(move || {
                let h = hits_clone.clone();
                let data = payload_clone.clone();
                async move {
                    h.fetch_add(1, Ordering::SeqCst);
                    data
                }
            }),
        )
        .route(
            "/slow.exe",
            get(|| async {
                let stream = futures_util::stream::unfold(0_usize, |step| async move {
                    if step >= 20 {
                        return None;
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    Some((Ok::<_, std::io::Error>(vec![b'x'; 512]), step + 1))
                });
                Body::from_stream(stream)
            }),
        );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let dir = tempfile::tempdir().unwrap();
    let asset = InstallerAsset {
        name: "Wisp-0.2.0-windows-x64-setup.exe".into(),
        download_url: format!("http://{addr}/setup.exe"),
        size: payload.len() as u64,
        sha256: sha256_hex(&payload),
    };

    // Fresh download
    let out = download_verified_installer(
        &reqwest::Client::new(),
        &asset,
        dir.path(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), payload);
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // Valid cache reused with 0 new requests
    let out2 = download_verified_installer(
        &reqwest::Client::new(),
        &asset,
        dir.path(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .unwrap();
    assert_eq!(out2, out);
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // Tampered cache rejected and re-downloaded
    std::fs::write(&out, vec![0x99_u8; payload.len()]).unwrap();
    download_verified_installer(
        &reqwest::Client::new(),
        &asset,
        dir.path(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 2);
    assert_eq!(std::fs::read(&out).unwrap(), payload);

    // Cancellation removes .part
    let slow_asset = InstallerAsset {
        name: "Wisp-0.3.0-windows-x64-setup.exe".into(),
        download_url: format!("http://{addr}/slow.exe"),
        size: 20 * 512,
        sha256: "c".repeat(64),
    };
    let cancel = CancellationToken::new();
    let trigger = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(80)).await;
        trigger.cancel();
    });
    let err = download_verified_installer(
        &reqwest::Client::new(),
        &slow_asset,
        dir.path(),
        cancel,
        |_| {},
    )
    .await
    .unwrap_err();
    assert!(matches!(err, DownloadError::Cancelled));
    assert!(
        !dir.path()
            .join("Wisp-0.3.0-windows-x64-setup.exe.part")
            .exists()
    );

    server.abort();
}

#[tokio::test]
async fn update_manager_handles_startup_and_manual_check_transitions() {
    let app = Router::new().route("/fail", get(|| async { StatusCode::INTERNAL_SERVER_ERROR }));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let dir = tempfile::tempdir().unwrap();
    let manager = UpdateManager::new_for_test(
        "0.1.0",
        InstallKind::WindowsInstaller,
        Some("x64"),
        vec![format!("http://{addr}/fail")],
        PathBuf::from(dir.path()),
    );

    // Startup failure resets silently to Idle
    manager.check_now(CheckTrigger::Startup).await;
    assert_eq!(manager.snapshot(), UpdateState::Idle);

    // Manual failure enters Failed(Check)
    manager.check_now(CheckTrigger::Manual).await;
    assert!(matches!(
        manager.snapshot(),
        UpdateState::Failed {
            stage: UpdateFailureStage::Check,
            ..
        }
    ));

    server.abort();
}
