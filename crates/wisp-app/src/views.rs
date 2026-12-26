//! Modular CPUI view rendering for Wisp's three screens:
//! 1. Monitor (live CPU/GPU arc gauges, 60s dual-series sparklines, quick tray switcher)
//! 2. Tray & Style (5 interactive dynamic tray previews, theme, language, desktop behavior)
//! 3. Sensors & Updates (CPU temp provider chain, GPU selector, storage info, Hare-style updater)

use cpui::{Bitmap, ButtonVariant, IconName, Sizing, Tone, Ui};
use wisp_core::config::WispConfig;
use wisp_core::i18n::{I18n, TextKey};
use wisp_core::model::{
    CpuTempProviderPref, CpuTempSource, HardwareSnapshot, LanguagePreference, MetricSeries,
    ResolvedTheme, TemperatureUnit, ThemePreference, ThermalStage, TrayMetricMode, TrayStyleId,
};
use wisp_core::paths::{AppPaths, InstallKind};
use wisp_core::updater::{UpdateFailureStage, UpdateState};

use crate::charts::{paint_arc_gauge, paint_sparkline_chart};
use crate::theme::{stage_color, stage_tone};

/// Active navigation tab in Wisp's top pill bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveTab {
    #[default]
    Monitor,
    Appearance,
    SensorsUpdates,
}

/// Interactive preview stage selector inside the Tray & Style gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewStage {
    #[default]
    Live,
    Cool,
    Normal,
    Elevated,
    Hot,
    Critical,
}

impl PreviewStage {
    pub const ALL: &'static [Self] = &[
        Self::Live,
        Self::Cool,
        Self::Normal,
        Self::Elevated,
        Self::Hot,
        Self::Critical,
    ];

    #[must_use]
    pub const fn to_thermal_stage(self) -> Option<ThermalStage> {
        match self {
            Self::Live => None,
            Self::Cool => Some(ThermalStage::Cool),
            Self::Normal => Some(ThermalStage::Normal),
            Self::Elevated => Some(ThermalStage::Elevated),
            Self::Hot => Some(ThermalStage::Hot),
            Self::Critical => Some(ThermalStage::Critical),
        }
    }
}

/// UI actions emitted during a frame and handled cleanly by `WispApp`.
#[derive(Debug, Default)]
pub struct UiActions {
    pub config_changed: bool,
    pub autostart_toggled: Option<bool>,
    pub open_data_folder: bool,
    pub open_logs_folder: bool,
    pub open_url: Option<String>,
    pub check_updates_now: bool,
    pub start_installer_update: bool,
    pub cancel_update_download: bool,
}

pub struct ViewContext<'a> {
    pub i18n: I18n,
    pub resolved_theme: ResolvedTheme,
    pub paths: &'a AppPaths,
    pub snapshot: &'a HardwareSnapshot,
    pub cpu_history: &'a MetricSeries,
    pub gpu_history: &'a MetricSeries,
    pub update_state: &'a UpdateState,
    pub brand_icon: &'a Bitmap,
    pub live_tray_icon: &'a Bitmap,
    pub style_previews: &'a [(TrayStyleId, Bitmap)],
    pub pawnio_detected: bool,
    pub hwinfo_active: bool,
}

