//! Core hardware telemetry domain types, classification stages, and fixed-capacity ring buffers.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// Five-tier thermal severity classification plus `Unknown` for unavailable sensors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThermalStage {
    Unknown,
    Cool,
    Normal,
    Elevated,
    Hot,
    Critical,
}

impl ThermalStage {
    /// Classifies a Celsius reading into a thermal stage.
    ///
    /// Thresholds:
    /// - `< 45 °C`: `Cool`
    /// - `45..65 °C`: `Normal`
    /// - `65..78 °C`: `Elevated`
    /// - `78..88 °C`: `Hot`
    /// - `>= 88 °C`: `Critical`
    #[must_use]
    pub fn from_celsius(temp_c: Option<f32>) -> Self {
        let Some(t) = temp_c else {
            return Self::Unknown;
        };
        if !t.is_finite() {
            return Self::Unknown;
        }
        if t < 45.0 {
            Self::Cool
        } else if t < 65.0 {
            Self::Normal
        } else if t < 78.0 {
            Self::Elevated
        } else if t < 88.0 {
            Self::Hot
        } else {
            Self::Critical
        }
    }

    /// Returns a normalized 0.0..=1.0 severity weight useful for visual blending.
    #[must_use]
    pub const fn weight(self) -> f32 {
        match self {
            Self::Unknown => 0.0,
            Self::Cool => 0.15,
            Self::Normal => 0.38,
            Self::Elevated => 0.62,
            Self::Hot => 0.82,
            Self::Critical => 1.0,
        }
    }
}

/// Five-tier utilization intensity classification (`0..=100%`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UtilizationStage {
    Idle,
    Light,
    Moderate,
    Heavy,
    Saturated,
}

impl UtilizationStage {
    /// Classifies a utilization percentage (`0.0..=100.0`) into an intensity stage.
    #[must_use]
    pub fn from_percent(percent: f32) -> Self {
        if !percent.is_finite() || percent < 15.0 {
            Self::Idle
        } else if percent < 40.0 {
            Self::Light
        } else if percent < 70.0 {
            Self::Moderate
        } else if percent < 90.0 {
            Self::Heavy
        } else {
            Self::Saturated
        }
    }
}

/// Temperature display unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TemperatureUnit {
    #[default]
    Celsius,
    Fahrenheit,
}

impl TemperatureUnit {
    /// Converts a Celsius temperature into this unit.
    #[must_use]
    pub fn convert(self, celsius: f32) -> f32 {
        match self {
            Self::Celsius => celsius,
            Self::Fahrenheit => celsius * 9.0 / 5.0 + 32.0,
        }
    }

    /// Returns the unit symbol (`°C` or `°F`).
    #[must_use]
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Celsius => "°C",
            Self::Fahrenheit => "°F",
        }
    }

    /// Formats a rounded integer temperature with symbol, or `--°C` / `--°F` when unavailable.
    #[must_use]
    pub fn format_short(self, celsius: Option<f32>) -> String {
        match celsius.filter(|v| v.is_finite()) {
            Some(c) => format!("{:.0}{}", self.convert(c).round(), self.symbol()),
            None => format!("--{}", self.symbol()),
        }
    }

    /// Formats a 1-decimal temperature string, or `--` when unavailable.
    #[must_use]
    pub fn format_precise(self, celsius: Option<f32>) -> String {
        match celsius.filter(|v| v.is_finite()) {
            Some(c) => format!("{:.1}{}", self.convert(c), self.symbol()),
            None => format!("--{}", self.symbol()),
        }
    }
}

/// Provenance of the active CPU temperature reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CpuTempSource {
    /// Official Windows PDH ACPI Thermal Zone reporting dynamic values.
    OfficialAcpi,
    /// Official Windows PDH ACPI Thermal Zone detected as static desktop placeholder.
    StaticAcpi,
    /// Read-only HWiNFO shared memory (`Global\HWiNFO_SENS_SM2`).
    HwInfoSharedMemory,
    /// Modern signed PawnIO kernel bytecode driver reading Intel/AMD MSR.
    PawnIoMsr,
    /// No CPU thermal source available.
    #[default]
    Unavailable,
}

/// User preference for selecting CPU temperature telemetry providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CpuTempProviderPref {
    /// Official zero-driver first, automatically upgrading when HWiNFO or PawnIO is available.
    #[default]
    Auto,
    /// Strictly Microsoft official PDH ACPI Thermal Zone only.
    OfficialAcpiOnly,
    /// Prefer HWiNFO shared memory.
    HwInfoOnly,
    /// Prefer PawnIO signed MSR driver.
    PawnIoOnly,
}

/// GPU hardware vendor classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    #[default]
    Other,
}

