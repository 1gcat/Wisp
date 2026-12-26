//! Deterministic studio asset generator:
//! 1. Rasterizes `assets/logo.svg` into `assets/icon.png` (512x512) and multi-res `assets/icon.ico`
//! 2. Captures genuine 2x Retina CPUI Dark & Light Wisp app frames via `cpui-test`
//! 3. Composites studio-grade promotional banners (`docs/images/demo-dark.png`,
//!    `docs/images/demo-light.png`) and the 5x5 Tray Icon Styles showcase (`docs/images/tray-styles.png`)

use std::fs::File;
use std::path::Path;
use std::sync::OnceLock;

use anyhow::{Context as _, Result};
use cpui::Snapshot;
use cpui_test::{Harness, Setup};
use image::{ImageBuffer, Rgba, RgbaImage};
use resvg::usvg;
use tiny_skia::{Pixmap, Transform};
use wisp_app::{WINDOW_HEIGHT, WINDOW_WIDTH, WispApp};
use wisp_core::config::WispConfig;
use wisp_core::model::{
    CpuMetrics, CpuTempSource, GpuMetrics, GpuTelemetrySource, GpuVendor, HardwareSnapshot,
    LanguagePreference, MetricPoint, ResolvedTheme, TemperatureUnit, ThemePreference, ThermalStage,
    TrayMetricMode, TrayStyleId,
};
use wisp_core::paths::{AppPaths, InstallKind};
use wisp_tray_art::{TrayRenderInput, render_tray_icon};

/// Generates all brand icons and README studio promo images.
pub fn generate_all(repo_root: &Path) -> Result<()> {
    let assets_dir = repo_root.join("assets");
    let images_dir = repo_root.join("docs").join("images");
    std::fs::create_dir_all(&assets_dir)?;
    std::fs::create_dir_all(&images_dir)?;

    let logo_svg_path = assets_dir.join("logo.svg");
    let logo_svg = std::fs::read_to_string(&logo_svg_path)
        .with_context(|| format!("read {}", logo_svg_path.display()))?;

    // 1. Brand icon PNG (512x512) + Multi-resolution Windows ICO (16..256)
    let icon_512 = render_svg_rgba(&logo_svg, 512, 512)?;
    icon_512
        .save(assets_dir.join("icon.png"))
        .context("save assets/icon.png")?;
    println!("  ✓ Generated assets/icon.png (512×512)");

    build_windows_ico(&logo_svg, &assets_dir.join("icon.ico"))?;
    println!("  ✓ Generated assets/icon.ico (16/24/32/48/64/128/256px)");

    // 2. Capture genuine 2x Retina CPUI Dark & Light Monitor screens
    let (demo_snapshot, cpu_pts, gpu_pts) = realistic_demo_telemetry();
    let dark_frame = capture_wisp_frame(
        ThemePreference::Dark,
        ResolvedTheme::Dark,
        &demo_snapshot,
        &cpu_pts,
        &gpu_pts,
    );
    let light_frame = capture_wisp_frame(
        ThemePreference::Light,
        ResolvedTheme::Light,
        &demo_snapshot,
        &cpu_pts,
        &gpu_pts,
    );

    // 3. Compose studio promotional hero banners
    let dark_hero = compose_demo_banner(&logo_svg, &dark_frame, &demo_snapshot, true)?;
    dark_hero
        .save(images_dir.join("demo-dark.png"))
        .context("save docs/images/demo-dark.png")?;
    println!(
        "  ✓ Generated docs/images/demo-dark.png ({}×{})",
        dark_hero.width(),
        dark_hero.height()
    );

    let light_hero = compose_demo_banner(&logo_svg, &light_frame, &demo_snapshot, false)?;
    light_hero
        .save(images_dir.join("demo-light.png"))
        .context("save docs/images/demo-light.png")?;
    println!(
        "  ✓ Generated docs/images/demo-light.png ({}×{})",
        light_hero.width(),
        light_hero.height()
    );

    // 4. Compose 5 Styles x 5 Thermal Stages high-DPI showcase matrix
    let matrix = compose_tray_styles_showcase()?;
    matrix
        .save(images_dir.join("tray-styles.png"))
        .context("save docs/images/tray-styles.png")?;
    println!("  ✓ Generated docs/images/tray-styles.png (1600×820)");

    Ok(())
}

