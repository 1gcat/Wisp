//! Official-first Windows hardware telemetry engine for **Wisp** (CPU & GPU usage and temperature).
//!
//! Architecture:
//! - **CPU usage**: Microsoft PDH (`\Processor Information(_Total)\% Processor Utility`, matching
//!   Windows 10/11 Task Manager), with automatic fallback to `GetSystemTimes`.
//! - **CPU temperature**: Pluggable chain — optional read-only HWiNFO Shared Memory
//!   (`Global\HWiNFO_SENS_SM2`), optional modern signed PawnIO (`PawnIOLib.dll`), and Microsoft
//!   official PDH ACPI Thermal Zone with static-placeholder detection.
//! - **GPU usage & temperature**: Microsoft DXGI hardware adapter enumeration + NVIDIA official
//!   user-mode `nvml.dll` + Microsoft WDDM `D3DKMTQueryAdapterInfo(KMTQAITYPE_ADAPTERPERFDATA)` +
//!   Microsoft PDH `\GPU Engine(*)\Utilization Percentage`.

pub mod cpu;
pub mod cpu_temp;
pub mod gpu;
#[cfg(windows)]
pub mod pdh;

use std::time::{SystemTime, UNIX_EPOCH};

use thiserror::Error;
use wisp_core::model::{CpuMetrics, CpuTempProviderPref, HardwareSnapshot};

use crate::cpu::{CpuInfo, CpuUsageReader};
use crate::cpu_temp::CpuTempChain;
use crate::gpu::GpuTelemetryEngine;

#[derive(Debug, Error)]
pub enum SensorError {
    #[error("PDH call failed with status 0x{0:08X}")]
    Pdh(u32),
    #[error("Win32 API error: {0}")]
    Win32(String),
}

/// Top-level hardware telemetry monitor producing [`HardwareSnapshot`] readings on each poll tick.
pub struct HardwareMonitor {
    cpu_info: CpuInfo,
    cpu_usage: CpuUsageReader,
    cpu_temp: CpuTempChain,
    gpu_engine: GpuTelemetryEngine,
}

impl Default for HardwareMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl HardwareMonitor {
    /// Initializes all official Windows telemetry handles and probes available optional providers.
    #[must_use]
    pub fn new() -> Self {
        Self {
            cpu_info: CpuInfo::detect(),
            cpu_usage: CpuUsageReader::new(),
            cpu_temp: CpuTempChain::new(),
            gpu_engine: GpuTelemetryEngine::new(),
        }
    }

    /// Returns whether the optional signed PawnIO driver is detected on this system.
    #[must_use]
    pub fn is_pawnio_installed(&self) -> bool {
        self.cpu_temp.is_pawnio_installed()
    }

    /// Returns whether HWiNFO shared memory is currently active on this system.
    #[must_use]
    pub fn is_hwinfo_active(&self) -> bool {
        self.cpu_temp.is_hwinfo_active()
    }

    /// Samples current CPU and GPU utilization & temperature metrics.
    pub fn sample(
        &mut self,
        cpu_temp_pref: CpuTempProviderPref,
        selected_gpu_id: Option<String>,
    ) -> HardwareSnapshot {
        let now_ms = unix_now_ms();
        let usage_percent = self.cpu_usage.sample().clamp(0.0, 100.0);
        let (temperature_c, temp_source) = self.cpu_temp.sample(cpu_temp_pref, now_ms);
        let gpus = self.gpu_engine.sample();

        HardwareSnapshot {
            timestamp_ms: now_ms,
            cpu: CpuMetrics {
                name: self.cpu_info.name.clone(),
                physical_cores: self.cpu_info.physical_cores,
                logical_processors: self.cpu_info.logical_processors,
                usage_percent,
                temperature_c,
                temp_source,
            },
            gpus,
            selected_gpu_id,
        }
    }
}

fn unix_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
