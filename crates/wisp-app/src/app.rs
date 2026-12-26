//! Main CPUI `App` implementation coordinating background telemetry, system tray,
//! Windows theme monitoring, single-instance activations, and auto-updates.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use cpui::{App, AppControl, Bitmap, Options, Ui, Waker, Window};
use cpui_desktop::{SingleInstance, Tray, TrayEvent};
use parking_lot::{Mutex, RwLock};
use tracing::{debug, info, warn};
use wisp_core::config::WispConfig;
use wisp_core::i18n::I18n;
use wisp_core::model::{
    CpuTempProviderPref, HardwareSnapshot, MetricPoint, MetricSeries, ResolvedTheme,
    ThemePreference, TrayMetricMode, TrayStyleId,
};
use wisp_core::paths::AppPaths;
use wisp_core::updater::{CheckTrigger, UpdateManager, UpdateState};
use wisp_platform::shell::{InstallerLaunchResult, launch_installer, open_folder, open_url};
use wisp_platform::theme::{
    WindowsSystemThemes, apply_tray_menu_theme, query_system_themes, start_theme_watcher,
};
use wisp_sensors::HardwareMonitor;
use wisp_tray_art::TrayRenderInput;

use crate::theme::{cpui_theme_for, wisp_dark_theme, wisp_light_theme};
use crate::tray::{
    MENU_CHECK_UPDATES, MENU_QUIT, MENU_STYLE_PREFIX, MENU_TOGGLE_WINDOW, build_tray_menu,
    format_tray_tooltip, render_tray_bitmap,
};
use crate::views::{
    ActiveTab, PreviewStage, UiActions, ViewContext, render_appearance_view, render_header,
    render_monitor_view, render_sensors_updates_view,
};

/// Desktop application ID for Windows taskbar, single-instance lock, and tray identity.
pub const APP_ID: &str = "io.1gcat.Wisp";
pub const WINDOW_WIDTH: f32 = 860.0;
pub const WINDOW_HEIGHT: f32 = 578.0;
const HISTORY_CAPACITY: usize = 60;

/// Live background runtime shared across telemetry, theme watcher, and updater tasks.
struct RuntimeServices {
    tokio: tokio::runtime::Runtime,
    snapshot: Arc<RwLock<HardwareSnapshot>>,
    system_themes: Arc<RwLock<WindowsSystemThemes>>,
    poll_interval_ms: Arc<AtomicU64>,
    cpu_provider: Arc<RwLock<CpuTempProviderPref>>,
    selected_gpu_id: Arc<RwLock<Option<String>>>,
    updater: Arc<UpdateManager>,
    waker_slot: Arc<Mutex<Option<Waker>>>,
    quit_requested: Arc<AtomicBool>,
    pawnio_detected: Arc<AtomicBool>,
    hwinfo_active: Arc<AtomicBool>,
    telemetry_dirty: Arc<AtomicBool>,
}

/// Top-level CPUI application state for **Wisp**.
pub struct WispApp {
    config: WispConfig,
    paths: AppPaths,
    tab: ActiveTab,
    preview_stage: PreviewStage,
    snapshot: HardwareSnapshot,
    cpu_history: MetricSeries,
    gpu_history: MetricSeries,
    system_themes: WindowsSystemThemes,
    applied_theme: Option<ResolvedTheme>,
    applied_tray_menu_theme: Option<ResolvedTheme>,
    update_state: UpdateState,
    brand_icon: Bitmap,
    live_tray_icon: Bitmap,
    style_previews: Vec<(TrayStyleId, Bitmap)>,
    last_preview_key: Option<(PreviewStage, TrayMetricMode, ResolvedTheme, u64)>,
    last_tray_menu_key: Option<(
        bool,
        TrayStyleId,
        wisp_core::model::Language,
        Option<String>,
    )>,
    last_tray_tooltip: String,
    tray: Option<Tray>,
    tray_initialized: bool,
    single_instance: Option<SingleInstance>,
    runtime: Option<RuntimeServices>,
    startup_update_triggered: bool,
    window_visible_cache: bool,
    pawnio_detected: bool,
    hwinfo_active: bool,
}