fn build_windows_ico(logo_svg: &str, out_path: &Path) -> Result<()> {
    let mut icon_dir = ico::IconDir::new(ico::ResourceType::Icon);
    for size in [16_u32, 24, 32, 48, 64, 128, 256] {
        let img = render_svg_rgba(logo_svg, size, size)?;
        let entry = ico::IconImage::from_rgba_data(size, size, img.into_raw());
        icon_dir.add_entry(ico::IconDirEntry::encode(&entry)?);
    }
    let file = File::create(out_path)?;
    icon_dir.write(file)?;
    Ok(())
}

fn system_font_resolver() -> &'static usvg::FontdbResolver {
    static RESOLVER: OnceLock<usvg::FontdbResolver> = OnceLock::new();
    RESOLVER.get_or_init(|| {
        usvg::FontdbResolver::new(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_system_fonts();
            db
        })
    })
}

fn render_svg_rgba(svg_source: &str, width: u32, height: u32) -> Result<RgbaImage> {
    let opt = usvg::Options::default();
    let resolvers = usvg::Resolvers {
        font: system_font_resolver(),
        ..usvg::Resolvers::default()
    };
    let tree = usvg::Tree::from_str(svg_source, &opt, &resolvers).context("parse SVG")?;

    let mut pixmap = Pixmap::new(width, height).context("allocate SVG pixmap")?;
    let sx = width as f32 / tree.size().width();
    let sy = height as f32 / tree.size().height();
    resvg::render(&tree, Transform::from_scale(sx, sy), &mut pixmap.as_mut());

    // Un-premultiply tiny-skia premultiplied RGBA into straight RGBA for PNG/ICO.
    let mut rgba = vec![0_u8; (width * height * 4) as usize];
    for (src, dst) in pixmap
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(rgba.as_chunks_mut::<4>().0.iter_mut())
    {
        let a = u32::from(src[3]);
        if a == 0 {
            *dst = [0, 0, 0, 0];
        } else if a == 255 {
            *dst = *src;
        } else {
            dst[0] = ((u32::from(src[0]) * 255 + a / 2) / a).min(255) as u8;
            dst[1] = ((u32::from(src[1]) * 255 + a / 2) / a).min(255) as u8;
            dst[2] = ((u32::from(src[2]) * 255 + a / 2) / a).min(255) as u8;
            dst[3] = src[3];
        }
    }

    ImageBuffer::from_raw(width, height, rgba).context("build RgbaImage from SVG")
}

/// Captures a genuine 2x Retina CPUI frame of `WispApp` seeded with realistic live telemetry curves.
fn capture_wisp_frame(
    theme_pref: ThemePreference,
    resolved: ResolvedTheme,
    snapshot: &HardwareSnapshot,
    cpu_pts: &[MetricPoint],
    gpu_pts: &[MetricPoint],
) -> RgbaImage {
    let fake_root = std::env::temp_dir().join("wisp-promo-capture");
    let paths = AppPaths::resolve_with(InstallKind::WindowsInstaller, &fake_root, &fake_root);
    let config = WispConfig {
        language: LanguagePreference::English,
        theme: theme_pref,
        tray_style: TrayStyleId::WispFlame,
        tray_metric_mode: TrayMetricMode::CpuAndGpu,
        temperature_unit: TemperatureUnit::Celsius,
        check_updates_on_startup: true,
        ..WispConfig::default()
    };

    let mut app = WispApp::new_headless(config, paths, snapshot.clone(), resolved);
    app.seed_history(cpu_pts, gpu_pts);

    let setup = Setup::new().size(WINDOW_WIDTH, WINDOW_HEIGHT).scale(2.0);
    let mut harness = Harness::with(setup, app);
    // Ensure theme is fully applied on frame 2
    harness.frame();
    snapshot_to_rgba(harness.snapshot())
}