impl GpuVendor {
    /// Maps a PCI vendor ID to a [`GpuVendor`].
    #[must_use]
    pub const fn from_pci_vendor_id(vendor_id: u32) -> Self {
        match vendor_id {
            0x10DE => Self::Nvidia,
            0x1002 | 0x1022 => Self::Amd,
            0x8086 => Self::Intel,
            _ => Self::Other,
        }
    }
}

/// Provenance of the GPU telemetry reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GpuTelemetrySource {
    /// NVIDIA official user-mode `nvml.dll`.
    Nvml,
    /// Microsoft official WDDM `D3DKMT` performance telemetry + PDH GPU Engine counters.
    D3dkmtAndPdh,
    /// Microsoft official PDH GPU Engine counters only (temperature unavailable).
    PdhOnly,
    #[default]
    Unavailable,
}

/// Instantaneous CPU telemetry sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CpuMetrics {
    pub name: String,
    pub physical_cores: u32,
    pub logical_processors: u32,
    pub usage_percent: f32,
    pub temperature_c: Option<f32>,
    pub temp_source: CpuTempSource,
}

impl CpuMetrics {
    /// Placeholder snapshot before the first live hardware poll finishes.
    #[must_use]
    pub fn placeholder() -> Self {
        Self {
            name: "CPU".to_string(),
            physical_cores: 0,
            logical_processors: 0,
            usage_percent: 0.0,
            temperature_c: None,
            temp_source: CpuTempSource::Unavailable,
        }
    }

    #[must_use]
    pub fn thermal_stage(&self) -> ThermalStage {
        ThermalStage::from_celsius(self.temperature_c)
    }

    #[must_use]
    pub fn utilization_stage(&self) -> UtilizationStage {
        UtilizationStage::from_percent(self.usage_percent)
    }
}

/// Instantaneous GPU telemetry sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuMetrics {
    pub id: String,
    pub name: String,
    pub vendor: GpuVendor,
    pub usage_percent: Option<f32>,
    pub temperature_c: Option<f32>,
    pub vram_used_mb: Option<u64>,
    pub vram_total_mb: Option<u64>,
    pub source: GpuTelemetrySource,
    pub is_virtual: bool,
}

impl GpuMetrics {
    #[must_use]
    pub fn thermal_stage(&self) -> ThermalStage {
        ThermalStage::from_celsius(self.temperature_c)
    }

    #[must_use]
    pub fn utilization_stage(&self) -> UtilizationStage {
        UtilizationStage::from_percent(self.usage_percent.unwrap_or(0.0))
    }
}

/// Combined hardware telemetry snapshot emitted on each polling tick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HardwareSnapshot {
    pub timestamp_ms: u64,
    pub cpu: CpuMetrics,
    pub gpus: Vec<GpuMetrics>,
    pub selected_gpu_id: Option<String>,
}

impl HardwareSnapshot {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            timestamp_ms: 0,
            cpu: CpuMetrics::placeholder(),
            gpus: Vec::new(),
            selected_gpu_id: None,
        }
    }

    /// Resolves the active GPU: explicit user selection if still present, otherwise
    /// the first real hardware (non-virtual) GPU, falling back to the first GPU.
    #[must_use]
    pub fn active_gpu(&self) -> Option<&GpuMetrics> {
        if let Some(selected) = &self.selected_gpu_id
            && let Some(found) = self.gpus.iter().find(|gpu| &gpu.id == selected)
        {
            return Some(found);
        }
        self.gpus
            .iter()
            .find(|gpu| !gpu.is_virtual)
            .or_else(|| self.gpus.first())
    }
}

/// Single time-series sample for sparkline charts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetricPoint {
    pub timestamp_ms: u64,
    pub usage_percent: Option<f32>,
    pub temperature_c: Option<f32>,
}

impl MetricPoint {
    #[must_use]
    pub const fn new(
        timestamp_ms: u64,
        usage_percent: Option<f32>,
        temperature_c: Option<f32>,
    ) -> Self {
        Self {
            timestamp_ms,
            usage_percent,
            temperature_c,
        }
    }
}

/// Aggregated statistics across a [`MetricSeries`] window.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SeriesStats {
    pub usage_min: Option<f32>,
    pub usage_avg: Option<f32>,
    pub usage_max: Option<f32>,
    pub temp_min: Option<f32>,
    pub temp_avg: Option<f32>,
    pub temp_max: Option<f32>,
}

/// Fixed-capacity sliding window of hardware telemetry points.
#[derive(Debug, Clone)]
pub struct MetricSeries {
    capacity: usize,
    points: VecDeque<MetricPoint>,
}