/// Top header bar with brand emblem, 3-tab navigation, and 1-click theme/language toggles.
pub fn render_header(
    ui: &mut Ui<'_>,
    ctx: &ViewContext<'_>,
    tab: &mut ActiveTab,
    config: &mut WispConfig,
    actions: &mut UiActions,
) {
    let t = ui.theme();
    let i18n = ctx.i18n;
    let has_update = matches!(
        ctx.update_state,
        UpdateState::Available(_)
            | UpdateState::Downloading { .. }
            | UpdateState::Installing { .. }
    );

    ui.row()
        .w_fill()
        .px(18)
        .py(10)
        .gap(12)
        .items_center()
        .bg(t.surface)
        .border(1, t.border)
        .children(|ui| {
            // Left: Wisp logo emblem + title
            ui.row().gap(10).items_center().children(|ui| {
                ui.image(ctx.brand_icon).size(30, 30);
                ui.column().gap(1).children(|ui| {
                    ui.row().gap(6).items_center().children(|ui| {
                        ui.heading(i18n.t(TextKey::AppName));
                        let edition = if ctx.paths.install_kind == InstallKind::WindowsPortable {
                            i18n.t(TextKey::InstallModePortable)
                        } else {
                            i18n.t(TextKey::InstallModeInstalled)
                        };
                        ui.badge(edition).tone(Tone::Neutral);
                    });
                    ui.text(i18n.t(TextKey::AppTagline)).text_sm().muted();
                });
            });

            ui.spacer();

            // Center: sleek pill tab bar
            ui.row().p(3).gap(4).bg(t.muted).rounded(10).children(|ui| {
                nav_button(
                    ui,
                    *tab == ActiveTab::Monitor,
                    IconName::Monitor,
                    i18n.t(TextKey::NavMonitor),
                    || *tab = ActiveTab::Monitor,
                );
                nav_button(
                    ui,
                    *tab == ActiveTab::Appearance,
                    IconName::Palette,
                    i18n.t(TextKey::NavAppearance),
                    || *tab = ActiveTab::Appearance,
                );
                let updates_label = if has_update {
                    format!("{} •", i18n.t(TextKey::NavSensorsUpdates))
                } else {
                    i18n.t(TextKey::NavSensorsUpdates).to_string()
                };
                nav_button(
                    ui,
                    *tab == ActiveTab::SensorsUpdates,
                    IconName::Settings,
                    &updates_label,
                    || *tab = ActiveTab::SensorsUpdates,
                );
            });

            ui.spacer();

            // Right: quick 1-click theme cycle & language switch
            ui.row().gap(6).items_center().children(|ui| {
                let theme_icon = match ctx.resolved_theme {
                    ResolvedTheme::Dark => IconName::Moon,
                    ResolvedTheme::Light => IconName::Sun,
                };
                if ui
                    .button("")
                    .icon(theme_icon)
                    .variant(ButtonVariant::Ghost)
                    .small()
                    .aria_label(i18n.t(TextKey::ThemeLabel))
                    .clicked()
                {
                    config.theme = match ctx.resolved_theme {
                        ResolvedTheme::Dark => ThemePreference::Light,
                        ResolvedTheme::Light => ThemePreference::Dark,
                    };
                    actions.config_changed = true;
                }

                let lang_short = match i18n.language() {
                    wisp_core::model::Language::English => "EN",
                    wisp_core::model::Language::ChineseSimplified => "中",
                };
                if ui
                    .button(lang_short)
                    .variant(ButtonVariant::Outline)
                    .small()
                    .clicked()
                {
                    config.language = match i18n.language() {
                        wisp_core::model::Language::English => {
                            LanguagePreference::ChineseSimplified
                        }
                        wisp_core::model::Language::ChineseSimplified => {
                            LanguagePreference::English
                        }
                    };
                    actions.config_changed = true;
                }
            });
        });
}

fn nav_button(ui: &mut Ui<'_>, active: bool, icon: IconName, label: &str, on_click: impl FnOnce()) {
    let variant = if active {
        ButtonVariant::Primary
    } else {
        ButtonVariant::Ghost
    };
    if ui
        .button(label)
        .icon(icon)
        .variant(variant)
        .small()
        .clicked()
    {
        on_click();
    }
}

/// Tab 1: Live Monitor view with side-by-side CPU & GPU instrument cards and quick tray bar.
pub fn render_monitor_view(
    ui: &mut Ui<'_>,
    ctx: &ViewContext<'_>,
    tab: &mut ActiveTab,
    config: &mut WispConfig,
    actions: &mut UiActions,
) {
    let t = ui.theme();
    let i18n = ctx.i18n;
    let is_dark = ctx.resolved_theme == ResolvedTheme::Dark;

    ui.column().w_fill().p(20).gap(16).children(|ui| {
        // Primary dual-column hardware telemetry cards
        ui.row().w_fill().gap(16).children(|ui| {
            // CPU Instrument Card
            render_cpu_card(ui, ctx, tab, config, is_dark);

            // GPU Instrument Card
            render_gpu_card(ui, ctx, config, is_dark);
        });

        // Bottom live tray bar: preview + 1-click switch between all 5 tray styles
        ui.row()
            .w_fill()
            .px(16)
            .py(12)
            .gap(12)
            .items_center()
            .bg(t.surface)
            .border(1, t.border)
            .rounded(t.radius_lg)
            .children(|ui| {
                ui.image(ctx.live_tray_icon).size(28, 28);
                ui.column().gap(2).children(|ui| {
                    ui.text(i18n.t(TextKey::TrayStylesMenu)).font_bold();
                    ui.text(i18n.tray_style_desc(config.tray_style))
                        .text_sm()
                        .muted()
                        .truncate();
                });
                ui.spacer();
                ui.row().gap(6).items_center().children(|ui| {
                    for &style in TrayStyleId::ALL {
                        let selected = config.tray_style == style;
                        let variant = if selected {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Outline
                        };
                        if ui
                            .button(i18n.tray_style_name(style))
                            .variant(variant)
                            .small()
                            .clicked()
                        {
                            config.tray_style = style;
                            actions.config_changed = true;
                        }
                    }
                });
            });
    });
}