fn snapshot_to_rgba(snap: &Snapshot) -> RgbaImage {
    let mut rgba = Vec::with_capacity((snap.width * snap.height * 4) as usize);
    for &p in &snap.pixels {
        rgba.push((p >> 16) as u8);
        rgba.push((p >> 8) as u8);
        rgba.push(p as u8);
        rgba.push(0xFF);
    }
    ImageBuffer::from_raw(snap.width, snap.height, rgba).expect("valid snapshot RGBA")
}

fn realistic_demo_telemetry() -> (HardwareSnapshot, Vec<MetricPoint>, Vec<MetricPoint>) {
    let mut cpu_pts = Vec::with_capacity(60);
    let mut gpu_pts = Vec::with_capacity(60);
    let base_ts = 1_766_700_000_000_u64;

    for i in 0..60_usize {
        let t = i as f32;
        let cpu_u = (34.0 + (t * 0.22).sin() * 14.0 + (t * 0.55).cos() * 7.5 + (t / 60.0) * 6.0)
            .clamp(12.0, 82.0);
        let cpu_temp = (51.0 + (t * 0.16).sin() * 5.2 + (t * 0.42).cos() * 2.1 + (t / 60.0) * 3.0)
            .clamp(41.0, 68.0);

        let gpu_u =
            (52.0 + (t * 0.18 + 0.8).sin() * 19.0 + (t * 0.48).cos() * 8.0 + (t / 60.0) * 8.0)
                .clamp(18.0, 88.0);
        let gpu_temp =
            (61.0 + (t * 0.14 + 0.5).sin() * 6.5 + (t * 0.36).cos() * 2.4 + (t / 60.0) * 4.5)
                .clamp(48.0, 77.0);

        let ts = base_ts + i as u64 * 1_000;
        cpu_pts.push(MetricPoint::new(ts, Some(cpu_u), Some(cpu_temp)));
        gpu_pts.push(MetricPoint::new(ts, Some(gpu_u), Some(gpu_temp)));
    }

    let last_cpu = cpu_pts.last().copied().unwrap();
    let last_gpu = gpu_pts.last().copied().unwrap();

    let snapshot = HardwareSnapshot {
        timestamp_ms: last_cpu.timestamp_ms,
        cpu: CpuMetrics {
            name: "12th Gen Intel Core i7-12700F".into(),
            physical_cores: 12,
            logical_processors: 20,
            usage_percent: last_cpu.usage_percent.unwrap_or(42.0),
            temperature_c: last_cpu.temperature_c,
            temp_source: CpuTempSource::HwInfoSharedMemory,
        },
        gpus: vec![GpuMetrics {
            id: "luid-00000000-00009eb8".into(),
            name: "NVIDIA GeForce RTX 5060".into(),
            vendor: GpuVendor::Nvidia,
            usage_percent: last_gpu.usage_percent,
            temperature_c: last_gpu.temperature_c,
            vram_used_mb: Some(2680),
            vram_total_mb: Some(8192),
            source: GpuTelemetrySource::Nvml,
            is_virtual: false,
        }],
        selected_gpu_id: None,
    };

    (snapshot, cpu_pts, gpu_pts)
}

