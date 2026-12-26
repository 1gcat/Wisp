//! Compile-time checked English & Simplified Chinese localization tables.

use crate::model::{
    CpuTempProviderPref, CpuTempSource, GpuTelemetrySource, Language, LanguagePreference,
    ThemePreference, ThermalStage, TrayMetricMode, TrayStyleId,
};

/// Exhaustive set of localized UI, tray, sensor, and updater strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextKey {
    AppName,
    AppTagline,
    NavMonitor,
    NavAppearance,
    NavSensorsUpdates,
    CpuTitle,
    GpuTitle,
    Temperature,
    Utilization,
    Peak,
    Average,
    Min,
    Vram,
    CoresLabel,
    NoGpuDetected,
    SensorSource,
    SourceOfficialAcpi,
    SourceStaticAcpi,
    SourceHwInfo,
    SourcePawnIo,
    SourceUnavailable,
    GpuSourceNvml,
    GpuSourceD3dkmt,
    GpuSourcePdhOnly,
    StaticAcpiHint,
    StageUnknown,
    StageCool,
    StageNormal,
    StageElevated,
    StageHot,
    StageCritical,
    SectionTrayStyles,
    TrayStylesSubtitle,
    TrayStyleWispFlame,
    TrayStyleWispFlameDesc,
    TrayStyleThermalRing,
    TrayStyleThermalRingDesc,
    TrayStyleDualBars,
    TrayStyleDualBarsDesc,
    TrayStyleDigitalDuo,
    TrayStyleDigitalDuoDesc,
    TrayStyleMinimalOrb,
    TrayStyleMinimalOrbDesc,
    PreviewStageLabel,
    TrayMetricModeLabel,
    MetricModeCpuAndGpu,
    MetricModeCpuOnly,
    MetricModeGpuOnly,
    SectionAppearance,
    ThemeLabel,
    ThemeSystem,
    ThemeLight,
    ThemeDark,
    LanguageLabel,
    LanguageSystem,
    LanguageEnglish,
    LanguageChinese,
    TempUnitLabel,
    PollIntervalLabel,
    SectionBehavior,
    StartWithWindows,
    StartMinimized,
    CloseToTray,
    SectionSensors,
    CpuTempProviderLabel,
    ProviderAuto,
    ProviderOfficialAcpi,
    ProviderHwInfo,
    ProviderPawnIo,
    PawnIoGuideHint,
    GpuAdapterLabel,
    GpuAdapterAuto,
    SectionStorage,
    InstallModeLabel,
    InstallModeInstalled,
    InstallModePortable,
    DataDirLabel,
    OpenDataFolder,
    OpenLogsFolder,
    SectionUpdates,
    CurrentVersion,
    CheckOnStartup,
    CheckNow,
    UpdateChecking,
    UpdateUpToDate,
    UpdateAvailableTitle,
    UpdateDownloadAndInstall,
    UpdateOpenDownloadPage,
    UpdateDownloading,
    UpdateCancelDownload,
    UpdateInstalling,
    UpdateFailedCheck,
    UpdateFailedDownload,
    UpdateFailedInstall,
    UpdateRetry,
    TrayShowWindow,
    TrayHideWindow,
    TrayStylesMenu,
    TrayCheckUpdates,
    TrayUpdateBadge,
    TrayQuit,
}

