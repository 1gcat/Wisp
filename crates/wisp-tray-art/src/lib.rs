//! High-precision 2x-SSAA procedural RGBA tray icon renderer for **Wisp**.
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

/// Renders `style` into a `size × size` straight RGBA icon using 2x supersampled anti-aliasing.
#[optimize(speed)]
#[must_use]
pub fn render_tray_icon(style: TrayStyleId, input: &TrayRenderInput, size: u32) -> TrayIconBuffer {
    let target = size.clamp(16, 256);
    let ss_size = target * 2;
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

    let rgba = downsample_2x_and_unpremultiply(pixmap.data(), ss_size, target);
    TrayIconBuffer {
        width: target,
        height: target,
        rgba,
    }
}

/// 2x2 box-filter downsample from `tiny-skia`'s premultiplied RGBA into straight RGBA.
#[optimize(speed)]
fn downsample_2x_and_unpremultiply(src: &[u8], src_w: u32, dst_size: u32) -> Vec<u8> {
    let mut dst = vec![0_u8; (dst_size * dst_size * 4) as usize];
    let stride = (src_w * 4) as usize;

    for y in 0..dst_size as usize {
        let sy0 = (y * 2) * stride;
        let sy1 = (y * 2 + 1) * stride;
        for x in 0..dst_size as usize {
            let sx0 = x * 8;
            let sx1 = sx0 + 4;

            let p00 = &src[sy0 + sx0..sy0 + sx0 + 4];
            let p10 = &src[sy0 + sx1..sy0 + sx1 + 4];
            let p01 = &src[sy1 + sx0..sy1 + sx0 + 4];
            let p11 = &src[sy1 + sx1..sy1 + sx1 + 4];

            let pr =
                (u32::from(p00[0]) + u32::from(p10[0]) + u32::from(p01[0]) + u32::from(p11[0]) + 2)
                    / 4;
            let pg =
                (u32::from(p00[1]) + u32::from(p10[1]) + u32::from(p01[1]) + u32::from(p11[1]) + 2)
                    / 4;
            let pb =
                (u32::from(p00[2]) + u32::from(p10[2]) + u32::from(p01[2]) + u32::from(p11[2]) + 2)
                    / 4;
            let a =
                (u32::from(p00[3]) + u32::from(p10[3]) + u32::from(p01[3]) + u32::from(p11[3]) + 2)
                    / 4;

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