/// Composites a studio-grade promotional image around the genuine 2x CPUI application frame.
fn compose_demo_banner(
    logo_svg: &str,
    app_frame: &RgbaImage,
    snapshot: &HardwareSnapshot,
    dark: bool,
) -> Result<RgbaImage> {
    let canvas_w = 1960_u32;
    let tb_h = 56_u32;
    let frame_w = app_frame.width();
    let frame_h = app_frame.height();
    let win_w = frame_w;
    let win_h = frame_h + tb_h;
    let win_x = (canvas_w - win_w) / 2;
    let win_y = 66_u32;
    let dock_h = 56_u32;
    let dock_y = win_y + win_h + 26;
    let canvas_h = dock_y + dock_h + 44;

    let (
        bg1,
        bg2,
        bg3,
        glow1,
        glow2,
        titlebar_bg,
        title_fg,
        win_border,
        dock_bg,
        dock_border,
        dock_fg,
        mode_pill_bg,
        mode_pill_fg,
        mode_label,
    ) = if dark {
        (
            "#050811",
            "#0B1221",
            "#0F172A",
            "#22D3EE",
            "#F59E0B",
            "#101726",
            "#E2E8F0",
            "#2D3D5C",
            "#0D1422",
            "#26344F",
            "#CBD5E1",
            "#132A3A",
            "#67E8F9",
            "DARK MODE · OBSIDIAN MIST",
        )
    } else {
        (
            "#DDEAF7",
            "#EEF4FA",
            "#FAF7F0",
            "#0EA5E9",
            "#F59E0B",
            "#F8FAFC",
            "#0F172A",
            "#CBD5E1",
            "#FFFFFF",
            "#CBD5E1",
            "#334155",
            "#E0F2FE",
            "#0369A1",
            "LIGHT MODE · ALABASTER MIST",
        )
    };

    let dock_w = 1020_u32;
    let dock_x = (canvas_w - dock_w) / 2;
    let gpu = snapshot.active_gpu();
    let cpu_t_str = TemperatureUnit::Celsius.format_short(snapshot.cpu.temperature_c);
    let cpu_u_num = snapshot.cpu.usage_percent.round() as u32;
    let gpu_t_str = TemperatureUnit::Celsius.format_short(gpu.and_then(|g| g.temperature_c));
    let gpu_u_num = gpu.and_then(|g| g.usage_percent).unwrap_or(0.0).round() as u32;
    let dock_telemetry = format!("CPU {cpu_t_str} ({cpu_u_num}%) · GPU {gpu_t_str} ({gpu_u_num}%)");

    let backdrop_svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {canvas_w} {canvas_h}" width="{canvas_w}" height="{canvas_h}" fill="none">
  <defs>
    <linearGradient id="studioBg" x1="0" y1="0" x2="{canvas_w}" y2="{canvas_h}" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="{bg1}" />
      <stop offset="55%" stop-color="{bg2}" />
      <stop offset="100%" stop-color="{bg3}" />
    </linearGradient>
    <radialGradient id="flareCool" cx="22%" cy="18%" r="48%">
      <stop offset="0%" stop-color="{glow1}" stop-opacity="0.22" />
      <stop offset="100%" stop-color="{glow1}" stop-opacity="0" />
    </radialGradient>
    <radialGradient id="flareWarm" cx="82%" cy="82%" r="46%">
      <stop offset="0%" stop-color="{glow2}" stop-opacity="0.18" />
      <stop offset="100%" stop-color="{glow2}" stop-opacity="0" />
    </radialGradient>
    <filter id="winShadow" x="-10%" y="-10%" width="120%" height="124%">
      <feDropShadow dx="0" dy="26" stdDeviation="32" flood-color="#000000" flood-opacity="{shadow_op}" />
    </filter>
    <filter id="dockShadow" x="-10%" y="-20%" width="120%" height="160%">
      <feDropShadow dx="0" dy="10" stdDeviation="16" flood-color="#000000" flood-opacity="{dock_shadow_op}" />
    </filter>
  </defs>

  <rect width="{canvas_w}" height="{canvas_h}" fill="url(#studioBg)" />
  <rect width="{canvas_w}" height="{canvas_h}" fill="url(#flareCool)" />
  <rect width="{canvas_w}" height="{canvas_h}" fill="url(#flareWarm)" />

  <!-- Top studio metadata ribbon -->
  <rect x="{pill_x}" y="18" width="320" height="30" rx="15" fill="{mode_pill_bg}" />
  <text x="{pill_cx}" y="38" text-anchor="middle" font-family="Segoe UI, Inter, sans-serif" font-size="13" font-weight="700" letter-spacing="1.4" fill="{mode_pill_fg}">{mode_label}</text>

  <!-- Floating window shadow & rounded chrome -->
  <rect x="{win_x}" y="{win_y}" width="{win_w}" height="{win_h}" rx="22" fill="{titlebar_bg}" filter="url(#winShadow)" />
  <rect x="{win_x}" y="{win_y}" width="{win_w}" height="{tb_h}" rx="22" fill="{titlebar_bg}" />
  <rect x="{win_x}" y="{tb_flat_y}" width="{win_w}" height="28" fill="{titlebar_bg}" />
  <line x1="{win_x}" y1="{tb_sep_y}" x2="{win_right}" y2="{tb_sep_y}" stroke="{win_border}" stroke-width="2" />

  <!-- Titlebar caption & Windows-style minimalist controls -->
  <text x="{title_x}" y="{title_y}" font-family="Segoe UI, Inter, sans-serif" font-size="19" font-weight="600" fill="{title_fg}">Wisp — Hardware Monitor</text>
  <line x1="{min_x1}" y1="{ctrl_y}" x2="{min_x2}" y2="{ctrl_y}" stroke="{title_fg}" stroke-opacity="0.55" stroke-width="2" stroke-linecap="round" />
  <rect x="{max_x}" y="{max_y}" width="14" height="14" rx="2" stroke="{title_fg}" stroke-opacity="0.55" stroke-width="2" />
  <line x1="{cls_x1}" y1="{cls_y1}" x2="{cls_x2}" y2="{cls_y2}" stroke="{title_fg}" stroke-opacity="0.65" stroke-width="2" stroke-linecap="round" />
  <line x1="{cls_x2}" y1="{cls_y1}" x2="{cls_x1}" y2="{cls_y2}" stroke="{title_fg}" stroke-opacity="0.65" stroke-width="2" stroke-linecap="round" />

  <!-- Floating Taskbar Tray Pill showcasing all 5 live styles -->
  <rect x="{dock_x}" y="{dock_y}" width="{dock_w}" height="{dock_h}" rx="28" fill="{dock_bg}" stroke="{dock_border}" stroke-width="2" filter="url(#dockShadow)" />
  <text x="{dock_label_x}" y="{dock_label_y}" font-family="Segoe UI, Inter, sans-serif" font-size="16" font-weight="600" fill="{dock_fg}">Dynamic Tray Styles</text>
  <line x1="{dock_sep_x}" y1="{dock_sep_y1}" x2="{dock_sep_x}" y2="{dock_sep_y2}" stroke="{dock_border}" stroke-width="2" />
  <text x="{dock_meta_x}" y="{dock_label_y}" font-family="Consolas, monospace" font-size="15" font-weight="600" fill="{dock_fg}">{dock_telemetry}</text>
</svg>"##,
        shadow_op = if dark { "0.58" } else { "0.18" },
        dock_shadow_op = if dark { "0.45" } else { "0.14" },
        pill_x = (canvas_w - 320) / 2,
        pill_cx = canvas_w / 2,
        tb_flat_y = win_y + tb_h - 28,
        tb_sep_y = win_y + tb_h - 1,
        win_right = win_x + win_w,
        title_x = win_x + 62,
        title_y = win_y + 35,
        ctrl_y = win_y + 28,
        min_x1 = win_x + win_w - 134,
        min_x2 = win_x + win_w - 118,
        max_x = win_x + win_w - 86,
        max_y = win_y + 21,
        cls_x1 = win_x + win_w - 46,
        cls_x2 = win_x + win_w - 32,
        cls_y1 = win_y + 21,
        cls_y2 = win_y + 35,
        dock_label_x = dock_x + 28,
        dock_label_y = dock_y + 34,
        dock_sep_x = dock_x + 214,
        dock_sep_y1 = dock_y + 14,
        dock_sep_y2 = dock_y + dock_h - 14,
        dock_meta_x = dock_x + 662,
    );

    let mut canvas = render_svg_rgba(&backdrop_svg, canvas_w, canvas_h)?;

    // Composite mini brand logo in titlebar
    let mini_logo = render_svg_rgba(logo_svg, 28, 28)?;
    blit_alpha(&mut canvas, &mini_logo, win_x + 22, win_y + 14);

    // Composite genuine 2x Retina CPUI application frame clipped cleanly to bottom rounded corners
    blit_rounded_bottom(&mut canvas, app_frame, win_x, win_y + tb_h, 22.0);

    // Crisp outer rim stroke over the window frame
    let rim_color = if dark {
        Rgba([45, 61, 92, 220])
    } else {
        Rgba([203, 213, 225, 235])
    };
    stroke_window_border(&mut canvas, win_x, win_y, win_w, win_h, 22.0, rim_color);

    // Composite all 5 glowing tray styles inside the floating taskbar pill using exact snapshot values!
    let preview_input = TrayRenderInput::from_snapshot(
        snapshot,
        TrayMetricMode::CpuAndGpu,
        TemperatureUnit::Celsius,
        if dark {
            ResolvedTheme::Dark
        } else {
            ResolvedTheme::Light
        },
    );
    for (idx, &style) in TrayStyleId::ALL.iter().enumerate() {
        let icon = render_tray_icon(style, &preview_input, 40);
        let img = ImageBuffer::from_raw(icon.width, icon.height, icon.rgba).unwrap();
        let ix = dock_x + 240 + idx as u32 * 82;
        let iy = dock_y + 8;
        blit_alpha(&mut canvas, &img, ix, iy);
    }

    Ok(canvas)
}

