//! System tray bitmap rendering, localized context menu construction, and tooltip formatting.

use cpui::Bitmap;
use cpui_desktop::{TrayItem, TrayMenu};
use wisp_core::i18n::{I18n, TextKey};
use wisp_core::model::{HardwareSnapshot, TemperatureUnit, TrayStyleId};
use wisp_tray_art::{TrayRenderInput, render_tray_icon};

pub const MENU_TOGGLE_WINDOW: &str = "toggle-window";
pub const MENU_CHECK_UPDATES: &str = "check-updates";
pub const MENU_QUIT: &str = "quit";
pub const MENU_STYLE_PREFIX: &str = "style:";

/// Converts a procedural high-DPI `wisp-tray-art` render into a `cpui::Bitmap`.
#[must_use]
pub fn render_tray_bitmap(style: TrayStyleId, input: &TrayRenderInput, size: u32) -> Bitmap {
    let buf = render_tray_icon(style, input, size);
    Bitmap::from_rgba(buf.width, buf.height, buf.rgba).expect("valid RGBA tray icon buffer")
}

/// Builds the localized Windows tray right-click menu including live style switching.
#[must_use]
pub fn build_tray_menu(
    i18n: I18n,
    window_visible: bool,
    active_style: TrayStyleId,
    available_update: Option<&str>,
) -> TrayMenu {
    let toggle_label = if window_visible {
        i18n.t(TextKey::TrayHideWindow)
    } else {
        i18n.t(TextKey::TrayShowWindow)
    };

    let mut style_menu = TrayMenu::new();
    for &style in TrayStyleId::ALL {
        let id = format!("{MENU_STYLE_PREFIX}{}", style.slug());
        style_menu = style_menu
            .item(TrayItem::new(id, i18n.tray_style_name(style)).checked(style == active_style));
    }

    let update_label = match available_update {
        Some(ver) => format!("{} (v{ver})", i18n.t(TextKey::TrayUpdateBadge)),
        None => i18n.t(TextKey::TrayCheckUpdates).to_string(),
    };

    TrayMenu::new()
        .item(TrayItem::new(MENU_TOGGLE_WINDOW, toggle_label))
        .separator()
        .submenu(i18n.t(TextKey::TrayStylesMenu), style_menu)
        .item(TrayItem::new(MENU_CHECK_UPDATES, update_label))
        .separator()
        .item(TrayItem::new(MENU_QUIT, i18n.t(TextKey::TrayQuit)))
}

/// Formats a compact, <= 127-char Windows tray hover tooltip with live CPU & GPU telemetry.
#[must_use]
pub fn format_tray_tooltip(snapshot: &HardwareSnapshot, unit: TemperatureUnit) -> String {
    let cpu_t = unit.format_short(snapshot.cpu.temperature_c);
    let cpu_u = snapshot.cpu.usage_percent.round().clamp(0.0, 100.0) as u32;

    let text = if let Some(gpu) = snapshot.active_gpu() {
        let gpu_t = unit.format_short(gpu.temperature_c);
        let gpu_u = gpu
            .usage_percent
            .map(|u| u.round().clamp(0.0, 100.0) as u32);
        match gpu_u {
            Some(u) => format!("Wisp · CPU {cpu_t} ({cpu_u}%) · GPU {gpu_t} ({u}%)"),
            None => format!("Wisp · CPU {cpu_t} ({cpu_u}%) · GPU {gpu_t}"),
        }
    } else {
        format!("Wisp · CPU {cpu_t} ({cpu_u}%)")
    };

    text.chars().take(127).collect()
}