impl TextKey {
    /// Complete slice of every key, verified by unit tests for non-empty translations.
    pub const ALL: &'static [Self] = &[
        Self::AppName,
        Self::AppTagline,
        Self::NavMonitor,
        Self::NavAppearance,
        Self::NavSensorsUpdates,
        Self::CpuTitle,
        Self::GpuTitle,
        Self::Temperature,
        Self::Utilization,
        Self::Peak,
        Self::Average,
        Self::Min,
        Self::Vram,
        Self::CoresLabel,
        Self::NoGpuDetected,
        Self::SensorSource,
        Self::SourceOfficialAcpi,
        Self::SourceStaticAcpi,
        Self::SourceHwInfo,
        Self::SourcePawnIo,
        Self::SourceUnavailable,
        Self::GpuSourceNvml,
        Self::GpuSourceD3dkmt,
        Self::GpuSourcePdhOnly,
        Self::StaticAcpiHint,
        Self::StageUnknown,
        Self::StageCool,
        Self::StageNormal,
        Self::StageElevated,
        Self::StageHot,
        Self::StageCritical,
        Self::SectionTrayStyles,
        Self::TrayStylesSubtitle,
        Self::TrayStyleWispFlame,
        Self::TrayStyleWispFlameDesc,
        Self::TrayStyleThermalRing,
        Self::TrayStyleThermalRingDesc,
        Self::TrayStyleDualBars,
        Self::TrayStyleDualBarsDesc,
        Self::TrayStyleDigitalDuo,
        Self::TrayStyleDigitalDuoDesc,
        Self::TrayStyleMinimalOrb,
        Self::TrayStyleMinimalOrbDesc,
        Self::PreviewStageLabel,
        Self::TrayMetricModeLabel,
        Self::MetricModeCpuAndGpu,
        Self::MetricModeCpuOnly,
        Self::MetricModeGpuOnly,
        Self::SectionAppearance,
        Self::ThemeLabel,
        Self::ThemeSystem,
        Self::ThemeLight,
        Self::ThemeDark,
        Self::LanguageLabel,
        Self::LanguageSystem,
        Self::LanguageEnglish,
        Self::LanguageChinese,
        Self::TempUnitLabel,
        Self::PollIntervalLabel,
        Self::SectionBehavior,
        Self::StartWithWindows,
        Self::StartMinimized,
        Self::CloseToTray,
        Self::SectionSensors,
        Self::CpuTempProviderLabel,
        Self::ProviderAuto,
        Self::ProviderOfficialAcpi,
        Self::ProviderHwInfo,
        Self::ProviderPawnIo,
        Self::PawnIoGuideHint,
        Self::GpuAdapterLabel,
        Self::GpuAdapterAuto,
        Self::SectionStorage,
        Self::InstallModeLabel,
        Self::InstallModeInstalled,
        Self::InstallModePortable,
        Self::DataDirLabel,
        Self::OpenDataFolder,
        Self::OpenLogsFolder,
        Self::SectionUpdates,
        Self::CurrentVersion,
        Self::CheckOnStartup,
        Self::CheckNow,
        Self::UpdateChecking,
        Self::UpdateUpToDate,
        Self::UpdateAvailableTitle,
        Self::UpdateDownloadAndInstall,
        Self::UpdateOpenDownloadPage,
        Self::UpdateDownloading,
        Self::UpdateCancelDownload,
        Self::UpdateInstalling,
        Self::UpdateFailedCheck,
        Self::UpdateFailedDownload,
        Self::UpdateFailedInstall,
        Self::UpdateRetry,
        Self::TrayShowWindow,
        Self::TrayHideWindow,
        Self::TrayStylesMenu,
        Self::TrayCheckUpdates,
        Self::TrayUpdateBadge,
        Self::TrayQuit,
    ];
}

/// Lightweight zero-allocation localization facade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct I18n {
    lang: Language,
}

impl I18n {
    #[must_use]
    pub const fn new(lang: Language) -> Self {
        Self { lang }
    }

    #[must_use]
    pub fn from_preference(pref: LanguagePreference) -> Self {
        Self::new(Language::resolve_system(pref))
    }

    #[must_use]
    pub const fn language(self) -> Language {
        self.lang
    }

