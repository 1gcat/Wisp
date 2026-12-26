//! Custom CPUI `Painter` visualizations: 270° precision thermal arc gauges and
//! 60-second dual-series sparkline area charts.

use std::f32::consts::PI;

use cpui::{
    Color, ColorStop, FillRule, Font, GradientShape, LineCap, Painter, Path, Rect, StrokeStyle,
};
use wisp_core::model::MetricSeries;

/// Draws a precision 270° instrument arc gauge with centered temperature and utilization text.
pub fn paint_arc_gauge(
    p: &mut Painter<'_>,
    usage_percent: f32,
    temp_label: &str,
    usage_label: &str,
    accent: Color,
) {
    let (w, h) = p.size();
    if w <= 1.0 || h <= 1.0 {
        return;
    }

    let cx = w * 0.5;
    let cy = h * 0.52;
    let radius = (w.min(h) * 0.5) - 10.0;
    if radius <= 8.0 {
        return;
    }

    let start_deg = 135.0_f32;
    let total_sweep = 270.0_f32;
    let track_color = p.theme().muted;
    let fg = p.theme().foreground;
    let muted_fg = p.theme().muted_foreground;

    // Subtle background track arc
    let track = arc_path(cx, cy, radius, start_deg, total_sweep, 48);
    let track_style = StrokeStyle::new(8.0).cap(LineCap::Round);
    p.stroke_path(&track, track_style, track_color);

    // Active thermal-colored sweep
    let frac = (usage_percent / 100.0).clamp(0.0, 1.0);
    let active_sweep = (frac * total_sweep).max(4.0);
    let active = arc_path(cx, cy, radius, start_deg, active_sweep, 48);
    let glow_style = StrokeStyle::new(12.0).cap(LineCap::Round);
    p.stroke_path(&active, glow_style, accent.alpha(0.18));
    let active_style = StrokeStyle::new(8.0).cap(LineCap::Round);
    p.stroke_path(&active, active_style, accent);

    // Subtle tick markers at 0%, 50%, 100%
    for tick_frac in [0.0_f32, 0.5, 1.0] {
        let rad = (start_deg + total_sweep * tick_frac) * (PI / 180.0);
        let r_in = radius - 11.0;
        let r_out = radius - 8.5;
        p.line(
            (cx + r_in * rad.cos(), cy + r_in * rad.sin()),
            (cx + r_out * rad.cos(), cy + r_out * rad.sin()),
            1.5,
            muted_fg.alpha(0.4),
        );
    }

    // Centered primary temperature & secondary usage readout
    let temp_font = Font::mono(21.0).bold();
    let temp_w = p.measure(temp_font, temp_label);
    p.text(temp_font, (cx - temp_w * 0.5, cy - 15.0), temp_label, fg);

    let sub_font = Font::mono(12.0);
    let sub_w = p.measure(sub_font, usage_label);
    p.text(
        sub_font,
        (cx - sub_w * 0.5, cy + 12.0),
        usage_label,
        muted_fg,
    );
}

