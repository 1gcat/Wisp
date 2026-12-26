//! Wisp bespoke CPUI light ("Alabaster Mist") and dark ("Obsidian Mist") themes
//! plus thermal stage semantic color helpers aligned with `wisp-tray-art`.

use cpui::{Color, Theme, Tone};
use wisp_core::model::{ResolvedTheme, ThermalStage};

/// Alabaster Mist — airy, high-contrast studio light theme tailored for Wisp.
#[must_use]
pub fn wisp_light_theme() -> Theme {
    let accent = Color::hex(0x0891B2);
    Theme {
        background: Color::hex(0xF4F7FB),
        foreground: Color::hex(0x0F172A),
        surface: Color::hex(0xFFFFFF),
        muted: Color::hex(0xEBF0F7),
        muted_foreground: Color::hex(0x64748B),
        border: Color::hex(0xDCE4F0),
        border_strong: Color::hex(0xB8C5D9),
        accent,
        accent_hover: Color::hex(0x0E7490),
        accent_active: Color::hex(0x155E75),
        accent_foreground: Color::hex(0xFFFFFF),
        secondary: Color::hex(0xE6EEF8),
        secondary_foreground: Color::hex(0x0F172A),
        success: Color::hex(0x0D9488),
        warning: Color::hex(0xD97706),
        danger: Color::hex(0xDC2626),
        ring: accent.alpha(0.32),
        selection: accent.alpha(0.18),
        radius_sm: 6.0,
        radius: 8.0,
        radius_lg: 14.0,
        ..Theme::light()
    }
}

/// Obsidian Mist — deep, velvety dark instrument theme tailored for Wisp.
#[must_use]
pub fn wisp_dark_theme() -> Theme {
    let accent = Color::hex(0x22D3EE);
    Theme {
        background: Color::hex(0x0B0F17),
        foreground: Color::hex(0xF1F5F9),
        surface: Color::hex(0x121927),
        muted: Color::hex(0x1B2436),
        muted_foreground: Color::hex(0x94A3B8),
        border: Color::hex(0x232F46),
        border_strong: Color::hex(0x344666),
        accent,
        accent_hover: Color::hex(0x67E8F9),
        accent_active: Color::hex(0x06B6D4),
        accent_foreground: Color::hex(0x06202B),
        secondary: Color::hex(0x1D283D),
        secondary_foreground: Color::hex(0xE2E8F0),
        success: Color::hex(0x2DD4BF),
        warning: Color::hex(0xF59E0B),
        danger: Color::hex(0xFB7185),
        ring: accent.alpha(0.38),
        selection: accent.alpha(0.24),
        radius_sm: 6.0,
        radius: 8.0,
        radius_lg: 14.0,
        ..Theme::dark()
    }
}

#[must_use]
pub fn cpui_theme_for(resolved: ResolvedTheme) -> Theme {
    match resolved {
        ResolvedTheme::Light => wisp_light_theme(),
        ResolvedTheme::Dark => wisp_dark_theme(),
    }
}

/// Thermal stage color matching `wisp-tray-art::stage_rgb` for cross-surface visual unity.
#[must_use]
pub fn stage_color(stage: ThermalStage, is_dark: bool) -> Color {
    match (stage, is_dark) {
        (ThermalStage::Unknown, true) => Color::hex(0x94A3B8),
        (ThermalStage::Unknown, false) => Color::hex(0x64748B),
        (ThermalStage::Cool, true) => Color::hex(0x38BDF8),
        (ThermalStage::Cool, false) => Color::hex(0x0284C7),
        (ThermalStage::Normal, true) => Color::hex(0x2DD4BF),
        (ThermalStage::Normal, false) => Color::hex(0x0D9488),
        (ThermalStage::Elevated, true) => Color::hex(0xF59E0B),
        (ThermalStage::Elevated, false) => Color::hex(0xD97706),
        (ThermalStage::Hot, true) => Color::hex(0xFB7185),
        (ThermalStage::Hot, false) => Color::hex(0xE11D48),
        (ThermalStage::Critical, _) => Color::hex(0xEF4444),
    }
}

#[must_use]
pub const fn stage_tone(stage: ThermalStage) -> Tone {
    match stage {
        ThermalStage::Unknown => Tone::Neutral,
        ThermalStage::Cool => Tone::Accent,
        ThermalStage::Normal => Tone::Success,
        ThermalStage::Elevated | ThermalStage::Hot => Tone::Warning,
        ThermalStage::Critical => Tone::Danger,
    }
}
