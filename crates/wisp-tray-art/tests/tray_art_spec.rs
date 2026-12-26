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
