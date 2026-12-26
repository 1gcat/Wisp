//! Ultra-crisp geometric 5x7 micro-digit bitmap renderer on the 64x64 logical tray canvas.
//!
//! Pixel-aligned geometric blocks stay legible even when downsampled to 16x16 Windows tray icons.

use tiny_skia::{Color, FillRule, Paint, Pixmap, Rect, Transform};

const GLYPH_W: usize = 4;
const GLYPH_H: usize = 6;

/// Compact 4x6 bitmaps for `0`-`9` and `-` (4 bits per row, MSB on left).
fn glyph_rows(ch: char) -> [u8; GLYPH_H] {
    match ch {
        '0' => [0b0110, 0b1001, 0b1001, 0b1001, 0b1001, 0b0110],
        '1' => [0b0010, 0b0110, 0b0010, 0b0010, 0b0010, 0b0111],
        '2' => [0b0110, 0b1001, 0b0001, 0b0110, 0b1000, 0b1111],
        '3' => [0b1110, 0b0001, 0b0110, 0b0001, 0b0001, 0b1110],
        '4' => [0b1001, 0b1001, 0b1111, 0b0001, 0b0001, 0b0001],
        '5' => [0b1111, 0b1000, 0b1110, 0b0001, 0b0001, 0b1110],
        '6' => [0b0110, 0b1000, 0b1110, 0b1001, 0b1001, 0b0110],
        '7' => [0b1111, 0b0001, 0b0010, 0b0100, 0b0100, 0b0100],
        '8' => [0b0110, 0b1001, 0b0110, 0b1001, 0b1001, 0b0110],
        '9' => [0b0110, 0b1001, 0b0111, 0b0001, 0b0001, 0b0110],
        '-' => [0b0000, 0b0000, 0b1111, 0b0000, 0b0000, 0b0000],
        _ => [0b0000; GLYPH_H],
    }
}

/// Draws up to 3 crisp characters (e.g. `"52"`, `"99"`, `"--"`) centered horizontally inside
/// `[x, x + width]` at vertical origin `y`, with cell size `cell` (in 64x64 logical units).
#[allow(clippy::too_many_arguments)]
#[optimize(speed)]
pub fn draw_digits(
    pixmap: &mut Pixmap,
    transform: Transform,
    text: &str,
    x: f32,
    y: f32,
    width: f32,
    cell: f32,
    color: Color,
) {
    let chars: Vec<char> = text.chars().take(3).collect();
    if chars.is_empty() {
        return;
    }

    let gap = cell * 0.95;
    let glyph_px = GLYPH_W as f32 * cell;
    let total_w = chars.len() as f32 * glyph_px + (chars.len().saturating_sub(1)) as f32 * gap;
    let start_x = x + ((width - total_w) * 0.5).max(0.0);

    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;

    for (idx, ch) in chars.iter().enumerate() {
        let gx = start_x + idx as f32 * (glyph_px + gap);
        let rows = glyph_rows(*ch);
        for (ry, &mask) in rows.iter().enumerate() {
            for rx in 0..GLYPH_W {
                if (mask & (1 << (GLYPH_W - 1 - rx))) != 0 {
                    let px = gx + rx as f32 * cell;
                    let py = y + ry as f32 * cell;
                    if let Some(rect) = Rect::from_xywh(px, py, cell * 1.04, cell * 1.04) {
                        pixmap.fill_rect(rect, &paint, transform, None);
                    }
                }
            }
        }
    }
}

/// Formats an optional telemetry reading as a compact 2-digit string for the tray badge.
#[must_use]
pub fn format_tray_digits(temp_display: Option<f32>, usage_fallback: Option<f32>) -> String {
    if let Some(t) = temp_display.filter(|v| v.is_finite()) {
        let rounded = t.round().clamp(0.0, 199.0) as u32;
        if rounded > 99 {
            return format!("{rounded}");
        }
        return format!("{rounded:02}");
    }
    if let Some(u) = usage_fallback.filter(|v| v.is_finite()) {
        let rounded = u.round().clamp(0.0, 99.0) as u32;
        return format!("{rounded:02}");
    }
    "--".to_string()
}

/// Helper to build a filled rounded rectangle path on the 64x64 logical canvas.
#[allow(clippy::too_many_arguments)]
pub fn fill_rounded_rect(
    pixmap: &mut Pixmap,
    transform: Transform,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    paint: &Paint<'_>,
) {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let mut pb = tiny_skia::PathBuilder::new();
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
        pixmap.fill_path(&path, paint, FillRule::Winding, transform, None);
    }
}