fn render_cpu_card(
    ui: &mut Ui<'_>,
    ctx: &ViewContext<'_>,
    tab: &mut ActiveTab,
    config: &WispConfig,
    is_dark: bool,
) {
    let t = ui.theme();
    let i18n = ctx.i18n;
    let cpu = &ctx.snapshot.cpu;
    let stage = cpu.thermal_stage();
    let accent = stage_color(stage, is_dark);
    let usage_color = t.accent;
    let temp_short = config.temperature_unit.format_short(cpu.temperature_c);
    let usage_short = format!("{:.0}%", cpu.usage_percent.clamp(0.0, 100.0));
    let stats = ctx.cpu_history.stats();

    ui.column()
        .w(Sizing::FILL)
        .p(18)
        .gap(14)
        .bg(t.surface)
        .border(1, t.border)
        .rounded(t.radius_lg)
        .children(|ui| {
            // Card header
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.icon(IconName::Cpu).size(18).text_color(usage_color);
                ui.heading(i18n.t(TextKey::CpuTitle));
                ui.spacer();
                ui.badge(i18n.thermal_stage(stage)).tone(stage_tone(stage));
            });

            // Model & core count subtitle
            let subtitle = if cpu.physical_cores > 0 {
                format!(
                    "{} · {}C / {}T",
                    cpu.name, cpu.physical_cores, cpu.logical_processors
                )
            } else {
                cpu.name.clone()
            };
            ui.text(subtitle).text_sm().muted().truncate();

            // Hero arc gauge + stats block
            ui.row().w_fill().gap(16).items_center().children(|ui| {
                let ts = temp_short.clone();
                let us = usage_short.clone();
                ui.canvas(116, 116).paint(move |p| {
                    paint_arc_gauge(p, cpu.usage_percent, &ts, &us, accent);
                });

                ui.column().w(Sizing::FILL).gap(10).children(|ui| {
                    ui.row()
                        .w_fill()
                        .justify_between()
                        .items_center()
                        .children(|ui| {
                            ui.text(i18n.t(TextKey::Temperature)).text_sm().muted();
                            ui.text(&temp_short)
                                .mono()
                                .font_bold()
                                .text_size(20)
                                .text_color(accent);
                        });
                    ui.row()
                        .w_fill()
                        .justify_between()
                        .items_center()
                        .children(|ui| {
                            ui.text(i18n.t(TextKey::Utilization)).text_sm().muted();
                            ui.text(&usage_short).mono().font_bold().text_size(20);
                        });

                    // Min / Avg / Peak strip
                    ui.row()
                        .w_fill()
                        .p(8)
                        .gap(8)
                        .justify_between()
                        .bg(t.muted)
                        .rounded(8)
                        .children(|ui| {
                            stat_pill(
                                ui,
                                i18n.t(TextKey::Min),
                                &config.temperature_unit.format_short(stats.temp_min),
                            );
                            stat_pill(
                                ui,
                                i18n.t(TextKey::Average),
                                &config.temperature_unit.format_short(stats.temp_avg),
                            );
                            stat_pill(
                                ui,
                                i18n.t(TextKey::Peak),
                                &config.temperature_unit.format_short(stats.temp_max),
                            );
                        });
                });
            });

            // 60-second dual-series sparkline area graph
            let history = ctx.cpu_history.clone();
            let u_leg = i18n.t(TextKey::Utilization);
            let t_leg = i18n.t(TextKey::Temperature);
            ui.canvas(Sizing::FILL, 114).paint(move |p| {
                paint_sparkline_chart(p, &history, usage_color, accent, u_leg, t_leg);
            });

            // Provenance footer
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.text(format!(
                    "{}: {}",
                    i18n.t(TextKey::SensorSource),
                    i18n.cpu_temp_source(cpu.temp_source)
                ))
                .text_sm()
                .muted();
                ui.spacer();
                if cpu.temp_source == CpuTempSource::StaticAcpi
                    && ui
                        .button("PawnIO / HWiNFO")
                        .icon(IconName::Info)
                        .variant(ButtonVariant::Link)
                        .small()
                        .clicked()
                {
                    *tab = ActiveTab::SensorsUpdates;
                }
            });
        });
}

