#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Wisp desktop executable entry point.

use anyhow::{Context as _, Result};
use cpui_desktop::{Acquired, SingleInstance};
use tracing::{info, warn};
use wisp_app::{APP_ID, WispApp};
use wisp_core::config::WispConfig;
use wisp_core::logging::init_logging;
use wisp_core::paths::AppPaths;

fn main() -> Result<()> {
    let instance = match SingleInstance::acquire(APP_ID) {
        Ok(Acquired::Held(inst)) => inst,
        Ok(Acquired::Forwarded) => return Ok(()),
        Err(err) => {
            eprintln!("Wisp single-instance error: {err}");
            return Ok(());
        }
    };

    let paths = AppPaths::resolve().context("resolve Wisp application directories")?;
    paths
        .ensure_dirs()
        .context("initialize Wisp data and log directories")?;

    let _log_guard = init_logging(&paths.logs_dir).context("initialize structured logging")?;
    let mut config = WispConfig::load_or_default(&paths.config_file);

    // Reconcile autostart preference with Windows' real registry state (e.g., installer task or
    // Windows Task Manager Startup Apps) so the Settings toggle never disagrees with the OS.
    match wisp_platform::autostart::is_autostart_enabled() {
        Ok(os_autostart) => {
            if WispApp::reconcile_autostart_state(&mut config, Some(os_autostart)) {
                info!(
                    start_with_windows = os_autostart,
                    "synchronized autostart preference from Windows registry"
                );
                if let Err(err) = config.save_atomic(&paths.config_file) {
                    warn!(error = %err, "failed to persist reconciled autostart config");
                }
            }
        }
        Err(err) => {
            warn!(error = %err, "failed to query Windows autostart registry state");
        }
    }

    let cli_minimized = std::env::args().any(|a| a == "--minimized");
    let start_minimized = cli_minimized || config.start_minimized;

    info!(
        version = env!("CARGO_PKG_VERSION"),
        install_kind = ?paths.install_kind,
        data_dir = %paths.root_dir.display(),
        start_minimized,
        "starting Wisp"
    );

    let options = WispApp::window_options(config.theme);
    let app = WispApp::new_live(config, paths, instance, start_minimized);

    if start_minimized {
        cpui::run_in_background(options, app).context("run Wisp in background tray mode")?;
    } else {
        cpui::run(options, app).context("run Wisp desktop window")?;
    }

    Ok(())
}