/// Composes a studio-grade 5 Styles × 5 Thermal/Load Stages tray showcase image.
fn compose_tray_styles_showcase() -> Result<RgbaImage> {
    let w = 1600_u32;
    let h = 820_u32;

    let stages = [
        (ThermalStage::Cool, "Cool", "&lt; 45°C · Idle", "#38BDF8"),
        (ThermalStage::Normal, "Normal", "45–65°C · Light", "#2DD4BF"),
        (
            ThermalStage::Elevated,
            "Warm",
            "65–78°C · Active",
            "#F59E0B",
        ),
        (ThermalStage::Hot, "Hot", "78–88°C · Heavy", "#FB7185"),
        (
            ThermalStage::Critical,
            "Critical",
            "88°C+ · Peak",
            "#EF4444",
        ),
    ];

    let style_labels = [
        (
            TrayStyleId::WispFlame,
            "Wisp Flame",
            "Dual luminous ribbons",
        ),
        (
            TrayStyleId::ThermalRing,
            "Thermal Ring",
            "Concentric arc gauges",
        ),
        (TrayStyleId::DualBars, "Dual Bars", "Split vertical pillars"),
        (
            TrayStyleId::DigitalDuo,
            "Digital Duo",
            "Crisp dual numeric badge",
        ),
        (TrayStyleId::MinimalOrb, "Minimal Orb", "Calm Zen split orb"),
    ];

    let mut cols_svg = String::new();
    for (c, (_, title, sub, color)) in stages.iter().enumerate() {
        let cx = 420 + c * 230;
        cols_svg.push_str(&format!(
            r##"  <circle cx="{cx}" cy="116" r="5" fill="{color}" />
  <text x="{tx}" y="121" font-family="Segoe UI, Inter, sans-serif" font-size="18" font-weight="700" fill="#F1F5F9">{title}</text>
  <text x="{cx}" y="146" text-anchor="middle" font-family="Segoe UI, Inter, sans-serif" font-size="13" fill="#94A3B8">{sub}</text>
"##,
            tx = cx + 12,
        ));
    }

    let mut rows_svg = String::new();
    for (r, (_, name, desc)) in style_labels.iter().enumerate() {
        let ry = 178 + r * 118;
        let row_bg = if r % 2 == 0 { "#111827" } else { "#0D1320" };
        rows_svg.push_str(&format!(
            r##"  <rect x="44" y="{ry}" width="1512" height="104" rx="16" fill="{row_bg}" stroke="#1E293B" stroke-width="1.5" />
  <text x="74" y="{ny}" font-family="Segoe UI, Inter, sans-serif" font-size="20" font-weight="700" fill="#F8FAFC">{name}</text>
  <text x="74" y="{dy}" font-family="Segoe UI, Inter, sans-serif" font-size="14" fill="#94A3B8">{desc}</text>
"##,
            ny = ry + 48,
            dy = ry + 72,
        ));
    }

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" fill="none">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="{w}" y2="{h}" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#070B14" />
      <stop offset="100%" stop-color="#0F172A" />
    </linearGradient>
    <linearGradient id="spectrum" x1="420" y1="0" x2="1460" y2="0" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#38BDF8" />
      <stop offset="25%" stop-color="#2DD4BF" />
      <stop offset="50%" stop-color="#F59E0B" />
      <stop offset="75%" stop-color="#FB7185" />
      <stop offset="100%" stop-color="#EF4444" />
    </linearGradient>
  </defs>
  <rect width="{w}" height="{h}" rx="24" fill="url(#bg)" />
  <rect x="1" y="1" width="{bw}" height="{bh}" rx="23" stroke="#23304A" stroke-width="2" />

  <text x="56" y="64" font-family="Segoe UI, Inter, sans-serif" font-size="28" font-weight="700" fill="#F8FAFC">Wisp Dynamic Tray Icon Styles</text>
  <text x="56" y="92" font-family="Segoe UI, Inter, sans-serif" font-size="15" fill="#94A3B8">5 full-bleed procedural 4× supersampled styles reacting seamlessly to CPU &amp; GPU thermal and utilization stages</text>
  <rect x="420" y="158" width="1040" height="4" rx="2" fill="url(#spectrum)" opacity="0.85" />

{cols_svg}
{rows_svg}
</svg>"##,
        bw = w - 2,
        bh = h - 2,
    );

    let mut canvas = render_svg_rgba(&svg, w, h)?;

    for (r, &(style, _, _)) in style_labels.iter().enumerate() {
        let ry = 178_u32 + r as u32 * 118;
        for (c, &(stage, _, _, _)) in stages.iter().enumerate() {
            let cx = 420_u32 + c as u32 * 230;
            let input = TrayRenderInput::preview_for_stage(
                stage,
                TrayMetricMode::CpuAndGpu,
                TemperatureUnit::Celsius,
                ResolvedTheme::Dark,
            );
            let icon = render_tray_icon(style, &input, 72);
            let img = ImageBuffer::from_raw(icon.width, icon.height, icon.rgba).unwrap();
            blit_alpha(&mut canvas, &img, cx - 36, ry + 16);
        }
    }

    Ok(canvas)
}

