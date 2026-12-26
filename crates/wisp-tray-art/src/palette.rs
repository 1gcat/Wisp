//! Harmonious thermal & taskbar-adaptive color palettes for Wisp tray icons.

use tiny_skia::Color;
use wisp_core::model::{ResolvedTheme, ThermalStage, UtilizationStage};

/// Canonical sRGB triplet for each [`ThermalStage`].
#[must_use]
pub const fn stage_rgb(stage: ThermalStage) -> (u8, u8, u8) {
    match stage {
        ThermalStage::Unknown => (148, 163, 184), // Mist Slate #94A3B8
        ThermalStage::Cool => (56, 189, 248),     // Ice Sky #38BDF8
        ThermalStage::Normal => (45, 212, 191),   // Ethereal Teal #2DD4BF
        ThermalStage::Elevated => (245, 158, 11), // Luminous Amber #F59E0B
        ThermalStage::Hot => (251, 113, 133),     // Ember Coral #FB7185
        ThermalStage::Critical => (239, 68, 68),  // Critical Crimson #EF4444
    }
}

/// Lighter highlight companion color for luminous gradients and peak ticks.
#[must_use]
pub const fn stage_highlight_rgb(stage: ThermalStage) -> (u8, u8, u8) {
    match stage {
        ThermalStage::Unknown => (203, 213, 225),
        ThermalStage::Cool => (186, 230, 253),
        ThermalStage::Normal => (153, 246, 228),
        ThermalStage::Elevated => (253, 230, 138),
        ThermalStage::Hot => (254, 205, 211),
        ThermalStage::Critical => (254, 202, 202),
    }
}

/// Fallback accent based on utilization when temperature is unavailable (`ThermalStage::Unknown`).
#[must_use]
pub const fn fallback_usage_rgb(stage: UtilizationStage) -> (u8, u8, u8) {
    match stage {
        UtilizationStage::Idle => (56, 189, 248),
        UtilizationStage::Light => (45, 212, 191),
        UtilizationStage::Moderate => (52, 211, 153),
        UtilizationStage::Heavy => (245, 158, 11),
        UtilizationStage::Saturated => (239, 68, 68),
    }
}

#[must_use]
pub fn effective_color(temp_stage: ThermalStage, usage_stage: UtilizationStage) -> Color {
    let (r, g, b) = if temp_stage == ThermalStage::Unknown {
        fallback_usage_rgb(usage_stage)
    } else {
        stage_rgb(temp_stage)
    };
    Color::from_rgba8(r, g, b, 255)
}

#[must_use]
pub fn effective_highlight(temp_stage: ThermalStage, usage_stage: UtilizationStage) -> Color {
    let (r, g, b) = if temp_stage == ThermalStage::Unknown {
        let base = fallback_usage_rgb(usage_stage);
        (
            base.0.saturating_add(45),
            base.1.saturating_add(45),
            base.2.saturating_add(45),
        )
    } else {
        stage_highlight_rgb(temp_stage)
    };
    Color::from_rgba8(r, g, b, 255)
}

#[derive(Debug, Clone, Copy)]
pub struct TaskbarChrome {
    pub badge_bg: Color,
    pub badge_border: Color,
    pub track: Color,
}

#[must_use]
pub fn taskbar_chrome(theme: ResolvedTheme) -> TaskbarChrome {
    match theme {
        ResolvedTheme::Dark => TaskbarChrome {
            badge_bg: Color::from_rgba8(13, 18, 30, 238),
            badge_border: Color::from_rgba8(255, 255, 255, 42),
            track: Color::from_rgba8(255, 255, 255, 36),
        },
        ResolvedTheme::Light => TaskbarChrome {
            badge_bg: Color::from_rgba8(24, 32, 48, 236),
            badge_border: Color::from_rgba8(15, 23, 42, 72),
            track: Color::from_rgba8(255, 255, 255, 48),
        },
    }
}