fn render_gpu_card(ui: &mut Ui<'_>, ctx: &ViewContext<'_>, config: &WispConfig, is_dark: bool) {
    let t = ui.theme();
    let i18n = ctx.i18n;
    let gpu = ctx.snapshot.active_gpu();

    let (gpu_name, usage_val, temp_c, stage, vram_text, source_label) = if let Some(g) = gpu {
        let vram = match (g.vram_used_mb, g.vram_total_mb) {
            (Some(used), Some(total)) if total > 0 => format!(
                "{} {:.1} / {:.1} GB",
                i18n.t(TextKey::Vram),
                used as f32 / 1024.0,
                total as f32 / 1024.0
            ),
            (None, Some(total)) if total > 0 => {
                format!("{} {:.1} GB", i18n.t(TextKey::Vram), total as f32 / 1024.0)
            }
            _ => String::new(),
        };
        (
            g.name.clone(),
            g.usage_percent.unwrap_or(0.0),
            g.temperature_c,
            g.thermal_stage(),
            vram,
            i18n.gpu_source(g.source),
        )
    } else {
        (
            i18n.t(TextKey::NoGpuDetected).to_string(),
            0.0,
            None,
            ThermalStage::Unknown,
            String::new(),
            i18n.t(TextKey::SourceUnavailable),
        )
    };

    let accent = stage_color(stage, is_dark);
    let usage_color = if is_dark {
        cpui::Color::hex(0x34D399)
    } else {
        cpui::Color::hex(0x059669)
    };
    let temp_short = config.temperature_unit.format_short(temp_c);
    let usage_short = if gpu.and_then(|g| g.usage_percent).is_some() {
        format!("{:.0}%", usage_val.clamp(0.0, 100.0))
    } else {
        "--%".to_string()
    };
    let stats = ctx.gpu_history.stats();

    ui.column()
        .w(Sizing::FILL)
        .p(18)
        .gap(14)
        .bg(t.surface)
        .border(1, t.border)
        .rounded(t.radius_lg)
        .children(|ui| {
            // Card header
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.icon(IconName::Flame).size(18).text_color(accent);
                ui.heading(i18n.t(TextKey::GpuTitle));
                ui.spacer();
                ui.badge(i18n.thermal_stage(stage)).tone(stage_tone(stage));
            });

            // Hardware adapter name
            ui.text(&gpu_name).text_sm().muted().truncate();

            // Hero gauge + metrics
            ui.row().w_fill().gap(16).items_center().children(|ui| {
                let ts = temp_short.clone();
                let us = usage_short.clone();
                ui.canvas(116, 116).paint(move |p| {
                    paint_arc_gauge(p, usage_val, &ts, &us, accent);
                });

                ui.column().w(Sizing::FILL).gap(10).children(|ui| {
                    ui.row()
                        .w_fill()
                        .justify_between()
                        .items_center()
                        .children(|ui| {
                            ui.text(i18n.t(TextKey::Temperature)).text_sm().muted();
                            ui.text(&temp_short)
                                .mono()
                                .font_bold()
                                .text_size(20)
                                .text_color(accent);
                        });
                    ui.row()
                        .w_fill()
                        .justify_between()
                        .items_center()
                        .children(|ui| {
                            ui.text(i18n.t(TextKey::Utilization)).text_sm().muted();
                            ui.text(&usage_short).mono().font_bold().text_size(20);
                        });

                    ui.row()
                        .w_fill()
                        .p(8)
                        .gap(8)
                        .justify_between()
                        .bg(t.muted)
                        .rounded(8)
                        .children(|ui| {
                            stat_pill(
                                ui,
                                i18n.t(TextKey::Min),
                                &config.temperature_unit.format_short(stats.temp_min),
                            );
                            stat_pill(
                                ui,
                                i18n.t(TextKey::Average),
                                &config.temperature_unit.format_short(stats.temp_avg),
                            );
                            stat_pill(
                                ui,
                                i18n.t(TextKey::Peak),
                                &config.temperature_unit.format_short(stats.temp_max),
                            );
                        });
                });
            });

            // 60-second sparkline
            let history = ctx.gpu_history.clone();
            let u_leg = i18n.t(TextKey::Utilization);
            let t_leg = i18n.t(TextKey::Temperature);
            ui.canvas(Sizing::FILL, 114).paint(move |p| {
                paint_sparkline_chart(p, &history, usage_color, accent, u_leg, t_leg);
            });

            // Provenance & VRAM footer
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.text(format!(
                    "{}: {}",
                    i18n.t(TextKey::SensorSource),
                    source_label
                ))
                .text_sm()
                .muted();
                ui.spacer();
                if !vram_text.is_empty() {
                    ui.text(vram_text).text_sm().mono().muted();
                }
            });
        });
}

fn stat_pill(ui: &mut Ui<'_>, label: &str, value: &str) {
    ui.column().gap(2).items_center().children(|ui| {
        ui.text(label).text_sm().muted();
        ui.text(value).text_sm().mono().font_bold();
    });
}

