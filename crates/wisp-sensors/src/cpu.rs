//! Microsoft official CPU metadata and utilization sampling (PDH + `GetSystemTimes` fallback).

use tracing::debug;

/// Static CPU identification and core topology.
#[derive(Debug, Clone)]
pub struct CpuInfo {
    pub name: String,
    pub physical_cores: u32,
    pub logical_processors: u32,
}

impl CpuInfo {
    /// Detects processor brand string and physical/logical topology via Windows APIs.
    #[must_use]
    pub fn detect() -> Self {
        let name = read_cpu_brand_name().unwrap_or_else(|| "Windows Processor".to_string());
        let (physical_cores, logical_processors) = detect_cpu_topology();
        Self {
            name,
            physical_cores,
            logical_processors,
        }
    }
}

#[cfg(windows)]
fn read_cpu_brand_name() -> Option<String> {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
        .ok()?;
    let raw: String = key.get_value("ProcessorNameString").ok()?;
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    (!collapsed.is_empty()).then_some(collapsed)
}

#[cfg(not(windows))]
fn read_cpu_brand_name() -> Option<String> {
    None
}

#[cfg(windows)]
fn detect_cpu_topology() -> (u32, u32) {
    use windows::Win32::System::SystemInformation::{
        GetLogicalProcessorInformationEx, RelationProcessorCore,
        SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
    };

    let logical = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1);

    let mut len: u32 = 0;
    // SAFETY: Querying required byte length with NULL buffer.
    let _ = unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut len) };
    if len == 0 {
        return (logical, logical);
    }

    let mut buf = vec![0_u8; len as usize];
    // SAFETY: Buffer has `len` bytes as requested by Win32.
    let ok = unsafe {
        GetLogicalProcessorInformationEx(
            RelationProcessorCore,
            Some(
                buf.as_mut_ptr()
                    .cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>(),
            ),
            &mut len,
        )
    };
    if ok.is_err() {
        return (logical, logical);
    }

    let mut physical = 0_u32;
    let mut offset = 0_usize;
    let limit = len as usize;
    while offset + std::mem::size_of::<u32>() * 2 <= limit {
        // SAFETY: Each variable-length record begins at `offset` within initialized `buf[..limit]`.
        let record = unsafe {
            &*(buf
                .as_ptr()
                .add(offset)
                .cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>())
        };
        if record.Size == 0 {
            break;
        }
        physical += 1;
        offset = offset.saturating_add(record.Size as usize);
    }

    (physical.max(1), logical)
}

#[cfg(not(windows))]
fn detect_cpu_topology() -> (u32, u32) {
    let logical = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1);
    (logical, logical)
}

/// Live CPU utilization reader using Microsoft PDH (`% Processor Utility`, matching Task Manager)
/// with automatic fallback to Win32 `GetSystemTimes`.
pub struct CpuUsageReader {
    #[cfg(windows)]
    pdh: Option<(
        crate::pdh::PdhQuery,
        windows::Win32::System::Performance::PDH_HCOUNTER,
    )>,
    #[cfg(windows)]
    prev_times: Option<(u64, u64, u64)>,
}

impl Default for CpuUsageReader {
    fn default() -> Self {
        Self::new()
    }
}

impl CpuUsageReader {
    #[must_use]
    pub fn new() -> Self {
        #[cfg(windows)]
        {
            let pdh = init_cpu_pdh();
            let prev_times = read_system_times();
            Self { pdh, prev_times }
        }
        #[cfg(not(windows))]
        {
            Self {}
        }
    }

    /// Collects and returns total CPU utilization in `0.0..=100.0`.
    pub fn sample(&mut self) -> f32 {
        #[cfg(windows)]
        {
            if let Some((ref query, counter)) = self.pdh
                && query.collect().is_ok()
                && let Some(val) = query.read_double(counter)
            {
                // Update fallback baseline so switching is seamless if PDH ever resets.
                self.prev_times = read_system_times();
                return (val as f32).clamp(0.0, 100.0);
            }
            self.sample_system_times().unwrap_or(0.0)
        }
        #[cfg(not(windows))]
        {
            0.0
        }
    }

    #[cfg(windows)]
    fn sample_system_times(&mut self) -> Option<f32> {
        let now = read_system_times()?;
        let prev = self.prev_times.replace(now)?;
        let d_idle = now.0.saturating_sub(prev.0);
        let d_kernel = now.1.saturating_sub(prev.1);
        let d_user = now.2.saturating_sub(prev.2);
        let total = d_kernel.saturating_add(d_user);
        if total == 0 {
            return Some(0.0);
        }
        let busy = total.saturating_sub(d_idle);
        Some(((busy as f64 / total as f64) * 100.0) as f32)
    }
}

#[cfg(windows)]
fn init_cpu_pdh() -> Option<(
    crate::pdh::PdhQuery,
    windows::Win32::System::Performance::PDH_HCOUNTER,
)> {
    let query = crate::pdh::PdhQuery::open().ok()?;
    // Prefer `% Processor Utility` (matches Windows 10/11 Task Manager on turbo CPUs).
    let counter = query
        .add_english_counter(r"\Processor Information(_Total)\% Processor Utility")
        .or_else(|_| query.add_english_counter(r"\Processor(_Total)\% Processor Time"))
        .ok()?;
    let _ = query.collect();
    debug!("initialized official PDH CPU utilization counter");
    Some((query, counter))
}

#[cfg(windows)]
fn read_system_times() -> Option<(u64, u64, u64)> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::GetSystemTimes;

    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: All three pointers reference initialized stack `FILETIME` structs.
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;

    let to_u64 = |ft: FILETIME| (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime);
    Some((to_u64(idle), to_u64(kernel), to_u64(user)))
}
