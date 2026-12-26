use wisp_core::model::{ResolvedTheme, TemperatureUnit, ThermalStage, TrayMetricMode, TrayStyleId};
use wisp_tray_art::{TrayRenderInput, render_tray_icon, stage_rgb};

fn sample_input(
    cpu_u: f32,
    cpu_t: Option<f32>,
    gpu_u: Option<f32>,
    gpu_t: Option<f32>,
) -> TrayRenderInput {
    TrayRenderInput {
        cpu_usage_percent: cpu_u,
        cpu_temp_c: cpu_t,
        gpu_usage_percent: gpu_u,
        gpu_temp_c: gpu_t,
        metric_mode: TrayMetricMode::CpuAndGpu,
        temp_unit: TemperatureUnit::Celsius,
        taskbar_theme: ResolvedTheme::Dark,
    }
}

fn pixel_diff_bytes(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b.iter()).filter(|(x, y)| x != y).count()
}

#[test]
fn all_five_styles_render_valid_non_empty_rgba_at_multiple_sizes() {
    let input = sample_input(42.0, Some(58.0), Some(67.0), Some(71.0));
    for &style in TrayStyleId::ALL {
        for size in [16_u32, 32, 64] {
            let buf = render_tray_icon(style, &input, size);
            assert_eq!(buf.width, size);
            assert_eq!(buf.height, size);
            assert_eq!(buf.rgba.len(), (size * size * 4) as usize);
            let visible_pixels = buf
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[3] > 20)
                .count();
            assert!(
                visible_pixels > (size * size) as usize / 8,
                "style {style:?} at {size}px drew too few visible pixels ({visible_pixels})"
            );
        }
    }
}

#[test]
fn all_five_styles_are_visually_distinct_from_each_other() {
    let input = sample_input(48.0, Some(62.0), Some(73.0), Some(74.0));
    let rendered: Vec<_> = TrayStyleId::ALL
        .iter()
        .map(|&s| (s, render_tray_icon(s, &input, 64)))
        .collect();
    for i in 0..rendered.len() {
        for j in (i + 1)..rendered.len() {
            let diff = pixel_diff_bytes(&rendered[i].1.rgba, &rendered[j].1.rgba);
            assert!(
                diff > 200,
                "styles {:?} and {:?} look too similar (diff={diff})",
                rendered[i].0,
                rendered[j].0
            );
        }
    }
}

#[test]
fn every_style_reacts_visibly_across_thermal_and_load_stages() {
    let cool_idle = sample_input(8.0, Some(34.0), Some(5.0), Some(32.0));
    let warm_mid = sample_input(55.0, Some(71.0), Some(62.0), Some(73.0));
    let critical_max = sample_input(98.0, Some(93.0), Some(99.0), Some(91.0));

    for &style in TrayStyleId::ALL {
        let a = render_tray_icon(style, &cool_idle, 64);
        let b = render_tray_icon(style, &warm_mid, 64);
        let c = render_tray_icon(style, &critical_max, 64);
        assert!(
            pixel_diff_bytes(&a.rgba, &b.rgba) > 100,
            "{style:?}: cool vs warm unchanged"
        );
        assert!(
            pixel_diff_bytes(&b.rgba, &c.rgba) > 100,
            "{style:?}: warm vs critical unchanged"
        );
    }
}

#[test]
fn handles_missing_nan_and_out_of_range_values_without_panicking() {
    let tricky = TrayRenderInput {
        cpu_usage_percent: f32::NAN,
        cpu_temp_c: None,
        gpu_usage_percent: Some(180.0),
        gpu_temp_c: Some(-10.0),
        metric_mode: TrayMetricMode::CpuAndGpu,
        temp_unit: TemperatureUnit::Fahrenheit,
        taskbar_theme: ResolvedTheme::Light,
    };
    for &style in TrayStyleId::ALL {
        for mode in [
            TrayMetricMode::CpuAndGpu,
            TrayMetricMode::CpuOnly,
            TrayMetricMode::GpuOnly,
        ] {
            let mut input = tricky.clone();
            input.metric_mode = mode;
            let buf = render_tray_icon(style, &input, 32);
            assert_eq!(buf.rgba.len(), 32 * 32 * 4);
        }
    }
}