/// Tab 2: Tray Icon Gallery + Appearance, Language & Desktop Behavior.
pub fn render_appearance_view(
    ui: &mut Ui<'_>,
    ctx: &ViewContext<'_>,
    config: &mut WispConfig,
    preview_stage: &mut PreviewStage,
    actions: &mut UiActions,
) {
    let t = ui.theme();
    let i18n = ctx.i18n;

    ui.scroll().h_fill().w_fill().children(|ui| {
        ui.column().w_fill().p(16).gap(12).children(|ui| {
            // Card 1: Dynamic High-Precision Tray Icon Styles
            ui.column()
                .w_fill()
                .p(14)
                .gap(10)
                .bg(t.surface)
                .border(1, t.border)
                .rounded(t.radius_lg)
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(10).children(|ui| {
                        ui.column().gap(2).children(|ui| {
                            ui.heading(i18n.t(TextKey::SectionTrayStyles));
                            ui.text(i18n.t(TextKey::TrayStylesSubtitle))
                                .text_sm()
                                .muted();
                        });
                        ui.spacer();
                        // Interactive stage previewer
                        ui.segmented(preview_stage)
                            .small()
                            .aria_label(i18n.t(TextKey::PreviewStageLabel))
                            .children(|g| {
                                for &st in PreviewStage::ALL {
                                    let label = match st {
                                        PreviewStage::Live => "Live",
                                        PreviewStage::Cool => i18n.t(TextKey::StageCool),
                                        PreviewStage::Normal => i18n.t(TextKey::StageNormal),
                                        PreviewStage::Elevated => i18n.t(TextKey::StageElevated),
                                        PreviewStage::Hot => i18n.t(TextKey::StageHot),
                                        PreviewStage::Critical => i18n.t(TextKey::StageCritical),
                                    };
                                    g.item(st, label);
                                }
                            });
                    });

                    // 5 Style Cards Row
                    ui.row().w_fill().gap(8).children(|ui| {
                        for (style, bmp) in ctx.style_previews {
                            let is_active = config.tray_style == *style;
                            let border_col = if is_active { t.accent } else { t.border };
                            let card_bg = if is_active {
                                t.accent.alpha(0.08)
                            } else {
                                t.muted.alpha(0.5)
                            };
                            ui.column()
                                .w(Sizing::FILL)
                                .p(10)
                                .gap(6)
                                .items_center()
                                .bg(card_bg)
                                .border(if is_active { 2 } else { 1 }, border_col)
                                .rounded(10)
                                .children(|ui| {
                                    ui.image(bmp).size(40, 40);
                                    if ui
                                        .button(i18n.tray_style_name(*style))
                                        .variant(if is_active {
                                            ButtonVariant::Primary
                                        } else {
                                            ButtonVariant::Secondary
                                        })
                                        .small()
                                        .w_fill()
                                        .tooltip(i18n.tray_style_desc(*style))
                                        .clicked()
                                    {
                                        config.tray_style = *style;
                                        actions.config_changed = true;
                                    }
                                    ui.text(i18n.tray_style_desc(*style))
                                        .text_sm()
                                        .muted()
                                        .truncate();
                                });
                        }
                    });

                    // Tray focus mode
                    ui.row()
                        .w_fill()
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.text(i18n.t(TextKey::TrayMetricModeLabel)).font_bold();
                            let changed = ui
                                .segmented(&mut config.tray_metric_mode)
                                .small()
                                .aria_label(i18n.t(TextKey::TrayMetricModeLabel))
                                .children(|g| {
                                    g.item(
                                        TrayMetricMode::CpuAndGpu,
                                        i18n.tray_metric_mode(TrayMetricMode::CpuAndGpu),
                                    );
                                    g.item(
                                        TrayMetricMode::CpuOnly,
                                        i18n.tray_metric_mode(TrayMetricMode::CpuOnly),
                                    );
                                    g.item(
                                        TrayMetricMode::GpuOnly,
                                        i18n.tray_metric_mode(TrayMetricMode::GpuOnly),
                                    );
                                });
                            if changed {
                                actions.config_changed = true;
                            }
                        });
                });

            // Card 2: Appearance, Language & Desktop Behavior
            ui.row().w_fill().gap(12).children(|ui| {
                // Appearance & Language
                ui.column()
                    .w(Sizing::FILL)
                    .p(14)
                    .gap(10)
                    .bg(t.surface)
                    .border(1, t.border)
                    .rounded(t.radius_lg)
                    .children(|ui| {
                        ui.heading(i18n.t(TextKey::SectionAppearance));

                        // Theme selector
                        ui.row()
                            .w_fill()
                            .items_center()
                            .justify_between()
                            .children(|ui| {
                                ui.text(i18n.t(TextKey::ThemeLabel));
                                if ui
                                    .segmented(&mut config.theme)
                                    .small()
                                    .aria_label(i18n.t(TextKey::ThemeLabel))
                                    .children(|g| {
                                        g.item(
                                            ThemePreference::System,
                                            i18n.theme_pref(ThemePreference::System),
                                        );
                                        g.item(
                                            ThemePreference::Light,
                                            i18n.theme_pref(ThemePreference::Light),
                                        );
                                        g.item(
                                            ThemePreference::Dark,
                                            i18n.theme_pref(ThemePreference::Dark),
                                        );
                                    })
                                {
                                    actions.config_changed = true;
                                }
                            });

                        // Language selector
                        ui.row()
                            .w_fill()
                            .items_center()
                            .justify_between()
                            .children(|ui| {
                                ui.text(i18n.t(TextKey::LanguageLabel));
                                if ui
                                    .segmented(&mut config.language)
                                    .small()
                                    .aria_label(i18n.t(TextKey::LanguageLabel))
                                    .children(|g| {
                                        g.item(
                                            LanguagePreference::System,
                                            i18n.lang_pref(LanguagePreference::System),
                                        );
                                        g.item(
                                            LanguagePreference::English,
                                            i18n.lang_pref(LanguagePreference::English),
                                        );
                                        g.item(
                                            LanguagePreference::ChineseSimplified,
                                            i18n.lang_pref(LanguagePreference::ChineseSimplified),
                                        );
                                    })
                                {
                                    actions.config_changed = true;
                                }
                            });

                        // Temperature Unit
                        ui.row()
                            .w_fill()
                            .items_center()
                            .justify_between()
                            .children(|ui| {
                                ui.text(i18n.t(TextKey::TempUnitLabel));
                                if ui
                                    .segmented(&mut config.temperature_unit)
                                    .small()
                                    .aria_label(i18n.t(TextKey::TempUnitLabel))
                                    .children(|g| {
                                        g.item(TemperatureUnit::Celsius, "°C");
                                        g.item(TemperatureUnit::Fahrenheit, "°F");
                                    })
                                {
                                    actions.config_changed = true;
                                }
                            });

                        // Poll interval
                        ui.row()
                            .w_fill()
                            .items_center()
                            .justify_between()
                            .children(|ui| {
                                ui.text(i18n.t(TextKey::PollIntervalLabel));
                                if ui
                                    .segmented(&mut config.poll_interval_ms)
                                    .small()
                                    .aria_label(i18n.t(TextKey::PollIntervalLabel))
                                    .children(|g| {
                                        g.item(500_u64, "500 ms");
                                        g.item(1000_u64, "1 s");
                                        g.item(2000_u64, "2 s");
                                    })
                                {
                                    actions.config_changed = true;
                                }
                            });
                    });

                // Desktop Behavior
                ui.column()
                    .w(Sizing::FILL)
                    .p(18)
                    .gap(14)
                    .bg(t.surface)
                    .border(1, t.border)
                    .rounded(t.radius_lg)
                    .children(|ui| {
                        ui.heading(i18n.t(TextKey::SectionBehavior));
                        if ui
                            .switch(
                                &mut config.start_with_windows,
                                i18n.t(TextKey::StartWithWindows),
                            )
                            .changed()
                        {
                            actions.autostart_toggled = Some(config.start_with_windows);
                            actions.config_changed = true;
                        }
                        if ui
                            .switch(&mut config.start_minimized, i18n.t(TextKey::StartMinimized))
                            .changed()
                        {
                            if config.start_with_windows {
                                actions.autostart_toggled = Some(true);
                            }
                            actions.config_changed = true;
                        }
                        if ui
                            .switch(&mut config.close_to_tray, i18n.t(TextKey::CloseToTray))
                            .changed()
                        {
                            actions.config_changed = true;
                        }
                    });
            });
        });
    });
}