impl WispApp {
    /// Constructs a full desktop Wisp application backed by live Windows telemetry,
    /// system tray, theme monitoring, and async auto-updater.
    #[must_use]
    pub fn new_live(
        config: WispConfig,
        paths: AppPaths,
        single_instance: SingleInstance,
        start_minimized: bool,
    ) -> Self {
        let tokio = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("wisp-async")
            .build()
            .expect("build tokio runtime");

        let system_themes = query_system_themes();
        let snapshot_shared = Arc::new(RwLock::new(HardwareSnapshot::empty()));
        let system_themes_shared = Arc::new(RwLock::new(system_themes));
        let poll_interval_ms = Arc::new(AtomicU64::new(config.poll_interval_ms));
        let cpu_provider = Arc::new(RwLock::new(config.cpu_temp_provider));
        let selected_gpu_id = Arc::new(RwLock::new(config.selected_gpu_id.clone()));
        let updater = Arc::new(UpdateManager::new());
        let waker_slot: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));
        let quit_requested = Arc::new(AtomicBool::new(false));
        let pawnio_detected = Arc::new(AtomicBool::new(false));
        let hwinfo_active = Arc::new(AtomicBool::new(false));
        let telemetry_dirty = Arc::new(AtomicBool::new(false));

        // Spawn dedicated hardware telemetry polling thread (zero UI-thread blocking)
        {
            let snap_ref = snapshot_shared.clone();
            let poll_ref = poll_interval_ms.clone();
            let prov_ref = cpu_provider.clone();
            let gpu_ref = selected_gpu_id.clone();
            let waker_ref = waker_slot.clone();
            let pawnio_ref = pawnio_detected.clone();
            let hwinfo_ref = hwinfo_active.clone();
            let dirty_ref = telemetry_dirty.clone();

            let _ = std::thread::Builder::new()
                .name("wisp-sensors".to_string())
                .spawn(move || {
                    let mut monitor = HardwareMonitor::new();
                    pawnio_ref.store(monitor.is_pawnio_installed(), Ordering::Relaxed);
                    // Prime PDH delta counters cleanly on startup
                    let _ = monitor.sample(*prov_ref.read(), gpu_ref.read().clone());
                    std::thread::sleep(Duration::from_millis(220));

                    loop {
                        let pref = *prov_ref.read();
                        let gpu_sel = gpu_ref.read().clone();
                        let sample = monitor.sample(pref, gpu_sel);
                        hwinfo_ref.store(monitor.is_hwinfo_active(), Ordering::Relaxed);
                        *snap_ref.write() = sample;
                        dirty_ref.store(true, Ordering::Release);
                        if let Some(w) = waker_ref.lock().as_ref() {
                            w.wake();
                        }
                        let wait_ms = poll_ref.load(Ordering::Relaxed).clamp(250, 10_000);
                        std::thread::sleep(Duration::from_millis(wait_ms));
                    }
                });
        }

        // Start zero-polling Windows theme watcher
        {
            let themes_ref = system_themes_shared.clone();
            let waker_ref = waker_slot.clone();
            if let Err(err) = start_theme_watcher(move |themes| {
                *themes_ref.write() = themes;
                if let Some(w) = waker_ref.lock().as_ref() {
                    w.wake();
                }
            }) {
                warn!(error = %err, "failed to start Windows theme registry watcher");
            }
        }

        let initial_snapshot = HardwareSnapshot::empty();
        let brand_icon = render_brand_icon_bitmap();
        let live_tray_icon = render_tray_bitmap(
            config.tray_style,
            &TrayRenderInput::from_snapshot(
                &initial_snapshot,
                config.tray_metric_mode,
                config.temperature_unit,
                system_themes.taskbar,
            ),
            64,
        );

        let mut app = Self {
            config,
            paths,
            tab: ActiveTab::Monitor,
            preview_stage: PreviewStage::Live,
            snapshot: initial_snapshot,
            cpu_history: MetricSeries::with_capacity(HISTORY_CAPACITY),
            gpu_history: MetricSeries::with_capacity(HISTORY_CAPACITY),
            system_themes,
            applied_theme: None,
            applied_tray_menu_theme: None,
            update_state: UpdateState::Idle,
            brand_icon,
            live_tray_icon,
            style_previews: Vec::new(),
            last_preview_key: None,
            last_tray_menu_key: None,
            last_tray_tooltip: String::new(),
            tray: None,
            tray_initialized: false,
            single_instance: Some(single_instance),
            runtime: Some(RuntimeServices {
                tokio,
                snapshot: snapshot_shared,
                system_themes: system_themes_shared,
                poll_interval_ms,
                cpu_provider,
                selected_gpu_id,
                updater,
                waker_slot,
                quit_requested,
                pawnio_detected,
                hwinfo_active,
                telemetry_dirty,
            }),
            startup_update_triggered: false,
            window_visible_cache: !start_minimized,
            pawnio_detected: false,
            hwinfo_active: false,
        };
        app.sync_tray_menu_theme();
        app.refresh_style_previews();
        app
    }

    /// Constructs a deterministic headless instance for `cpui-test` verification and promo renders.
    #[must_use]
    pub fn new_headless(
        config: WispConfig,
        paths: AppPaths,
        snapshot: HardwareSnapshot,
        system_theme: ResolvedTheme,
    ) -> Self {
        let system_themes = WindowsSystemThemes {
            app: system_theme,
            taskbar: system_theme,
        };
        let mut cpu_history = MetricSeries::with_capacity(HISTORY_CAPACITY);
        let mut gpu_history = MetricSeries::with_capacity(HISTORY_CAPACITY);
        cpu_history.push(MetricPoint::new(
            snapshot.timestamp_ms,
            Some(snapshot.cpu.usage_percent),
            snapshot.cpu.temperature_c,
        ));
        if let Some(gpu) = snapshot.active_gpu() {
            gpu_history.push(MetricPoint::new(
                snapshot.timestamp_ms,
                gpu.usage_percent,
                gpu.temperature_c,
            ));
        }

        let brand_icon = render_brand_icon_bitmap();
        let live_tray_icon = render_tray_bitmap(
            config.tray_style,
            &TrayRenderInput::from_snapshot(
                &snapshot,
                config.tray_metric_mode,
                config.temperature_unit,
                system_themes.taskbar,
            ),
            64,
        );

        let mut app = Self {
            config,
            paths,
            tab: ActiveTab::Monitor,
            preview_stage: PreviewStage::Live,
            snapshot,
            cpu_history,
            gpu_history,
            system_themes,
            applied_theme: None,
            applied_tray_menu_theme: None,
            update_state: UpdateState::Idle,
            brand_icon,
            live_tray_icon,
            style_previews: Vec::new(),
            last_preview_key: None,
            last_tray_menu_key: None,
            last_tray_tooltip: String::new(),
            tray: None,
            tray_initialized: true,
            single_instance: None,
            runtime: None,
            startup_update_triggered: true,
            window_visible_cache: true,
            pawnio_detected: false,
            hwinfo_active: false,
        };
        app.sync_tray_menu_theme();
        app.refresh_style_previews();
        app
    }

    /// Seeds realistic multi-point sparkline curves (used for tests and demo studio renders).
    pub fn seed_history(&mut self, cpu_points: &[MetricPoint], gpu_points: &[MetricPoint]) {
        self.cpu_history = MetricSeries::with_capacity(HISTORY_CAPACITY);
        for &pt in cpu_points {
            self.cpu_history.push(pt);
        }
        self.gpu_history = MetricSeries::with_capacity(HISTORY_CAPACITY);
        for &pt in gpu_points {
            self.gpu_history.push(pt);
        }
    }

    pub fn set_update_state_for_test(&mut self, state: UpdateState) {
        self.update_state = state;
    }

    pub fn set_active_tab(&mut self, tab: ActiveTab) {
        self.tab = tab;
    }

    #[must_use]
    pub fn config(&self) -> &WispConfig {
        &self.config
    }

    #[must_use]
    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    /// Returns the resolved theme last synchronized to the Windows native tray context menu.
    #[must_use]
    pub fn applied_tray_menu_theme(&self) -> Option<ResolvedTheme> {
        self.applied_tray_menu_theme
    }

    /// Updates cached Windows OS themes and immediately synchronizes tray icon & context menu theme,
    /// including while Wisp is running minimized in the system tray without an open window.
    pub fn apply_system_themes(&mut self, next: WindowsSystemThemes) {
        if next == self.system_themes {
            return;
        }
        self.system_themes = next;
        self.sync_tray_menu_theme();
        self.refresh_live_tray_icon();
        self.refresh_style_previews();
    }

    /// Reconciles `config.start_with_windows` against the actual Windows registry state so the
    /// Settings UI never disagrees with installer tasks or Windows Task Manager Startup Apps.
    ///
    /// Returns `true` when `config.start_with_windows` was updated.
    pub fn reconcile_autostart_state(config: &mut WispConfig, os_enabled: Option<bool>) -> bool {
        let Some(actual) = os_enabled else {
            return false;
        };
        if config.start_with_windows != actual {
            config.start_with_windows = actual;
            true
        } else {
            false
        }
    }

    fn sync_autostart_from_os(&mut self) {
        if self.runtime.is_none() {
            return;
        }
        match wisp_platform::autostart::is_autostart_enabled() {
            Ok(actual) => {
                if Self::reconcile_autostart_state(&mut self.config, Some(actual)) {
                    info!(
                        start_with_windows = actual,
                        "re-synchronized autostart state from Windows registry"
                    );
                    if let Err(err) = self.config.save_atomic(&self.paths.config_file) {
                        warn!(error = %err, "failed to persist synced autostart config");
                    }
                }
            }
            Err(err) => {
                warn!(error = %err, "failed to refresh Windows autostart state");
            }
        }
    }

    /// Standard CPUI window `Options` for Wisp's main window.
    #[must_use]
    pub fn window_options(theme_pref: ThemePreference) -> Options {
        let appearance = match theme_pref {
            ThemePreference::System => cpui::Appearance::System,
            ThemePreference::Light => cpui::Appearance::Light,
            ThemePreference::Dark => cpui::Appearance::Dark,
        };
        Options::new("Wisp")
            .size(WINDOW_WIDTH, WINDOW_HEIGHT)
            .min_size(740, 540)
            .centered()
            .app_id(APP_ID)
            .appearance(appearance)
            .themes(wisp_light_theme(), wisp_dark_theme())
            .icon(render_brand_icon_bitmap())
    }

    fn resolved_ui_theme(&self) -> ResolvedTheme {
        self.config.theme.resolve(self.system_themes.app)
    }

    fn current_i18n(&self) -> I18n {
        I18n::from_preference(self.config.language)
    }

    fn sync_from_runtime(&mut self) {
        let Some(rt) = &self.runtime else {
            return;
        };

        let next_themes = *rt.system_themes.read();
        let telemetry_updated = rt.telemetry_dirty.swap(false, Ordering::AcqRel);
        self.update_state = rt.updater.snapshot();
        self.pawnio_detected = rt.pawnio_detected.load(Ordering::Relaxed);
        self.hwinfo_active = rt.hwinfo_active.load(Ordering::Relaxed);

        if telemetry_updated {
            let next = rt.snapshot.read().clone();
            if next.timestamp_ms > 0 {
                self.cpu_history.push(MetricPoint::new(
                    next.timestamp_ms,
                    Some(next.cpu.usage_percent),
                    next.cpu.temperature_c,
                ));
                if let Some(gpu) = next.active_gpu() {
                    self.gpu_history.push(MetricPoint::new(
                        next.timestamp_ms,
                        gpu.usage_percent,
                        gpu.temperature_c,
                    ));
                }
                self.snapshot = next;
                self.system_themes = next_themes;
                self.sync_tray_menu_theme();
                self.refresh_live_tray_icon();
                self.refresh_style_previews();
                return;
            }
        }

        self.apply_system_themes(next_themes);
    }

    fn live_tray_render_input(&self) -> TrayRenderInput {
        TrayRenderInput::from_snapshot(
            &self.snapshot,
            self.config.tray_metric_mode,
            self.config.temperature_unit,
            self.system_themes.taskbar,
        )
    }

    fn render_native_tray_bitmap(&self, input: &TrayRenderInput) -> Bitmap {
        let native_size = wisp_platform::query_tray_icon_size();
        render_tray_bitmap(self.config.tray_style, input, native_size)
    }

    fn refresh_live_tray_icon(&mut self) {
        let input = self.live_tray_render_input();
        self.live_tray_icon = render_tray_bitmap(self.config.tray_style, &input, 64);

        if let Some(tray) = &self.tray {
            let native_icon = self.render_native_tray_bitmap(&input);
            tray.set_icon(&native_icon);
            let tip = format_tray_tooltip(&self.snapshot, self.config.temperature_unit);
            if tip != self.last_tray_tooltip {
                tray.set_tooltip(&tip);
                self.last_tray_tooltip = tip;
            }
        }
    }

    fn refresh_style_previews(&mut self) {
        let key = (
            self.preview_stage,
            self.config.tray_metric_mode,
            self.system_themes.taskbar,
            if self.preview_stage == PreviewStage::Live {
                self.snapshot.timestamp_ms
            } else {
                0
            },
        );
        if self.last_preview_key == Some(key) && !self.style_previews.is_empty() {
            return;
        }
        self.last_preview_key = Some(key);

        let input = match self.preview_stage.to_thermal_stage() {
            Some(stage) => TrayRenderInput::preview_for_stage(
                stage,
                self.config.tray_metric_mode,
                self.config.temperature_unit,
                self.system_themes.taskbar,
            ),
            None => TrayRenderInput::from_snapshot(
                &self.snapshot,
                self.config.tray_metric_mode,
                self.config.temperature_unit,
                self.system_themes.taskbar,
            ),
        };

        self.style_previews = TrayStyleId::ALL
            .iter()
            .map(|&s| (s, render_tray_bitmap(s, &input, 64)))
            .collect();
    }

    fn refresh_tray_menu_if_needed(&mut self) {
        let Some(tray) = &self.tray else {
            return;
        };
        let i18n = self.current_i18n();
        let avail_ver = match &self.update_state {
            UpdateState::Available(r)
            | UpdateState::Downloading { release: r, .. }
            | UpdateState::Installing { release: r } => Some(r.version.clone()),
            _ => None,
        };
        let key = (
            self.window_visible_cache,
            self.config.tray_style,
            i18n.language(),
            avail_ver.clone(),
        );
        if self.last_tray_menu_key.as_ref() == Some(&key) {
            return;
        }
        self.last_tray_menu_key = Some(key);
        let menu = build_tray_menu(
            i18n,
            self.window_visible_cache,
            self.config.tray_style,
            avail_ver.as_deref(),
        );
        tray.set_menu(&menu);
    }

    fn persist_config(&mut self) {
        self.config.sanitize();
        if let Some(rt) = &self.runtime {
            rt.poll_interval_ms
                .store(self.config.poll_interval_ms, Ordering::Relaxed);
            *rt.cpu_provider.write() = self.config.cpu_temp_provider;
            *rt.selected_gpu_id.write() = self.config.selected_gpu_id.clone();
        }
        self.snapshot.selected_gpu_id = self.config.selected_gpu_id.clone();
        if let Err(err) = self.config.save_atomic(&self.paths.config_file) {
            warn!(error = %err, path = %self.paths.config_file.display(), "failed to persist config.toml");
        }
        self.refresh_live_tray_icon();
        self.last_preview_key = None;
        self.refresh_style_previews();
        self.sync_tray_menu_theme();
        self.refresh_tray_menu_if_needed();
    }

    fn trigger_update_check(&self, trigger: CheckTrigger) {
        let Some(rt) = &self.runtime else {
            return;
        };
        let updater = rt.updater.clone();
        let waker_slot = rt.waker_slot.clone();
        rt.tokio.spawn(async move {
            updater.check_now(trigger).await;
            if let Some(w) = waker_slot.lock().as_ref() {
                w.wake();
            }
        });
    }

    fn trigger_installer_upgrade(&self) {
        let Some(rt) = &self.runtime else {
            return;
        };
        let updater = rt.updater.clone();
        let waker_slot = rt.waker_slot.clone();
        let quit_flag = rt.quit_requested.clone();
        rt.tokio.spawn(async move {
            let wake = || {
                if let Some(w) = waker_slot.lock().as_ref() {
                    w.wake();
                }
            };
            let Some(prepared) = updater.download_for_install(wake).await else {
                return;
            };
            match launch_installer(
                &prepared.installer_path,
                &prepared.installer_args,
                &prepared.ready_signal_path,
            )
            .await
            {
                Ok(InstallerLaunchResult::ReadyForHostExit) => {
                    info!(version = %prepared.release.version, "installer ready; exiting Wisp cleanly");
                    quit_flag.store(true, Ordering::Release);
                    wake();
                }
                Ok(InstallerLaunchResult::Cancelled) => {
                    info!("installer UAC cancelled by user");
                    updater.mark_install_cancelled(prepared.release);
                    wake();
                }
                Err(err) => {
                    warn!(error = %err, "failed to launch installer");
                    updater.mark_install_failed(prepared.release, err.to_string());
                    wake();
                }
            }
        });
    }

    fn apply_ui_actions(&mut self, actions: UiActions) {
        if let Some(enable) = actions.autostart_toggled
            && self.runtime.is_some()
        {
            let write_result = std::env::current_exe()
                .map_err(|e| wisp_platform::PlatformError::AutostartFailed(e.to_string()))
                .and_then(|exe| {
                    wisp_platform::autostart::set_autostart_enabled(
                        enable,
                        &exe,
                        self.config.start_minimized,
                    )
                });
            if let Err(err) = write_result {
                warn!(error = %err, "failed updating Windows autostart registry entry");
                let actual = wisp_platform::autostart::is_autostart_enabled()
                    .ok()
                    .unwrap_or(!enable);
                self.config.start_with_windows = actual;
            }
        }
        if actions.config_changed {
            self.persist_config();
        }
        if actions.open_data_folder {
            let _ = self.paths.ensure_dirs();
            if let Err(err) = open_folder(&self.paths.root_dir) {
                warn!(error = %err, "failed to open data folder");
            }
        }
        if actions.open_logs_folder {
            let _ = self.paths.ensure_dirs();
            if let Err(err) = open_folder(&self.paths.logs_dir) {
                warn!(error = %err, "failed to open logs folder");
            }
        }
        if let Some(url) = actions.open_url
            && let Err(err) = open_url(&url)
        {
            warn!(url = %url, error = %err, "failed to open external URL");
        }
        if actions.check_updates_now {
            self.trigger_update_check(CheckTrigger::Manual);
        }
        if actions.start_installer_update {
            self.trigger_installer_upgrade();
        }
        if actions.cancel_update_download
            && let Some(rt) = &self.runtime
        {
            rt.updater.cancel_download();
        }
    }
    fn sync_tray_menu_theme(&mut self) {
        let resolved = self.resolved_ui_theme();
        if self.applied_tray_menu_theme == Some(resolved) {
            return;
        }
        let applied = apply_tray_menu_theme(resolved);
        debug!(
            ?resolved,
            applied, "synchronized Windows tray context menu theme"
        );
        self.applied_tray_menu_theme = Some(resolved);
    }

    fn apply_cpui_theme(&mut self, ui: &mut Ui<'_>, resolved: ResolvedTheme) {
        if self.applied_theme != Some(resolved) {
            let cur = ui.theme();
            let mut next = cpui_theme_for(resolved);
            next.motion = cur.motion;
            next.motion_effects = cur.motion_effects;
            ui.set_theme(next);
            self.applied_theme = Some(resolved);
        }
        self.sync_tray_menu_theme();
    }
}