fn blit_alpha(dst: &mut RgbaImage, src: &RgbaImage, ox: u32, oy: u32) {
    let (dw, dh) = dst.dimensions();
    for (sx, sy, sp) in src.enumerate_pixels() {
        let dx = ox + sx;
        let dy = oy + sy;
        if dx >= dw || dy >= dh || sp[3] == 0 {
            continue;
        }
        let dp = dst.get_pixel_mut(dx, dy);
        if sp[3] == 255 {
            *dp = *sp;
        } else {
            let sa = f32::from(sp[3]) / 255.0;
            let da = 1.0 - sa;
            dp[0] = (f32::from(sp[0]) * sa + f32::from(dp[0]) * da).round() as u8;
            dp[1] = (f32::from(sp[1]) * sa + f32::from(dp[1]) * da).round() as u8;
            dp[2] = (f32::from(sp[2]) * sa + f32::from(dp[2]) * da).round() as u8;
            dp[3] = 255;
        }
    }
}

fn blit_rounded_bottom(dst: &mut RgbaImage, src: &RgbaImage, ox: u32, oy: u32, radius: f32) {
    let (sw, sh) = src.dimensions();
    let (dw, dh) = dst.dimensions();
    for (sx, sy, sp) in src.enumerate_pixels() {
        let dx = ox + sx;
        let dy = oy + sy;
        if dx >= dw || dy >= dh {
            continue;
        }
        // Soft anti-aliased clipping on bottom-left & bottom-right corners
        let mut alpha = 1.0_f32;
        if (sy as f32) > (sh as f32 - radius) {
            let cy = sh as f32 - radius;
            if (sx as f32) < radius {
                let cx = radius;
                let dist = ((sx as f32 - cx).powi(2) + (sy as f32 - cy).powi(2)).sqrt();
                alpha = (radius + 0.5 - dist).clamp(0.0, 1.0);
            } else if (sx as f32) > (sw as f32 - radius) {
                let cx = sw as f32 - radius;
                let dist = ((sx as f32 - cx).powi(2) + (sy as f32 - cy).powi(2)).sqrt();
                alpha = (radius + 0.5 - dist).clamp(0.0, 1.0);
            }
        }
        if alpha <= 0.0 {
            continue;
        }
        let dp = dst.get_pixel_mut(dx, dy);
        if alpha >= 0.999 {
            *dp = *sp;
        } else {
            let da = 1.0 - alpha;
            dp[0] = (f32::from(sp[0]) * alpha + f32::from(dp[0]) * da).round() as u8;
            dp[1] = (f32::from(sp[1]) * alpha + f32::from(dp[1]) * da).round() as u8;
            dp[2] = (f32::from(sp[2]) * alpha + f32::from(dp[2]) * da).round() as u8;
            dp[3] = 255;
        }
    }
}