/// Tab 3: Hardware Sensors, Distribution/Storage, and Auto-Updater.
pub fn render_sensors_updates_view(
    ui: &mut Ui<'_>,
    ctx: &ViewContext<'_>,
    config: &mut WispConfig,
    actions: &mut UiActions,
) {
    let t = ui.theme();
    let i18n = ctx.i18n;

    ui.scroll().h_fill().w_fill().children(|ui| {
        ui.column().w_fill().p(20).gap(16).children(|ui| {
            // Card 1: Hardware Sensor Sources
            ui.column()
                .w_fill()
                .p(18)
                .gap(12)
                .bg(t.surface)
                .border(1, t.border)
                .rounded(t.radius_lg)
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.heading(i18n.t(TextKey::SectionSensors));
                        ui.spacer();
                        ui.badge(format!(
                            "HWiNFO: {}",
                            if ctx.hwinfo_active { "OK" } else { "—" }
                        ))
                        .tone(if ctx.hwinfo_active {
                            Tone::Success
                        } else {
                            Tone::Neutral
                        });
                        ui.badge(format!(
                            "PawnIO: {}",
                            if ctx.pawnio_detected { "OK" } else { "—" }
                        ))
                        .tone(if ctx.pawnio_detected {
                            Tone::Success
                        } else {
                            Tone::Neutral
                        });
                    });

                    // CPU Temp Provider selection
                    ui.row()
                        .w_fill()
                        .items_center()
                        .justify_between()
                        .gap(12)
                        .children(|ui| {
                            ui.text(i18n.t(TextKey::CpuTempProviderLabel));
                            let provider_opts = [
                                (
                                    CpuTempProviderPref::Auto,
                                    i18n.cpu_provider_pref(CpuTempProviderPref::Auto),
                                ),
                                (
                                    CpuTempProviderPref::OfficialAcpiOnly,
                                    i18n.cpu_provider_pref(CpuTempProviderPref::OfficialAcpiOnly),
                                ),
                                (
                                    CpuTempProviderPref::HwInfoOnly,
                                    i18n.cpu_provider_pref(CpuTempProviderPref::HwInfoOnly),
                                ),
                                (
                                    CpuTempProviderPref::PawnIoOnly,
                                    i18n.cpu_provider_pref(CpuTempProviderPref::PawnIoOnly),
                                ),
                            ];
                            if ui
                                .select(&mut config.cpu_temp_provider, &provider_opts)
                                .w(260)
                                .changed()
                            {
                                actions.config_changed = true;
                            }
                        });

                    // GPU Adapter selection
                    ui.row()
                        .w_fill()
                        .items_center()
                        .justify_between()
                        .gap(12)
                        .children(|ui| {
                            ui.text(i18n.t(TextKey::GpuAdapterLabel));
                            let mut gpu_opts: Vec<(Option<String>, String)> =
                                vec![(None, i18n.t(TextKey::GpuAdapterAuto).to_string())];
                            for g in &ctx.snapshot.gpus {
                                gpu_opts.push((Some(g.id.clone()), g.name.clone()));
                            }
                            if ui
                                .select(&mut config.selected_gpu_id, &gpu_opts)
                                .w(260)
                                .changed()
                            {
                                actions.config_changed = true;
                            }
                        });

                    // Transparent desktop CPU temp guidance
                    ui.row()
                        .w_fill()
                        .p(10)
                        .gap(10)
                        .items_center()
                        .bg(t.muted)
                        .rounded(8)
                        .children(|ui| {
                            ui.icon(IconName::ShieldCheck).size(16).text_color(t.accent);
                            ui.text(i18n.t(TextKey::PawnIoGuideHint)).text_sm().muted();
                            ui.spacer();
                            if ui
                                .button("pawnio.eu")
                                .icon(IconName::ExternalLink)
                                .variant(ButtonVariant::Outline)
                                .small()
                                .clicked()
                            {
                                actions.open_url = Some("https://pawnio.eu/".to_string());
                            }
                        });
                });

            // Card 2: Edition & Storage + Card 3: Updates (2-column split)
            ui.row().w_fill().gap(16).children(|ui| {
                // Storage & Edition Card
                ui.column()
                    .w(Sizing::FILL)
                    .p(18)
                    .gap(12)
                    .bg(t.surface)
                    .border(1, t.border)
                    .rounded(t.radius_lg)
                    .children(|ui| {
                        ui.heading(i18n.t(TextKey::SectionStorage));
                        ui.row()
                            .w_fill()
                            .items_center()
                            .justify_between()
                            .children(|ui| {
                                ui.text(i18n.t(TextKey::InstallModeLabel)).muted();
                                let mode_label = match ctx.paths.install_kind {
                                    InstallKind::WindowsInstaller => {
                                        i18n.t(TextKey::InstallModeInstalled)
                                    }
                                    InstallKind::WindowsPortable => {
                                        i18n.t(TextKey::InstallModePortable)
                                    }
                                };
                                ui.badge(mode_label).tone(Tone::Accent);
                            });
                        ui.column().gap(4).children(|ui| {
                            ui.text(i18n.t(TextKey::DataDirLabel)).text_sm().muted();
                            ui.text(ctx.paths.root_dir.display().to_string())
                                .mono()
                                .text_sm()
                                .selectable();
                        });
                        ui.row().gap(8).children(|ui| {
                            if ui
                                .button(i18n.t(TextKey::OpenDataFolder))
                                .icon(IconName::FolderOpen)
                                .variant(ButtonVariant::Outline)
                                .small()
                                .clicked()
                            {
                                actions.open_data_folder = true;
                            }
                            if ui
                                .button(i18n.t(TextKey::OpenLogsFolder))
                                .icon(IconName::Folder)
                                .variant(ButtonVariant::Outline)
                                .small()
                                .clicked()
                            {
                                actions.open_logs_folder = true;
                            }
                        });
                    });

                // Software Updates Card (Hare-inspired flow)
                render_updates_card(ui, ctx, config, actions);
            });
        });
    });
}

