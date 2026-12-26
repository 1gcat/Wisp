//! Five distinct, designer-grade procedural tray icon styles on a 64x64 logical coordinate space.

use std::f32::consts::PI;

use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LinearGradient, Paint, PathBuilder, Pixmap, Point,
    RadialGradient, SpreadMode, Stroke, Transform,
};
use wisp_core::model::{ThermalStage, TrayMetricMode, UtilizationStage};

use crate::TrayRenderInput;
use crate::digits::{draw_digits, fill_rounded_rect, format_tray_digits};
use crate::palette::{effective_color, effective_highlight, taskbar_chrome};

struct ResolvedMetrics {
    primary_usage: f32,
    primary_temp_stage: ThermalStage,
    primary_color: Color,
    primary_highlight: Color,
    secondary_usage: Option<f32>,
    secondary_temp_stage: ThermalStage,
    secondary_color: Color,
    secondary_highlight: Color,
    single_mode: bool,
    cpu_display_temp: Option<f32>,
    gpu_display_temp: Option<f32>,
}

fn resolve_metrics(input: &TrayRenderInput) -> ResolvedMetrics {
    let cpu_u = sanitize_percent(input.cpu_usage_percent);
    let gpu_u = input.gpu_usage_percent.map(sanitize_percent);
    let cpu_t_stage = ThermalStage::from_celsius(input.cpu_temp_c);
    let gpu_t_stage = ThermalStage::from_celsius(input.gpu_temp_c);
    let cpu_u_stage = UtilizationStage::from_percent(cpu_u);
    let gpu_u_stage = UtilizationStage::from_percent(gpu_u.unwrap_or(0.0));

    let cpu_col = effective_color(cpu_t_stage, cpu_u_stage);
    let cpu_hi = effective_highlight(cpu_t_stage, cpu_u_stage);
    let gpu_col = effective_color(gpu_t_stage, gpu_u_stage);
    let gpu_hi = effective_highlight(gpu_t_stage, gpu_u_stage);

    let cpu_disp = input
        .cpu_temp_c
        .filter(|v| v.is_finite())
        .map(|c| input.temp_unit.convert(c));
    let gpu_disp = input
        .gpu_temp_c
        .filter(|v| v.is_finite())
        .map(|c| input.temp_unit.convert(c));

    match input.metric_mode {
        TrayMetricMode::CpuAndGpu => ResolvedMetrics {
            primary_usage: cpu_u,
            primary_temp_stage: cpu_t_stage,
            primary_color: cpu_col,
            primary_highlight: cpu_hi,
            secondary_usage: gpu_u.or(Some(0.0)),
            secondary_temp_stage: gpu_t_stage,
            secondary_color: gpu_col,
            secondary_highlight: gpu_hi,
            single_mode: false,
            cpu_display_temp: cpu_disp,
            gpu_display_temp: gpu_disp,
        },
        TrayMetricMode::CpuOnly => ResolvedMetrics {
            primary_usage: cpu_u,
            primary_temp_stage: cpu_t_stage,
            primary_color: cpu_col,
            primary_highlight: cpu_hi,
            secondary_usage: None,
            secondary_temp_stage: cpu_t_stage,
            secondary_color: cpu_col,
            secondary_highlight: cpu_hi,
            single_mode: true,
            cpu_display_temp: cpu_disp,
            gpu_display_temp: None,
        },
        TrayMetricMode::GpuOnly => ResolvedMetrics {
            primary_usage: gpu_u.unwrap_or(0.0),
            primary_temp_stage: gpu_t_stage,
            primary_color: gpu_col,
            primary_highlight: gpu_hi,
            secondary_usage: None,
            secondary_temp_stage: gpu_t_stage,
            secondary_color: gpu_col,
            secondary_highlight: gpu_hi,
            single_mode: true,
            cpu_display_temp: gpu_disp,
            gpu_display_temp: None,
        },
    }
}

fn sanitize_percent(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 100.0)
    } else {
        0.0
    }
}