    /// Resolves a localized string for `key`.
    #[must_use]
    pub const fn t(self, key: TextKey) -> &'static str {
        match self.lang {
            Language::English => en(key),
            Language::ChineseSimplified => zh(key),
        }
    }

    #[must_use]
    pub const fn tray_style_name(self, style: TrayStyleId) -> &'static str {
        self.t(match style {
            TrayStyleId::WispFlame => TextKey::TrayStyleWispFlame,
            TrayStyleId::ThermalRing => TextKey::TrayStyleThermalRing,
            TrayStyleId::DualBars => TextKey::TrayStyleDualBars,
            TrayStyleId::DigitalDuo => TextKey::TrayStyleDigitalDuo,
            TrayStyleId::MinimalOrb => TextKey::TrayStyleMinimalOrb,
        })
    }

    #[must_use]
    pub const fn tray_style_desc(self, style: TrayStyleId) -> &'static str {
        self.t(match style {
            TrayStyleId::WispFlame => TextKey::TrayStyleWispFlameDesc,
            TrayStyleId::ThermalRing => TextKey::TrayStyleThermalRingDesc,
            TrayStyleId::DualBars => TextKey::TrayStyleDualBarsDesc,
            TrayStyleId::DigitalDuo => TextKey::TrayStyleDigitalDuoDesc,
            TrayStyleId::MinimalOrb => TextKey::TrayStyleMinimalOrbDesc,
        })
    }

    #[must_use]
    pub const fn thermal_stage(self, stage: ThermalStage) -> &'static str {
        self.t(match stage {
            ThermalStage::Unknown => TextKey::StageUnknown,
            ThermalStage::Cool => TextKey::StageCool,
            ThermalStage::Normal => TextKey::StageNormal,
            ThermalStage::Elevated => TextKey::StageElevated,
            ThermalStage::Hot => TextKey::StageHot,
            ThermalStage::Critical => TextKey::StageCritical,
        })
    }

    #[must_use]
    pub const fn cpu_temp_source(self, src: CpuTempSource) -> &'static str {
        self.t(match src {
            CpuTempSource::OfficialAcpi => TextKey::SourceOfficialAcpi,
            CpuTempSource::StaticAcpi => TextKey::SourceStaticAcpi,
            CpuTempSource::HwInfoSharedMemory => TextKey::SourceHwInfo,
            CpuTempSource::PawnIoMsr => TextKey::SourcePawnIo,
            CpuTempSource::Unavailable => TextKey::SourceUnavailable,
        })
    }

    #[must_use]
    pub const fn gpu_source(self, src: GpuTelemetrySource) -> &'static str {
        self.t(match src {
            GpuTelemetrySource::Nvml => TextKey::GpuSourceNvml,
            GpuTelemetrySource::D3dkmtAndPdh => TextKey::GpuSourceD3dkmt,
            GpuTelemetrySource::PdhOnly => TextKey::GpuSourcePdhOnly,
            GpuTelemetrySource::Unavailable => TextKey::SourceUnavailable,
        })
    }

    #[must_use]
    pub const fn theme_pref(self, pref: ThemePreference) -> &'static str {
        self.t(match pref {
            ThemePreference::System => TextKey::ThemeSystem,
            ThemePreference::Light => TextKey::ThemeLight,
            ThemePreference::Dark => TextKey::ThemeDark,
        })
    }

    #[must_use]
    pub const fn lang_pref(self, pref: LanguagePreference) -> &'static str {
        self.t(match pref {
            LanguagePreference::System => TextKey::LanguageSystem,
            LanguagePreference::English => TextKey::LanguageEnglish,
            LanguagePreference::ChineseSimplified => TextKey::LanguageChinese,
        })
    }

    #[must_use]
    pub const fn tray_metric_mode(self, mode: TrayMetricMode) -> &'static str {
        self.t(match mode {
            TrayMetricMode::CpuAndGpu => TextKey::MetricModeCpuAndGpu,
            TrayMetricMode::CpuOnly => TextKey::MetricModeCpuOnly,
            TrayMetricMode::GpuOnly => TextKey::MetricModeGpuOnly,
        })
    }

    #[must_use]
    pub const fn cpu_provider_pref(self, pref: CpuTempProviderPref) -> &'static str {
        self.t(match pref {
            CpuTempProviderPref::Auto => TextKey::ProviderAuto,
            CpuTempProviderPref::OfficialAcpiOnly => TextKey::ProviderOfficialAcpi,
            CpuTempProviderPref::HwInfoOnly => TextKey::ProviderHwInfo,
            CpuTempProviderPref::PawnIoOnly => TextKey::ProviderPawnIo,
        })
    }
}