fn render_updates_card(
    ui: &mut Ui<'_>,
    ctx: &ViewContext<'_>,
    config: &mut WispConfig,
    actions: &mut UiActions,
) {
    let t = ui.theme();
    let i18n = ctx.i18n;
    let is_installer = ctx.paths.install_kind.supports_auto_install();

    ui.column()
        .w(Sizing::FILL)
        .p(18)
        .gap(12)
        .bg(t.surface)
        .border(1, t.border)
        .rounded(t.radius_lg)
        .children(|ui| {
            ui.row()
                .w_fill()
                .items_center()
                .justify_between()
                .children(|ui| {
                    ui.heading(i18n.t(TextKey::SectionUpdates));
                    ui.badge(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .tone(Tone::Neutral);
                });

            if ui
                .switch(
                    &mut config.check_updates_on_startup,
                    i18n.t(TextKey::CheckOnStartup),
                )
                .changed()
            {
                actions.config_changed = true;
            }

            match ctx.update_state {
                UpdateState::Idle => {
                    ui.row().gap(8).children(|ui| {
                        if ui
                            .button(i18n.t(TextKey::CheckNow))
                            .icon(IconName::Refresh)
                            .variant(ButtonVariant::Secondary)
                            .small()
                            .clicked()
                        {
                            actions.check_updates_now = true;
                        }
                    });
                }
                UpdateState::Checking => {
                    ui.text(i18n.t(TextKey::UpdateChecking)).text_sm().muted();
                    ui.progress(None);
                }
                UpdateState::UpToDate { .. } => {
                    ui.row().gap(8).items_center().children(|ui| {
                        ui.badge(i18n.t(TextKey::UpdateUpToDate))
                            .icon(IconName::Check)
                            .success();
                        ui.spacer();
                        if ui
                            .button(i18n.t(TextKey::CheckNow))
                            .icon(IconName::Refresh)
                            .variant(ButtonVariant::Ghost)
                            .small()
                            .clicked()
                        {
                            actions.check_updates_now = true;
                        }
                    });
                }
                UpdateState::Available(release) => {
                    ui.row().gap(8).items_center().children(|ui| {
                        ui.badge(format!(
                            "{}: v{}",
                            i18n.t(TextKey::UpdateAvailableTitle),
                            release.version
                        ))
                        .primary();
                    });
                    if !release.notes.is_empty() {
                        ui.column()
                            .w_fill()
                            .p(10)
                            .bg(t.muted)
                            .rounded(8)
                            .children(|ui| {
                                ui.text(&release.notes).text_sm();
                            });
                    }
                    ui.row().gap(8).children(|ui| {
                        if is_installer && release.installer_asset.is_some() {
                            if ui
                                .button(i18n.t(TextKey::UpdateDownloadAndInstall))
                                .icon(IconName::Download)
                                .primary()
                                .small()
                                .clicked()
                            {
                                actions.start_installer_update = true;
                            }
                        } else if ui
                            .button(i18n.t(TextKey::UpdateOpenDownloadPage))
                            .icon(IconName::ExternalLink)
                            .primary()
                            .small()
                            .clicked()
                        {
                            actions.open_url = Some(release.preferred_manual_url().to_string());
                        }
                    });
                }
                UpdateState::Downloading {
                    release,
                    downloaded_bytes,
                    total_bytes,
                } => {
                    let frac = total_bytes
                        .filter(|&tot| tot > 0)
                        .map(|tot| *downloaded_bytes as f64 / tot as f64);
                    ui.text(format!(
                        "{} (v{}) · {:.1} MB",
                        i18n.t(TextKey::UpdateDownloading),
                        release.version,
                        *downloaded_bytes as f64 / (1024.0 * 1024.0)
                    ))
                    .text_sm();
                    ui.progress(frac);
                    if ui
                        .button(i18n.t(TextKey::UpdateCancelDownload))
                        .variant(ButtonVariant::Outline)
                        .small()
                        .clicked()
                    {
                        actions.cancel_update_download = true;
                    }
                }
                UpdateState::Installing { release } => {
                    ui.text(format!(
                        "{} (v{})",
                        i18n.t(TextKey::UpdateInstalling),
                        release.version
                    ))
                    .text_sm();
                    ui.progress(None);
                }
                UpdateState::Failed {
                    stage,
                    message,
                    release,
                } => {
                    let title = match stage {
                        UpdateFailureStage::Check => i18n.t(TextKey::UpdateFailedCheck),
                        UpdateFailureStage::Download => i18n.t(TextKey::UpdateFailedDownload),
                        UpdateFailureStage::Install => i18n.t(TextKey::UpdateFailedInstall),
                    };
                    ui.badge(title).icon(IconName::Alert).danger();
                    ui.text(message).text_sm().muted();
                    ui.row().gap(8).children(|ui| {
                        if ui
                            .button(i18n.t(TextKey::UpdateRetry))
                            .icon(IconName::Refresh)
                            .variant(ButtonVariant::Secondary)
                            .small()
                            .clicked()
                        {
                            if release.is_some() && is_installer {
                                actions.start_installer_update = true;
                            } else {
                                actions.check_updates_now = true;
                            }
                        }
                        if let Some(rel) = release
                            && ui
                                .button(i18n.t(TextKey::UpdateOpenDownloadPage))
                                .icon(IconName::ExternalLink)
                                .variant(ButtonVariant::Outline)
                                .small()
                                .clicked()
                        {
                            actions.open_url = Some(rel.preferred_manual_url().to_string());
                        }
                    });
                }
            }
        });
}