fn draw_badge_frame(pixmap: &mut Pixmap, transform: Transform, input: &TrayRenderInput) {
    let chrome = taskbar_chrome(input.taskbar_theme);
    let mut bg_paint = Paint::default();
    bg_paint.set_color(chrome.badge_bg);
    bg_paint.anti_alias = true;
    // Full-bleed edge-to-edge rounded square maximizes the fixed Windows 16x16 DIP tray slot.
    fill_rounded_rect(pixmap, transform, 0.0, 0.0, 64.0, 64.0, 9.0, &bg_paint);

    // Subtle crisp inner rim stroke flush with the 64x64 bounds.
    let mut pb = PathBuilder::new();
    let (x, y, w, h, r) = (0.75, 0.75, 62.5, 62.5, 8.25);
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    if let Some(path) = pb.finish() {
        let mut border = Paint::default();
        border.set_color(chrome.badge_border);
        border.anti_alias = true;
        let stroke = Stroke {
            width: 1.5,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &border, &stroke, transform, None);
    }
}

/// Style 1: **Wisp Flame** — Dual luminous rising wisp ribbons echoing the Wisp brand logo.
pub fn draw_wisp_flame(pixmap: &mut Pixmap, transform: Transform, input: &TrayRenderInput) {
    let m = resolve_metrics(input);
    draw_badge_frame(pixmap, transform, input);

    let peak_stage = m.primary_temp_stage.max(m.secondary_temp_stage);
    let glow_col = if m.primary_temp_stage >= m.secondary_temp_stage {
        m.primary_color
    } else {
        m.secondary_color
    };

    // Subtle ambient aura inside full-bleed badge
    if let Some(shader) = RadialGradient::new(
        Point::from_xy(32.0, 38.0),
        0.0,
        Point::from_xy(32.0, 38.0),
        34.0,
        vec![
            GradientStop::new(0.0, with_alpha(glow_col, 0.36)),
            GradientStop::new(1.0, with_alpha(glow_col, 0.0)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        let glow = Paint {
            shader,
            anti_alias: true,
            ..Paint::default()
        };
        fill_rounded_rect(pixmap, transform, 0.5, 0.5, 63.0, 63.0, 8.5, &glow);
    }

    if m.single_mode {
        draw_single_wisp_ribbon(
            pixmap,
            transform,
            32.0,
            m.primary_usage,
            m.primary_color,
            m.primary_highlight,
            1.55,
        );
    } else {
        // Left wisp = CPU, Right wisp = GPU
        draw_single_wisp_ribbon(
            pixmap,
            transform,
            17.8,
            m.primary_usage,
            m.primary_color,
            m.primary_highlight,
            1.0,
        );
        draw_single_wisp_ribbon(
            pixmap,
            transform,
            46.2,
            m.secondary_usage.unwrap_or(0.0),
            m.secondary_color,
            m.secondary_highlight,
            1.0,
        );
    }

    // Floating thermal spark above crest when warm/hot/critical
    if peak_stage >= ThermalStage::Elevated {
        let spark_r = match peak_stage {
            ThermalStage::Elevated => 3.8,
            ThermalStage::Hot => 4.6,
            _ => 5.4,
        };
        if let Some(dot) = PathBuilder::from_circle(32.0, 8.5, spark_r) {
            let mut sp = Paint::default();
            sp.set_color(Color::from_rgba8(254, 243, 199, 250));
            sp.anti_alias = true;
            pixmap.fill_path(&dot, &sp, FillRule::Winding, transform, None);
        }
    }
}

fn draw_single_wisp_ribbon(
    pixmap: &mut Pixmap,
    transform: Transform,
    cx: f32,
    usage_percent: f32,
    base: Color,
    highlight: Color,
    width_scale: f32,
) {
    let frac = (usage_percent / 100.0).clamp(0.0, 1.0);
    let bottom_y = 60.5;
    let height = 29.0 + frac * 26.5; // 29..55.5 logical units tall
    let top_y = bottom_y - height;
    let half_w = (9.2 + frac * 3.0) * width_scale;

    let mut pb = PathBuilder::new();
    pb.move_to(cx, bottom_y);
    pb.cubic_to(
        cx - half_w * 1.12,
        bottom_y - height * 0.25,
        cx - half_w * 0.92,
        top_y + height * 0.35,
        cx + half_w * 0.10,
        top_y,
    );
    pb.cubic_to(
        cx + half_w * 0.92,
        top_y + height * 0.34,
        cx + half_w * 1.05,
        bottom_y - height * 0.22,
        cx,
        bottom_y,
    );
    pb.close();

    if let Some(path) = pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        if let Some(grad) = LinearGradient::new(
            Point::from_xy(cx, bottom_y),
            Point::from_xy(cx, top_y),
            vec![
                GradientStop::new(0.0, base),
                GradientStop::new(0.72, highlight),
                GradientStop::new(1.0, Color::from_rgba8(255, 255, 255, 245)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            paint.shader = grad;
        } else {
            paint.set_color(base);
        }
        pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
    }
}

/// Style 2: **Thermal Ring** — Concentric twin radial arc gauges (outer CPU, inner GPU).
pub fn draw_thermal_ring(pixmap: &mut Pixmap, transform: Transform, input: &TrayRenderInput) {
    let m = resolve_metrics(input);
    let chrome = taskbar_chrome(input.taskbar_theme);
    draw_badge_frame(pixmap, transform, input);

    let start_deg = 135.0_f32;
    let full_sweep = 270.0_f32;

    if m.single_mode {
        stroke_arc(
            pixmap,
            transform,
            32.0,
            32.0,
            24.5,
            start_deg,
            full_sweep,
            10.2,
            chrome.track,
        );
        let sweep = (m.primary_usage / 100.0).max(0.06) * full_sweep;
        stroke_arc(
            pixmap,
            transform,
            32.0,
            32.0,
            24.5,
            start_deg,
            sweep,
            10.2,
            m.primary_color,
        );
    } else {
        // Outer ring = CPU (pushed flush toward the full-bleed tray edge)
        stroke_arc(
            pixmap,
            transform,
            32.0,
            32.0,
            25.8,
            start_deg,
            full_sweep,
            7.4,
            chrome.track,
        );
        let cpu_sweep = (m.primary_usage / 100.0).max(0.06) * full_sweep;
        stroke_arc(
            pixmap,
            transform,
            32.0,
            32.0,
            25.8,
            start_deg,
            cpu_sweep,
            7.4,
            m.primary_color,
        );

        // Inner ring = GPU
        stroke_arc(
            pixmap,
            transform,
            32.0,
            32.0,
            15.5,
            start_deg,
            full_sweep,
            6.6,
            chrome.track,
        );
        let gpu_sweep = (m.secondary_usage.unwrap_or(0.0) / 100.0).max(0.06) * full_sweep;
        stroke_arc(
            pixmap,
            transform,
            32.0,
            32.0,
            15.5,
            start_deg,
            gpu_sweep,
            6.6,
            m.secondary_color,
        );
    }

    // Center thermal indicator core
    let core_color = if m.primary_temp_stage >= m.secondary_temp_stage {
        m.primary_highlight
    } else {
        m.secondary_highlight
    };
    if let Some(core) = PathBuilder::from_circle(32.0, 32.0, 5.4) {
        let mut p = Paint::default();
        p.set_color(core_color);
        p.anti_alias = true;
        pixmap.fill_path(&core, &p, FillRule::Winding, transform, None);
    }
}

#[allow(clippy::too_many_arguments)]
fn stroke_arc(
    pixmap: &mut Pixmap,
    transform: Transform,
    cx: f32,
    cy: f32,
    radius: f32,
    start_deg: f32,
    sweep_deg: f32,
    width: f32,
    color: Color,
) {
    let steps = ((sweep_deg.abs() / 6.0).ceil() as usize).clamp(4, 64);
    let mut pb = PathBuilder::new();
    for i in 0..=steps {
        let deg = start_deg + sweep_deg * (i as f32 / steps as f32);
        let rad = deg * (PI / 180.0);
        let x = cx + radius * rad.cos();
        let y = cy + radius * rad.sin();
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, transform, None);
    }
}

/// Style 3: **Dual Bars** — High-DPI split vertical telemetry pillars with crisp peak caps.
pub fn draw_dual_bars(pixmap: &mut Pixmap, transform: Transform, input: &TrayRenderInput) {
    let m = resolve_metrics(input);
    let chrome = taskbar_chrome(input.taskbar_theme);
    draw_badge_frame(pixmap, transform, input);

    let bar_top = 4.0;
    let bar_h = 56.0;

    if m.single_mode {
        draw_vertical_bar(
            pixmap,
            transform,
            10.0,
            bar_top,
            44.0,
            bar_h,
            m.primary_usage,
            chrome.track,
            m.primary_color,
            m.primary_highlight,
        );
    } else {
        draw_vertical_bar(
            pixmap,
            transform,
            4.5,
            bar_top,
            25.0,
            bar_h,
            m.primary_usage,
            chrome.track,
            m.primary_color,
            m.primary_highlight,
        );
        draw_vertical_bar(
            pixmap,
            transform,
            34.5,
            bar_top,
            25.0,
            bar_h,
            m.secondary_usage.unwrap_or(0.0),
            chrome.track,
            m.secondary_color,
            m.secondary_highlight,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_vertical_bar(
    pixmap: &mut Pixmap,
    transform: Transform,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    usage_percent: f32,
    track: Color,
    color: Color,
    highlight: Color,
) {
    let mut track_paint = Paint::default();
    track_paint.set_color(track);
    track_paint.anti_alias = true;
    fill_rounded_rect(pixmap, transform, x, y, w, h, 5.0, &track_paint);

    let frac = (usage_percent / 100.0).clamp(0.08, 1.0);
    let fill_h = h * frac;
    let fill_y = y + (h - fill_h);

    let mut fill_paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    if let Some(grad) = LinearGradient::new(
        Point::from_xy(x, y + h),
        Point::from_xy(x, fill_y),
        vec![
            GradientStop::new(0.0, color),
            GradientStop::new(1.0, highlight),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        fill_paint.shader = grad;
    } else {
        fill_paint.set_color(color);
    }
    fill_rounded_rect(pixmap, transform, x, fill_y, w, fill_h, 4.5, &fill_paint);

    // Bright peak cap line for instant visual anchor
    let mut cap = Paint::default();
    cap.set_color(Color::from_rgba8(255, 255, 255, 232));
    cap.anti_alias = true;
    fill_rounded_rect(
        pixmap,
        transform,
        x + 2.0,
        fill_y + 1.0,
        w - 4.0,
        3.2,
        1.5,
        &cap,
    );
}

/// Style 4: **Digital Duo** — High-contrast pixel-aligned dual numeric telemetry badge.
pub fn draw_digital_duo(pixmap: &mut Pixmap, transform: Transform, input: &TrayRenderInput) {
    let m = resolve_metrics(input);
    draw_badge_frame(pixmap, transform, input);

    if m.single_mode {
        let text = format_tray_digits(m.cpu_display_temp, Some(m.primary_usage));
        let (cell, y) = if text.len() >= 3 {
            (4.0, 16.0)
        } else {
            (6.2, 9.5)
        };
        draw_digits(
            pixmap,
            transform,
            &text,
            3.0,
            y,
            58.0,
            cell,
            m.primary_highlight,
        );
        // Bottom stage accent bar
        let mut accent = Paint::default();
        accent.set_color(m.primary_color);
        accent.anti_alias = true;
        fill_rounded_rect(pixmap, transform, 5.0, 53.5, 54.0, 6.0, 3.0, &accent);
    } else {
        let top_text = format_tray_digits(m.cpu_display_temp, Some(m.primary_usage));
        let bot_text = format_tray_digits(m.gpu_display_temp, m.secondary_usage);

        // Left vertical indicator pills (CPU top, GPU bottom), tight to edge
        let mut top_dot = Paint::default();
        top_dot.set_color(m.primary_color);
        top_dot.anti_alias = true;
        fill_rounded_rect(pixmap, transform, 3.0, 4.0, 4.2, 25.0, 2.1, &top_dot);

        let mut bot_dot = Paint::default();
        bot_dot.set_color(m.secondary_color);
        bot_dot.anti_alias = true;
        fill_rounded_rect(pixmap, transform, 3.0, 35.0, 4.2, 25.0, 2.1, &bot_dot);

        let (top_cell, top_y) = if top_text.len() >= 3 {
            (3.65, 5.6)
        } else {
            (4.35, 3.5)
        };
        let (bot_cell, bot_y) = if bot_text.len() >= 3 {
            (3.65, 36.5)
        } else {
            (4.35, 34.4)
        };
        draw_digits(
            pixmap,
            transform,
            &top_text,
            9.0,
            top_y,
            52.5,
            top_cell,
            m.primary_highlight,
        );
        draw_digits(
            pixmap,
            transform,
            &bot_text,
            9.0,
            bot_y,
            52.5,
            bot_cell,
            m.secondary_highlight,
        );
    }
}

/// Style 5: **Minimal Orb** — Calm Zen split orb that softly illuminates under load & heat.
pub fn draw_minimal_orb(pixmap: &mut Pixmap, transform: Transform, input: &TrayRenderInput) {
    let m = resolve_metrics(input);
    let chrome = taskbar_chrome(input.taskbar_theme);

    // Full-bleed circular backdrop reaching all 4 edges of the tray icon slot
    if let Some(bg) = PathBuilder::from_circle(32.0, 32.0, 32.0) {
        let mut p = Paint::default();
        p.set_color(chrome.badge_bg);
        p.anti_alias = true;
        pixmap.fill_path(&bg, &p, FillRule::Winding, transform, None);
    }

    let combined_load = if m.single_mode {
        m.primary_usage / 100.0
    } else {
        ((m.primary_usage + m.secondary_usage.unwrap_or(0.0)) * 0.5) / 100.0
    };
    let orb_r = 21.0 + combined_load.clamp(0.0, 1.0) * 8.5; // 21.0..29.5

    if m.single_mode {
        fill_orb_half(
            pixmap,
            transform,
            32.0,
            32.0,
            orb_r,
            0.0,
            2.0 * PI,
            m.primary_color,
            m.primary_highlight,
        );
    } else {
        // Left semicircle = CPU, Right semicircle = GPU
        fill_orb_half(
            pixmap,
            transform,
            31.0,
            32.0,
            orb_r,
            PI * 0.5,
            PI * 1.5,
            m.primary_color,
            m.primary_highlight,
        );
        fill_orb_half(
            pixmap,
            transform,
            33.0,
            32.0,
            orb_r,
            -PI * 0.5,
            PI * 0.5,
            m.secondary_color,
            m.secondary_highlight,
        );
    }

    // Fine outer halo ring flush with the full-bleed circular boundary
    if let Some(ring) = PathBuilder::from_circle(32.0, 32.0, 30.8) {
        let mut p = Paint::default();
        p.set_color(chrome.badge_border);
        p.anti_alias = true;
        let stroke = Stroke {
            width: 1.8,
            ..Stroke::default()
        };
        pixmap.stroke_path(&ring, &p, &stroke, transform, None);
    }

    // Soft bright inner breath core
    let core_r = 5.0 + combined_load.clamp(0.0, 1.0) * 4.0;
    if let Some(core) = PathBuilder::from_circle(32.0, 32.0, core_r) {
        let mut p = Paint::default();
        p.set_color(Color::from_rgba8(255, 255, 255, 240));
        p.anti_alias = true;
        pixmap.fill_path(&core, &p, FillRule::Winding, transform, None);
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_orb_half(
    pixmap: &mut Pixmap,
    transform: Transform,
    cx: f32,
    cy: f32,
    r: f32,
    start_rad: f32,
    end_rad: f32,
    base: Color,
    highlight: Color,
) {
    let steps = 36;
    let mut pb = PathBuilder::new();
    let is_full = (end_rad - start_rad).abs() >= (2.0 * PI - 0.01);
    if !is_full {
        pb.move_to(cx, cy);
    }
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = start_rad + (end_rad - start_rad) * t;
        let x = cx + r * a.cos();
        let y = cy + r * a.sin();
        if i == 0 && is_full {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    if let Some(path) = pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        if let Some(grad) = RadialGradient::new(
            Point::from_xy(cx, cy - r * 0.25),
            0.0,
            Point::from_xy(cx, cy),
            r * 1.1,
            vec![
                GradientStop::new(0.0, highlight),
                GradientStop::new(1.0, base),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            paint.shader = grad;
        } else {
            paint.set_color(base);
        }
        pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
    }
}

fn with_alpha(c: Color, alpha: f32) -> Color {
    Color::from_rgba(c.red(), c.green(), c.blue(), alpha.clamp(0.0, 1.0)).unwrap_or(c)
}