fn stroke_window_border(
    dst: &mut RgbaImage,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    r: f32,
    color: Rgba<u8>,
) {
    let mut pixmap = Pixmap::new(w + 4, h + 4).expect("border pixmap");
    let mut pb = tiny_skia::PathBuilder::new();
    let (fx, fy, fw, fh) = (2.0, 2.0, w as f32, h as f32);
    pb.move_to(fx + r, fy);
    pb.line_to(fx + fw - r, fy);
    pb.quad_to(fx + fw, fy, fx + fw, fy + r);
    pb.line_to(fx + fw, fy + fh - r);
    pb.quad_to(fx + fw, fy + fh, fx + fw - r, fy + fh);
    pb.line_to(fx + r, fy + fh);
    pb.quad_to(fx, fy + fh, fx, fy + fh - r);
    pb.line_to(fx, fy + r);
    pb.quad_to(fx, fy, fx + r, fy);
    pb.close();

    if let Some(path) = pb.finish() {
        let mut paint = tiny_skia::Paint {
            anti_alias: true,
            ..tiny_skia::Paint::default()
        };
        paint.set_color(tiny_skia::Color::from_rgba8(
            color[0], color[1], color[2], color[3],
        ));
        let stroke = tiny_skia::Stroke {
            width: 2.0,
            ..tiny_skia::Stroke::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        let overlay = ImageBuffer::from_raw(w + 4, h + 4, pixmap.data().to_vec()).unwrap();
        blit_alpha(dst, &overlay, x.saturating_sub(2), y.saturating_sub(2));
    }
}
