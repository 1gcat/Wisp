//! High-precision supersampled procedural RGBA tray icon renderer for **Wisp**.
//!
//! Renders five distinct styles (`WispFlame`, `ThermalRing`, `DualBars`, `DigitalDuo`,
//! `MinimalOrb`) reacting dynamically to CPU & GPU temperature stages and utilization intensity.

mod digits;
mod palette;
mod styles;

use tiny_skia::{Pixmap, Transform};
use wisp_core::model::{
    HardwareSnapshot, ResolvedTheme, TemperatureUnit, ThermalStage, TrayMetricMode, TrayStyleId,
};

pub use palette::stage_rgb;

/// Non-premultiplied (straight) RGBA pixel buffer ready for `cpui::Bitmap::from_rgba`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIconBuffer {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Telemetry & visual parameters driving tray icon rendering.
#[derive(Debug, Clone, PartialEq)]
pub struct TrayRenderInput {
    pub cpu_usage_percent: f32,
    pub cpu_temp_c: Option<f32>,
    pub gpu_usage_percent: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub metric_mode: TrayMetricMode,
    pub temp_unit: TemperatureUnit,
    pub taskbar_theme: ResolvedTheme,
}

impl TrayRenderInput {
    /// Builds a [`TrayRenderInput`] directly from a live [`HardwareSnapshot`].
    #[must_use]
    pub fn from_snapshot(
        snapshot: &HardwareSnapshot,
        metric_mode: TrayMetricMode,
        temp_unit: TemperatureUnit,
        taskbar_theme: ResolvedTheme,
    ) -> Self {
        let active_gpu = snapshot.active_gpu();
        Self {
            cpu_usage_percent: snapshot.cpu.usage_percent,
            cpu_temp_c: snapshot.cpu.temperature_c,
            gpu_usage_percent: active_gpu.and_then(|g| g.usage_percent),
            gpu_temp_c: active_gpu.and_then(|g| g.temperature_c),
            metric_mode,
            temp_unit,
            taskbar_theme,
        }
    }

    /// Generates a synthetic preview sample for a given [`ThermalStage`] so Settings can preview
    /// every style across Cool -> Normal -> Elevated -> Hot -> Critical interactively.
    #[must_use]
    pub const fn preview_for_stage(
        stage: ThermalStage,
        metric_mode: TrayMetricMode,
        temp_unit: TemperatureUnit,
        taskbar_theme: ResolvedTheme,
    ) -> Self {
        let (cpu_u, cpu_t, gpu_u, gpu_t) = match stage {
            ThermalStage::Unknown => (12.0, None, Some(8.0), None),
            ThermalStage::Cool => (14.0, Some(36.0), Some(10.0), Some(34.0)),
            ThermalStage::Normal => (38.0, Some(54.0), Some(46.0), Some(56.0)),
            ThermalStage::Elevated => (64.0, Some(71.0), Some(72.0), Some(73.0)),
            ThermalStage::Hot => (84.0, Some(83.0), Some(89.0), Some(84.0)),
            ThermalStage::Critical => (97.0, Some(94.0), Some(99.0), Some(92.0)),
        };
        Self {
            cpu_usage_percent: cpu_u,
            cpu_temp_c: cpu_t,
            gpu_usage_percent: gpu_u,
            gpu_temp_c: gpu_t,
            metric_mode,
            temp_unit,
            taskbar_theme,
        }
    }
}

/// Renders `style` into a `size × size` straight RGBA icon using supersampled anti-aliasing
/// (4x SSAA for tray & preview sizes `<= 64px`, 2x SSAA for larger sizes).
#[optimize(speed)]
#[must_use]
pub fn render_tray_icon(style: TrayStyleId, input: &TrayRenderInput, size: u32) -> TrayIconBuffer {
    let target = size.clamp(16, 256);
    let ss_factor = if target <= 64 { 4 } else { 2 };
    let ss_size = target * ss_factor;
    let mut pixmap = Pixmap::new(ss_size, ss_size).expect("allocate supersampled tray pixmap");
    let scale = ss_size as f32 / 64.0;
    let transform = Transform::from_scale(scale, scale);

    match style {
        TrayStyleId::WispFlame => styles::draw_wisp_flame(&mut pixmap, transform, input),
        TrayStyleId::ThermalRing => styles::draw_thermal_ring(&mut pixmap, transform, input),
        TrayStyleId::DualBars => styles::draw_dual_bars(&mut pixmap, transform, input),
        TrayStyleId::DigitalDuo => styles::draw_digital_duo(&mut pixmap, transform, input),
        TrayStyleId::MinimalOrb => styles::draw_minimal_orb(&mut pixmap, transform, input),
    }

    let rgba = downsample_box_and_unpremultiply(pixmap.data(), ss_size, target, ss_factor);
    TrayIconBuffer {
        width: target,
        height: target,
        rgba,
    }
}

/// `factor × factor` box-filter downsample from `tiny-skia`'s premultiplied RGBA into straight RGBA.
#[optimize(speed)]
fn downsample_box_and_unpremultiply(src: &[u8], src_w: u32, dst_size: u32, factor: u32) -> Vec<u8> {
    let mut dst = vec![0_u8; (dst_size * dst_size * 4) as usize];
    let stride = (src_w * 4) as usize;
    let f = factor as usize;
    let samples = factor * factor;
    let half = samples / 2;

    for y in 0..dst_size as usize {
        for x in 0..dst_size as usize {
            let mut sum_r = 0_u32;
            let mut sum_g = 0_u32;
            let mut sum_b = 0_u32;
            let mut sum_a = 0_u32;

            let base_sy = y * f;
            let base_sx = x * f;
            for oy in 0..f {
                let row = (base_sy + oy) * stride;
                for ox in 0..f {
                    let si = row + (base_sx + ox) * 4;
                    sum_r += u32::from(src[si]);
                    sum_g += u32::from(src[si + 1]);
                    sum_b += u32::from(src[si + 2]);
                    sum_a += u32::from(src[si + 3]);
                }
            }

            let pr = (sum_r + half) / samples;
            let pg = (sum_g + half) / samples;
            let pb = (sum_b + half) / samples;
            let a = (sum_a + half) / samples;

            let di = (y * dst_size as usize + x) * 4;
            if a == 0 {
                dst[di..di + 4].copy_from_slice(&[0, 0, 0, 0]);
            } else if a == 255 {
                dst[di] = pr as u8;
                dst[di + 1] = pg as u8;
                dst[di + 2] = pb as u8;
                dst[di + 3] = 255;
            } else {
                dst[di] = ((pr * 255 + a / 2) / a).min(255) as u8;
                dst[di + 1] = ((pg * 255 + a / 2) / a).min(255) as u8;
                dst[di + 2] = ((pb * 255 + a / 2) / a).min(255) as u8;
                dst[di + 3] = a as u8;
            }
        }
    }
    dst
}