const fn en(key: TextKey) -> &'static str {
    match key {
        TextKey::AppName => "Wisp",
        TextKey::AppTagline => "Featherlight Hardware Telemetry",
        TextKey::NavMonitor => "Monitor",
        TextKey::NavAppearance => "Tray & Style",
        TextKey::NavSensorsUpdates => "Sensors & Updates",
        TextKey::CpuTitle => "Processor (CPU)",
        TextKey::GpuTitle => "Graphics (GPU)",
        TextKey::Temperature => "Temperature",
        TextKey::Utilization => "Utilization",
        TextKey::Peak => "Peak",
        TextKey::Average => "Avg",
        TextKey::Min => "Min",
        TextKey::Vram => "VRAM",
        TextKey::CoresLabel => "Cores",
        TextKey::NoGpuDetected => "No compatible hardware GPU detected",
        TextKey::SensorSource => "Source",
        TextKey::SourceOfficialAcpi => "Windows ACPI",
        TextKey::SourceStaticAcpi => "ACPI (Static)",
        TextKey::SourceHwInfo => "HWiNFO SM2",
        TextKey::SourcePawnIo => "PawnIO MSR",
        TextKey::SourceUnavailable => "Unavailable",
        TextKey::GpuSourceNvml => "NVIDIA NVML",
        TextKey::GpuSourceD3dkmt => "Windows WDDM",
        TextKey::GpuSourcePdhOnly => "Windows PDH",
        TextKey::StaticAcpiHint => {
            "Desktop ACPI reports a fixed zone value. Enable HWiNFO Shared Memory or install signed PawnIO for live CPU package temperature."
        }
        TextKey::StageUnknown => "N/A",
        TextKey::StageCool => "Cool",
        TextKey::StageNormal => "Normal",
        TextKey::StageElevated => "Warm",
        TextKey::StageHot => "Hot",
        TextKey::StageCritical => "Critical",
        TextKey::SectionTrayStyles => "Dynamic Tray Icon Styles",
        TextKey::TrayStylesSubtitle => {
            "High-DPI procedural icons reacting across 5 thermal & load stages."
        }
        TextKey::TrayStyleWispFlame => "Wisp Flame",
        TextKey::TrayStyleWispFlameDesc => "Dual luminous ribbons for CPU & GPU load and heat",
        TextKey::TrayStyleThermalRing => "Thermal Ring",
        TextKey::TrayStyleThermalRingDesc => "Concentric twin arc gauges (outer CPU, inner GPU)",
        TextKey::TrayStyleDualBars => "Dual Bars",
        TextKey::TrayStyleDualBarsDesc => "Crisp split vertical pillars with thermal fill",
        TextKey::TrayStyleDigitalDuo => "Digital Duo",
        TextKey::TrayStyleDigitalDuoDesc => "Pixel-aligned dual numeric telemetry badge",
        TextKey::TrayStyleMinimalOrb => "Minimal Orb",
        TextKey::TrayStyleMinimalOrbDesc => "Calm Zen split orb shifting glow under load",
        TextKey::PreviewStageLabel => "Preview Stage",
        TextKey::TrayMetricModeLabel => "Tray Focus",
        TextKey::MetricModeCpuAndGpu => "CPU + GPU",
        TextKey::MetricModeCpuOnly => "CPU Only",
        TextKey::MetricModeGpuOnly => "GPU Only",
        TextKey::SectionAppearance => "Appearance & Language",
        TextKey::ThemeLabel => "Theme",
        TextKey::ThemeSystem => "System",
        TextKey::ThemeLight => "Light",
        TextKey::ThemeDark => "Dark",
        TextKey::LanguageLabel => "Language",
        TextKey::LanguageSystem => "System",
        TextKey::LanguageEnglish => "English",
        TextKey::LanguageChinese => "简体中文",
        TextKey::TempUnitLabel => "Temperature Unit",
        TextKey::PollIntervalLabel => "Refresh Interval",
        TextKey::SectionBehavior => "Desktop Behavior",
        TextKey::StartWithWindows => "Launch at Windows sign-in",
        TextKey::StartMinimized => "Start minimized to system tray",
        TextKey::CloseToTray => "Keep running in tray when window closes",
        TextKey::SectionSensors => "Hardware Sensor Sources",
        TextKey::CpuTempProviderLabel => "CPU Temperature Provider",
        TextKey::ProviderAuto => "Auto (Official + Extensions)",
        TextKey::ProviderOfficialAcpi => "Microsoft ACPI Only",
        TextKey::ProviderHwInfo => "HWiNFO Shared Memory",
        TextKey::ProviderPawnIo => "PawnIO Signed MSR",
        TextKey::PawnIoGuideHint => {
            "Optional: install the signed PawnIO driver (`winget install namazso.PawnIO`) or enable HWiNFO Shared Memory for exact desktop CPU die temperatures."
        }
        TextKey::GpuAdapterLabel => "Active GPU Adapter",
        TextKey::GpuAdapterAuto => "Auto (Primary Hardware GPU)",
        TextKey::SectionStorage => "Edition & Data Directory",
        TextKey::InstallModeLabel => "Distribution",
        TextKey::InstallModeInstalled => "Installed Edition",
        TextKey::InstallModePortable => "Portable Edition",
        TextKey::DataDirLabel => "Data Directory",
        TextKey::OpenDataFolder => "Open Data Folder",
        TextKey::OpenLogsFolder => "Open Logs",
        TextKey::SectionUpdates => "Software Updates",
        TextKey::CurrentVersion => "Current Version",
        TextKey::CheckOnStartup => "Check for updates on startup",
        TextKey::CheckNow => "Check Now",
        TextKey::UpdateChecking => "Checking for updates...",
        TextKey::UpdateUpToDate => "You are up to date",
        TextKey::UpdateAvailableTitle => "New version available",
        TextKey::UpdateDownloadAndInstall => "Download & Install",
        TextKey::UpdateOpenDownloadPage => "Open Download Page",
        TextKey::UpdateDownloading => "Downloading installer...",
        TextKey::UpdateCancelDownload => "Cancel",
        TextKey::UpdateInstalling => "Launching installer...",
        TextKey::UpdateFailedCheck => "Update check failed",
        TextKey::UpdateFailedDownload => "Download failed",
        TextKey::UpdateFailedInstall => "Installer launch failed",
        TextKey::UpdateRetry => "Retry",
        TextKey::TrayShowWindow => "Open Wisp",
        TextKey::TrayHideWindow => "Hide Wisp",
        TextKey::TrayStylesMenu => "Tray Icon Style",
        TextKey::TrayCheckUpdates => "Check for Updates",
        TextKey::TrayUpdateBadge => "Update Available",
        TextKey::TrayQuit => "Quit Wisp",
    }
}