impl App for WispApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        // Apply live theme whenever preference or OS theme changes
        let resolved = self.resolved_ui_theme();
        self.apply_cpui_theme(ui, resolved);

        self.refresh_style_previews();

        let i18n = self.current_i18n();
        let t = ui.theme();
        let mut actions = UiActions::default();

        ui.column().fill().bg(t.background).children(|ui| {
            let ctx = ViewContext {
                i18n,
                resolved_theme: resolved,
                paths: &self.paths,
                snapshot: &self.snapshot,
                cpu_history: &self.cpu_history,
                gpu_history: &self.gpu_history,
                update_state: &self.update_state,
                brand_icon: &self.brand_icon,
                live_tray_icon: &self.live_tray_icon,
                style_previews: &self.style_previews,
                pawnio_detected: self.pawnio_detected,
                hwinfo_active: self.hwinfo_active,
            };

            render_header(ui, &ctx, &mut self.tab, &mut self.config, &mut actions);

            match self.tab {
                ActiveTab::Monitor => {
                    render_monitor_view(ui, &ctx, &mut self.tab, &mut self.config, &mut actions);
                }
                ActiveTab::Appearance => {
                    render_appearance_view(
                        ui,
                        &ctx,
                        &mut self.config,
                        &mut self.preview_stage,
                        &mut actions,
                    );
                }
                ActiveTab::SensorsUpdates => {
                    render_sensors_updates_view(ui, &ctx, &mut self.config, &mut actions);
                }
            }
        });

        self.apply_ui_actions(actions);

        // Apply theme immediately on the same frame if user toggled theme preference.
        let next_resolved = self.resolved_ui_theme();
        self.apply_cpui_theme(ui, next_resolved);
    }

    fn close_requested(&mut self, _window: Window) -> bool {
        // Allow window close; `update()` decides whether to keep running in tray or quit.
        true
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        if let Some(rt) = &self.runtime {
            let mut slot = rt.waker_slot.lock();
            if slot.is_none() {
                *slot = Some(app.waker());
            }
            if rt.quit_requested.load(Ordering::Acquire) {
                app.quit();
                return;
            }
        }

        if let Some(instance) = &self.single_instance {
            instance.wake_with(app.waker());
            let activations: Vec<_> = instance.activations().collect();
            for act in activations {
                if !app.windows().contains(&Window::MAIN) {
                    app.open_window(Window::MAIN, Self::window_options(self.config.theme));
                }
                app.focus_window_with_token(Window::MAIN, act.activation_token());
            }
        }

        if !self.tray_initialized {
            self.tray_initialized = true;
            let input = self.live_tray_render_input();
            let native_icon = self.render_native_tray_bitmap(&input);
            match Tray::new(APP_ID, &native_icon) {
                Ok(tray) => {
                    tray.wake_with(app.waker());
                    let tip = format_tray_tooltip(&self.snapshot, self.config.temperature_unit);
                    tray.set_tooltip(&tip);
                    self.last_tray_tooltip = tip;
                    self.tray = Some(tray);
                    self.sync_tray_menu_theme();
                    self.refresh_tray_menu_if_needed();
                }
                Err(err) => {
                    warn!(error = %err, "system tray unavailable; falling back to visible window");
                    if app.windows().is_empty() {
                        app.open_window(Window::MAIN, Self::window_options(self.config.theme));
                    }
                }
            }
        }

        if !self.startup_update_triggered {
            self.startup_update_triggered = true;
            if self.config.check_updates_on_startup {
                self.trigger_update_check(CheckTrigger::Startup);
            }
        }

        self.sync_from_runtime();

        let visible_now = app.is_window_visible(Window::MAIN);
        if visible_now != self.window_visible_cache {
            self.window_visible_cache = visible_now;
            if visible_now {
                self.sync_autostart_from_os();
            }
        }
        self.refresh_tray_menu_if_needed();

        let tray_events: Vec<TrayEvent> = self
            .tray
            .as_ref()
            .map(|t| t.events().collect())
            .unwrap_or_default();

        for event in tray_events {
            match event {
                TrayEvent::Clicked => {
                    if app.is_window_visible(Window::MAIN) {
                        app.close_window(Window::MAIN);
                    } else {
                        app.open_window(Window::MAIN, Self::window_options(self.config.theme));
                        app.focus_window(Window::MAIN);
                    }
                }
                TrayEvent::Menu(id) if id == MENU_TOGGLE_WINDOW => {
                    if app.is_window_visible(Window::MAIN) {
                        app.close_window(Window::MAIN);
                    } else {
                        app.open_window(Window::MAIN, Self::window_options(self.config.theme));
                        app.focus_window(Window::MAIN);
                    }
                }
                TrayEvent::Menu(id) if id == MENU_CHECK_UPDATES => {
                    self.tab = ActiveTab::SensorsUpdates;
                    app.open_window(Window::MAIN, Self::window_options(self.config.theme));
                    app.focus_window(Window::MAIN);
                    self.trigger_update_check(CheckTrigger::Manual);
                }
                TrayEvent::Menu(id) if id == MENU_QUIT => {
                    app.quit();
                    return;
                }
                TrayEvent::Menu(id) => {
                    if let Some(slug) = id.strip_prefix(MENU_STYLE_PREFIX)
                        && let Some(style) = TrayStyleId::from_slug(slug)
                    {
                        self.config.tray_style = style;
                        self.persist_config();
                    }
                }
                _ => {}
            }
        }

        // Quit when the last window closes if close_to_tray is disabled or no tray icon exists.
        if app.windows().is_empty() && (!self.config.close_to_tray || self.tray.is_none()) {
            app.quit();
        }
    }
}

/// Loads Wisp's official brand icon (`assets/icon.png`) for window titlebar & header emblem.
#[must_use]
pub fn render_brand_icon_bitmap() -> Bitmap {
    const LOGO_PNG: &[u8] = include_bytes!("../../../assets/icon.png");
    Bitmap::from_png(LOGO_PNG).unwrap_or_else(|_| {
        let input = TrayRenderInput {
            cpu_usage_percent: 62.0,
            cpu_temp_c: Some(42.0),
            gpu_usage_percent: Some(54.0),
            gpu_temp_c: Some(72.0),
            metric_mode: TrayMetricMode::CpuAndGpu,
            temp_unit: wisp_core::model::TemperatureUnit::Celsius,
            taskbar_theme: ResolvedTheme::Dark,
        };
        render_tray_bitmap(TrayStyleId::WispFlame, &input, 64)
    })
}