/// Draws a live 60-second dual-series sparkline (utilization filled area + thermal trend line).
pub fn paint_sparkline_chart(
    p: &mut Painter<'_>,
    series: &MetricSeries,
    usage_color: Color,
    temp_color: Color,
    usage_legend: &str,
    temp_legend: &str,
) {
    let (w, h) = p.size();
    if w <= 12.0 || h <= 12.0 {
        return;
    }

    let bg = p.theme().muted.alpha(0.45);
    let grid = p.theme().border;
    let muted_fg = p.theme().muted_foreground;

    p.rounded(Rect::new(0.0, 0.0, w, h), 10.0, bg);

    let pad_l = 10.0;
    let pad_r = 10.0;
    let pad_t = 22.0;
    let pad_b = 10.0;
    let plot_w = (w - pad_l - pad_r).max(1.0);
    let plot_h = (h - pad_t - pad_b).max(1.0);

    // Reference grid lines (25%, 50%, 75%)
    for frac in [0.25_f32, 0.5, 0.75] {
        let y = pad_t + plot_h * (1.0 - frac);
        p.line((pad_l, y), (w - pad_r, y), 1.0, grid.alpha(0.55));
    }

    // Compact legend in top bar
    let legend_font = Font::ui(11.0);
    p.rounded(Rect::new(10.0, 8.0, 8.0, 4.0), 2.0, usage_color);
    p.text(legend_font, (22.0, 4.5), usage_legend, muted_fg);
    let leg1_w = p.measure(legend_font, usage_legend);
    let x2 = 34.0 + leg1_w;
    p.rounded(Rect::new(x2, 8.0, 8.0, 4.0), 2.0, temp_color);
    p.text(legend_font, (x2 + 12.0, 4.5), temp_legend, muted_fg);

    let pts = series.points();
    let cap = series.capacity().max(2);
    if pts.len() < 2 {
        // Draw calm baseline until 2 points arrive
        let y = pad_t + plot_h - 1.0;
        p.line((pad_l, y), (w - pad_r, y), 1.5, usage_color.alpha(0.4));
        return;
    }

    let start_slot = cap.saturating_sub(pts.len());
    let x_for = |idx: usize| -> f32 {
        let slot = start_slot + idx;
        pad_l + (slot as f32 / (cap - 1) as f32) * plot_w
    };

    // 1. Utilization area fill + line stroke
    let mut usage_line = Path::new();
    let mut usage_area = Path::new();
    let mut first_u: Option<(f32, f32)> = None;
    let mut last_u: Option<(f32, f32)> = None;

    for (i, pt) in pts.iter().enumerate() {
        let u = pt.usage_percent.unwrap_or(0.0).clamp(0.0, 100.0);
        let x = x_for(i);
        let y = pad_t + plot_h * (1.0 - u / 100.0);
        if first_u.is_none() {
            usage_line.move_to(x, y);
            usage_area.move_to(x, pad_t + plot_h);
            usage_area.line_to(x, y);
            first_u = Some((x, y));
        } else {
            usage_line.line_to(x, y);
            usage_area.line_to(x, y);
        }
        last_u = Some((x, y));
    }

    if let Some((lx, ly)) = last_u {
        usage_area.line_to(lx, pad_t + plot_h);
        usage_area.close();

        let stops = [
            ColorStop::new(usage_color.alpha(0.30), 0.0),
            ColorStop::new(usage_color.alpha(0.02), 1.0),
        ];
        p.fill_path_gradient(
            &usage_area,
            FillRule::NonZero,
            GradientShape::Linear(180.0),
            &stops,
            Rect::new(pad_l, pad_t, plot_w, plot_h),
        );
        p.stroke_path(
            &usage_line,
            StrokeStyle::new(2.0).cap(LineCap::Round),
            usage_color,
        );
        // Live endpoint dot
        p.circle((lx, ly), 3.0, 2.0, usage_color);
    }

    // 2. Temperature curve (mapped cleanly across 20°C..=100°C)
    let mut temp_line = Path::new();
    let mut started_t = false;
    let mut last_t: Option<(f32, f32)> = None;
    for (i, pt) in pts.iter().enumerate() {
        if let Some(t) = pt.temperature_c
            && t.is_finite()
        {
            let norm = ((t - 20.0) / 80.0).clamp(0.0, 1.0);
            let x = x_for(i);
            let y = pad_t + plot_h * (1.0 - norm);
            if !started_t {
                temp_line.move_to(x, y);
                started_t = true;
            } else {
                temp_line.line_to(x, y);
            }
            last_t = Some((x, y));
        }
    }
    if started_t {
        p.stroke_path(
            &temp_line,
            StrokeStyle::new(1.8).cap(LineCap::Round),
            temp_color,
        );
        if let Some((lx, ly)) = last_t {
            p.circle((lx, ly), 2.8, 2.0, temp_color);
        }
    }
}

fn arc_path(cx: f32, cy: f32, r: f32, start_deg: f32, sweep_deg: f32, steps: usize) -> Path {
    let mut path = Path::new();
    let n = steps.max(4);
    for i in 0..=n {
        let deg = start_deg + sweep_deg * (i as f32 / n as f32);
        let rad = deg * (PI / 180.0);
        let x = cx + r * rad.cos();
        let y = cy + r * rad.sin();
        if i == 0 {
            path.move_to(x, y);
        } else {
            path.line_to(x, y);
        }
    }
    path
}