#[test]
fn thermal_stage_palette_has_distinct_colors_for_all_stages() {
    let stages = [
        ThermalStage::Unknown,
        ThermalStage::Cool,
        ThermalStage::Normal,
        ThermalStage::Elevated,
        ThermalStage::Hot,
        ThermalStage::Critical,
    ];
    for i in 0..stages.len() {
        for j in (i + 1)..stages.len() {
            assert_ne!(stage_rgb(stages[i]), stage_rgb(stages[j]));
        }
    }
}

fn alpha_bounding_box(rgba: &[u8], size: u32, alpha_threshold: u8) -> Option<(u32, u32, u32, u32)> {
    let mut min_x = size;
    let mut min_y = size;
    let mut max_x = 0_u32;
    let mut max_y = 0_u32;
    let mut found = false;

    for y in 0..size {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            if rgba[idx + 3] >= alpha_threshold {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    found.then_some((min_x, min_y, max_x, max_y))
}

fn foreground_bounding_box(rgba: &[u8], size: u32) -> Option<(u32, u32, u32, u32)> {
    let mut min_x = size;
    let mut min_y = size;
    let mut max_x = 0_u32;
    let mut max_y = 0_u32;
    let mut found = false;

    for y in 0..size {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            let [r, g, b, a] = [rgba[idx], rgba[idx + 1], rgba[idx + 2], rgba[idx + 3]];
            // Distinguish luminous telemetry artwork from the dark slate badge backdrop (r,g,b <= ~55).
            let max_ch = r.max(g).max(b);
            if a >= 180 && max_ch >= 95 {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    found.then_some((min_x, min_y, max_x, max_y))
}

#[test]
fn all_five_styles_fill_full_bleed_tray_bounds_to_maximize_visual_size() {
    let active = sample_input(78.0, Some(74.0), Some(84.0), Some(82.0));

    for &style in TrayStyleId::ALL {
        // Every style must reach edge-to-edge across all standard Windows DPI tray icon sizes.
        for size in [16_u32, 20, 24, 28, 32, 40, 64] {
            let buf = render_tray_icon(style, &active, size);
            let (min_x, min_y, max_x, max_y) = alpha_bounding_box(&buf.rgba, size, 80)
                .unwrap_or_else(|| panic!("{style:?} at {size}px had no opaque pixels"));
            assert_eq!(
                (min_x, min_y, max_x, max_y),
                (0, 0, size - 1, size - 1),
                "{style:?} at {size}px leaves wasted transparent margin around tray slot"
            );
        }

        // Foreground telemetry graphics (not just the dark backdrop) must fill >= 78% of the canvas.
        let hi = render_tray_icon(style, &active, 64);
        let (fx0, fy0, fx1, fy1) = foreground_bounding_box(&hi.rgba, 64)
            .unwrap_or_else(|| panic!("{style:?} had no luminous foreground pixels"));
        let fg_w = fx1 - fx0 + 1;
        let fg_h = fy1 - fy0 + 1;
        assert!(
            fg_w >= 50 || fg_h >= 50,
            "{style:?} foreground artwork too small inside 64px slot: {fg_w}x{fg_h} (bbox {fx0},{fy0}..{fx1},{fy1})"
        );
    }
}

#[test]
fn digital_duo_renders_three_digit_fahrenheit_cleanly_at_native_dpi_sizes() {
    let hot_f = TrayRenderInput {
        cpu_usage_percent: 96.0,
        cpu_temp_c: Some(93.0), // 199°F (3 digits)
        gpu_usage_percent: Some(98.0),
        gpu_temp_c: Some(89.0), // 192°F (3 digits)
        metric_mode: TrayMetricMode::CpuAndGpu,
        temp_unit: TemperatureUnit::Fahrenheit,
        taskbar_theme: ResolvedTheme::Dark,
    };

    for size in [16_u32, 20, 24, 32, 64] {
        let buf = render_tray_icon(TrayStyleId::DigitalDuo, &hot_f, size);
        assert_eq!(buf.rgba.len(), (size * size * 4) as usize);
        let (fx0, fy0, fx1, fy1) = foreground_bounding_box(&buf.rgba, size)
            .expect("3-digit DigitalDuo must render visible bright digits");
        assert!(
            fx1 - fx0 + 1 >= (size * 70) / 100,
            "3-digit DigitalDuo too narrow at {size}px: bbox {fx0},{fy0}..{fx1},{fy1}"
        );
    }
}