const fn zh(key: TextKey) -> &'static str {
    match key {
        TextKey::AppName => "Wisp",
        TextKey::AppTagline => "如缕轻盈的原生硬件监控",
        TextKey::NavMonitor => "实时监控",
        TextKey::NavAppearance => "托盘与外观",
        TextKey::NavSensorsUpdates => "传感器与更新",
        TextKey::CpuTitle => "处理器 (CPU)",
        TextKey::GpuTitle => "图形处理器 (GPU)",
        TextKey::Temperature => "温度",
        TextKey::Utilization => "使用率",
        TextKey::Peak => "峰值",
        TextKey::Average => "均值",
        TextKey::Min => "最低",
        TextKey::Vram => "显存",
        TextKey::CoresLabel => "核心",
        TextKey::NoGpuDetected => "未检测到可用的硬件 GPU",
        TextKey::SensorSource => "数据源",
        TextKey::SourceOfficialAcpi => "微软官方 ACPI",
        TextKey::SourceStaticAcpi => "ACPI（静态占位）",
        TextKey::SourceHwInfo => "HWiNFO 共享内存",
        TextKey::SourcePawnIo => "PawnIO MSR",
        TextKey::SourceUnavailable => "暂不可用",
        TextKey::GpuSourceNvml => "NVIDIA NVML",
        TextKey::GpuSourceD3dkmt => "微软 WDDM",
        TextKey::GpuSourcePdhOnly => "微软 PDH",
        TextKey::StaticAcpiHint => {
            "当前台式机主板 ACPI 返回固定占位温度。可开启 HWiNFO 共享内存或安装签名 PawnIO 驱动获取实时 CPU 核心温度。"
        }
        TextKey::StageUnknown => "未知",
        TextKey::StageCool => "清凉",
        TextKey::StageNormal => "正常",
        TextKey::StageElevated => "偏暖",
        TextKey::StageHot => "高温",
        TextKey::StageCritical => "过热",
        TextKey::SectionTrayStyles => "动态高精度托盘图标风格",
        TextKey::TrayStylesSubtitle => {
            "高分抗锯齿程序化绘制，随 CPU / GPU 温度与使用率 5 阶段实时演变。"
        }
        TextKey::TrayStyleWispFlame => "灵息微芒",
        TextKey::TrayStyleWispFlameDesc => "双流光丝带同步映射 CPU 与 GPU 负载和热阶",
        TextKey::TrayStyleThermalRing => "双环温仪",
        TextKey::TrayStyleThermalRingDesc => "外环 CPU、内环 GPU 同心精密弧形表盘",
        TextKey::TrayStyleDualBars => "双柱仪",
        TextKey::TrayStyleDualBarsDesc => "高对比左右双柱指示，16px 依然锐利清晰",
        TextKey::TrayStyleDigitalDuo => "数显双读",
        TextKey::TrayStyleDigitalDuoDesc => "像素级对齐的上下双行实时温度/负载数显",
        TextKey::TrayStyleMinimalOrb => "极简灵珠",
        TextKey::TrayStyleMinimalOrbDesc => "静谧无打扰双半圆微光点，随热载渐变流转",
        TextKey::PreviewStageLabel => "预览热阶",
        TextKey::TrayMetricModeLabel => "托盘聚焦",
        TextKey::MetricModeCpuAndGpu => "CPU + GPU",
        TextKey::MetricModeCpuOnly => "仅 CPU",
        TextKey::MetricModeGpuOnly => "仅 GPU",
        TextKey::SectionAppearance => "外观与语言",
        TextKey::ThemeLabel => "界面主题",
        TextKey::ThemeSystem => "跟随系统",
        TextKey::ThemeLight => "浅色",
        TextKey::ThemeDark => "深色",
        TextKey::LanguageLabel => "显示语言",
        TextKey::LanguageSystem => "跟随系统",
        TextKey::LanguageEnglish => "English",
        TextKey::LanguageChinese => "简体中文",
        TextKey::TempUnitLabel => "温度单位",
        TextKey::PollIntervalLabel => "采样间隔",
        TextKey::SectionBehavior => "桌面行为",
        TextKey::StartWithWindows => "开机自动启动",
        TextKey::StartMinimized => "启动时最小化到系统托盘",
        TextKey::CloseToTray => "关闭窗口时隐藏至托盘继续运行",
        TextKey::SectionSensors => "硬件传感器数据源",
        TextKey::CpuTempProviderLabel => "CPU 温度后端",
        TextKey::ProviderAuto => "自动（官方优先 + 扩展源）",
        TextKey::ProviderOfficialAcpi => "仅微软官方 ACPI",
        TextKey::ProviderHwInfo => "HWiNFO 共享内存",
        TextKey::ProviderPawnIo => "PawnIO 签名驱动",
        TextKey::PawnIoGuideHint => {
            "可选扩展：安装官方签名的 PawnIO 驱动（winget install namazso.PawnIO）或开启 HWiNFO 共享内存，即可在台式机读取精准 CPU 封装温度。"
        }
        TextKey::GpuAdapterLabel => "监控显卡",
        TextKey::GpuAdapterAuto => "自动（首选独立/硬件显卡）",
        TextKey::SectionStorage => "发行版本与数据目录",
        TextKey::InstallModeLabel => "运行模式",
        TextKey::InstallModeInstalled => "安装版",
        TextKey::InstallModePortable => "便携版",
        TextKey::DataDirLabel => "数据目录",
        TextKey::OpenDataFolder => "打开数据目录",
        TextKey::OpenLogsFolder => "打开日志目录",
        TextKey::SectionUpdates => "软件更新",
        TextKey::CurrentVersion => "当前版本",
        TextKey::CheckOnStartup => "启动时自动检查更新",
        TextKey::CheckNow => "立即检查",
        TextKey::UpdateChecking => "正在检查新版本...",
        TextKey::UpdateUpToDate => "当前已是最新版本",
        TextKey::UpdateAvailableTitle => "发现新版本",
        TextKey::UpdateDownloadAndInstall => "一键下载并安装",
        TextKey::UpdateOpenDownloadPage => "前往下载新版",
        TextKey::UpdateDownloading => "正在下载安装包...",
        TextKey::UpdateCancelDownload => "取消下载",
        TextKey::UpdateInstalling => "正在拉起安装程序...",
        TextKey::UpdateFailedCheck => "检查更新失败",
        TextKey::UpdateFailedDownload => "安装包下载失败",
        TextKey::UpdateFailedInstall => "启动安装程序失败",
        TextKey::UpdateRetry => "重试",
        TextKey::TrayShowWindow => "打开 Wisp",
        TextKey::TrayHideWindow => "隐藏窗口",
        TextKey::TrayStylesMenu => "切换托盘风格",
        TextKey::TrayCheckUpdates => "检查更新",
        TextKey::TrayUpdateBadge => "发现新版本",
        TextKey::TrayQuit => "退出 Wisp",
    }
}