impl MetricSeries {
    /// Creates a new series holding at most `capacity` recent points (minimum 1).
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            capacity: cap,
            points: VecDeque::with_capacity(cap),
        }
    }

    /// Pushes a point, evicting the oldest point when at capacity.
    #[optimize(speed)]
    pub fn push(&mut self, point: MetricPoint) {
        if self.points.len() == self.capacity {
            self.points.pop_front();
        }
        self.points.push_back(point);
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.points.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    #[must_use]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    #[must_use]
    pub fn points(&self) -> &VecDeque<MetricPoint> {
        &self.points
    }

    /// Computes min/avg/max across valid finite samples in this window.
    #[optimize(speed)]
    #[must_use]
    pub fn stats(&self) -> SeriesStats {
        let mut usage_sum = 0.0_f64;
        let mut usage_count = 0_u32;
        let mut usage_min = f32::INFINITY;
        let mut usage_max = f32::NEG_INFINITY;

        let mut temp_sum = 0.0_f64;
        let mut temp_count = 0_u32;
        let mut temp_min = f32::INFINITY;
        let mut temp_max = f32::NEG_INFINITY;

        for pt in &self.points {
            if let Some(u) = pt.usage_percent
                && u.is_finite()
            {
                usage_sum += f64::from(u);
                usage_count += 1;
                usage_min = usage_min.min(u);
                usage_max = usage_max.max(u);
            }
            if let Some(t) = pt.temperature_c
                && t.is_finite()
            {
                temp_sum += f64::from(t);
                temp_count += 1;
                temp_min = temp_min.min(t);
                temp_max = temp_max.max(t);
            }
        }

        SeriesStats {
            usage_min: (usage_count > 0).then_some(usage_min),
            usage_avg: (usage_count > 0).then_some((usage_sum / f64::from(usage_count)) as f32),
            usage_max: (usage_count > 0).then_some(usage_max),
            temp_min: (temp_count > 0).then_some(temp_min),
            temp_avg: (temp_count > 0).then_some((temp_sum / f64::from(temp_count)) as f32),
            temp_max: (temp_count > 0).then_some(temp_max),
        }
    }
}

/// Available procedural high-precision tray icon visual styles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrayStyleId {
    /// Signature Wisp dual ascending luminous ribbons (CPU left, GPU right).
    #[default]
    WispFlame,
    /// Concentric dual precision arc gauges (outer CPU, inner GPU).
    ThermalRing,
    /// Split high-contrast vertical telemetry pillars with peak ticks.
    DualBars,
    /// Pixel-crisp dual numeric readout (top CPU, bottom GPU).
    DigitalDuo,
    /// Distraction-free Zen split orb that shifts hue/glow with load & heat.
    MinimalOrb,
}

impl TrayStyleId {
    /// All tray styles in display order.
    pub const ALL: &'static [Self] = &[
        Self::WispFlame,
        Self::ThermalRing,
        Self::DualBars,
        Self::DigitalDuo,
        Self::MinimalOrb,
    ];

    /// Stable machine identifier used in tray menu IDs and config.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::WispFlame => "wisp-flame",
            Self::ThermalRing => "thermal-ring",
            Self::DualBars => "dual-bars",
            Self::DigitalDuo => "digital-duo",
            Self::MinimalOrb => "minimal-orb",
        }
    }

    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|s| s.slug() == slug)
    }
}

/// Which component metrics the tray icon prioritizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrayMetricMode {
    #[default]
    CpuAndGpu,
    CpuOnly,
    GpuOnly,
}

/// User theme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

/// Effective resolved UI theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResolvedTheme {
    Light,
    Dark,
}

impl ThemePreference {
    #[must_use]
    pub const fn resolve(self, system: ResolvedTheme) -> ResolvedTheme {
        match self {
            Self::System => system,
            Self::Light => ResolvedTheme::Light,
            Self::Dark => ResolvedTheme::Dark,
        }
    }
}

/// User language preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LanguagePreference {
    #[default]
    System,
    English,
    ChineseSimplified,
}

/// Effective resolved UI language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    English,
    ChineseSimplified,
}

impl Language {
    /// Resolves preference against an explicit or OS-detected BCP-47 locale tag.
    #[must_use]
    pub fn resolve(pref: LanguagePreference, system_locale: Option<&str>) -> Self {
        match pref {
            LanguagePreference::English => Self::English,
            LanguagePreference::ChineseSimplified => Self::ChineseSimplified,
            LanguagePreference::System => {
                let tag = system_locale.map(str::to_ascii_lowercase);
                match tag.as_deref() {
                    Some(t) if t.starts_with("zh") => Self::ChineseSimplified,
                    _ => Self::English,
                }
            }
        }
    }

    /// Resolves preference against the live operating system locale via `sys-locale`.
    #[must_use]
    pub fn resolve_system(pref: LanguagePreference) -> Self {
        let detected = sys_locale::get_locale();
        Self::resolve(pref, detected.as_deref())
    }
}
