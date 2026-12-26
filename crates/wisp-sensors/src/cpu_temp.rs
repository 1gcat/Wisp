//! Pluggable CPU temperature provider chain:
//! 1. HWiNFO Shared Memory (`Global\HWiNFO_SENS_SM2`, read-only, zero driver)
//! 2. Modern signed PawnIO (`PawnIOLib.dll` optional external driver detection)
//! 3. Microsoft official PDH ACPI Thermal Zone (`\Thermal Zone Information(*)\High Precision Temperature`)
//!    with automatic detection of frozen desktop motherboard placeholders (`CpuTempSource::StaticAcpi`).

use wisp_core::model::{CpuTempProviderPref, CpuTempSource};

const HWINFO_MAGIC: u32 = 0x5369_5748; // 'SiWH'
const HWINFO_HEADER_MIN_LEN: usize = 44;
const HWINFO_SENSOR_TYPE_TEMP: u32 = 1;

/// Detects frozen motherboard ACPI thermal zones (common on Intel/AMD desktop boards where
/// `\_TZ.TZ00` stays pinned at e.g. `3010 dK / 27.85 °C` regardless of CPU load).
#[derive(Debug, Default)]
pub struct StaticAcpiDetector {
    first_seen_ms: Option<u64>,
    last_value: Option<f32>,
    identical_streak: u32,
}

impl StaticAcpiDetector {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Observes a Celsius ACPI reading at `now_ms` and classifies whether it appears live or static.
    pub fn observe(&mut self, temp_c: f32, now_ms: u64) -> CpuTempSource {
        match self.last_value {
            Some(prev) if (prev - temp_c).abs() < 0.05 => {
                self.identical_streak = self.identical_streak.saturating_add(1);
                let elapsed = now_ms.saturating_sub(self.first_seen_ms.unwrap_or(now_ms));
                // Common desktop motherboard ACPI dummy values sit near 27.85°C (301 K) or 26.85°C (300 K).
                let is_common_dummy = (temp_c - 27.85).abs() < 1.2 || (temp_c - 26.85).abs() < 0.6;
                if (is_common_dummy && self.identical_streak >= 3 && elapsed >= 3_000)
                    || (self.identical_streak >= 10 && elapsed >= 10_000)
                {
                    return CpuTempSource::StaticAcpi;
                }
            }
            _ => {
                self.first_seen_ms = Some(now_ms);
                self.last_value = Some(temp_c);
                self.identical_streak = 1;
            }
        }
        CpuTempSource::OfficialAcpi
    }
}

/// Pure deterministic parser for HWiNFO `Global\HWiNFO_SENS_SM2` shared-memory snapshots.
///
/// Selects the highest-priority CPU temperature sensor (`CPU Package` > `CPU (Tctl/Tdie)` >
/// `Core Max` > `CPU Die` > generic CPU temp) in °C.
#[optimize(speed)]
#[must_use]
pub fn parse_hwinfo_sm2_cpu_temp(bytes: &[u8]) -> Option<f32> {
    if bytes.len() < HWINFO_HEADER_MIN_LEN {
        return None;
    }
    let magic = u32::from_le_bytes(bytes[0..4].try_into().ok()?);
    if magic != HWINFO_MAGIC {
        return None;
    }

    let reading_offset = u32::from_le_bytes(bytes[32..36].try_into().ok()?) as usize;
    let reading_size = u32::from_le_bytes(bytes[36..40].try_into().ok()?) as usize;
    let reading_count = u32::from_le_bytes(bytes[40..44].try_into().ok()?) as usize;

    // Minimum HWiNFO reading element holds header (12) + label_orig (128) + label_user (128) + unit (16) + value (8) = 292 bytes.
    if reading_size < 292 || reading_count == 0 || reading_count > 16_384 {
        return None;
    }

    let mut best: Option<(u8, f32)> = None;

    for i in 0..reading_count {
        let start = reading_offset.checked_add(i.checked_mul(reading_size)?)?;
        let end = start.checked_add(reading_size)?;
        let elem = bytes.get(start..end)?;

        let rtype = u32::from_le_bytes(elem[0..4].try_into().ok()?);
        if rtype != HWINFO_SENSOR_TYPE_TEMP {
            continue;
        }
        let label_orig = read_c_str(&elem[12..140]);
        let label_user = read_c_str(&elem[140..268]);
        let label = if !label_orig.is_empty() {
            label_orig
        } else {
            label_user
        };
        let value = f64::from_le_bytes(elem[284..292].try_into().ok()?);
        if !value.is_finite() || !(-20.0..=140.0).contains(&value) {
            continue;
        }

        let priority = cpu_temp_label_priority(&label);
        if priority > 0 {
            let temp_c = value as f32;
            match best {
                Some((best_p, _)) if best_p >= priority => {}
                _ => best = Some((priority, temp_c)),
            }
        }
    }

    best.map(|(_, t)| t)
}

fn read_c_str(slice: &[u8]) -> String {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

fn cpu_temp_label_priority(label: &str) -> u8 {
    let lower = label.to_ascii_lowercase();
    if lower.contains("gpu") || lower.contains("vrm") || lower.contains("pch") {
        return 0;
    }
    if lower == "cpu package" || lower.contains("cpu (tctl/tdie)") || lower.contains("tctl/tdie") {
        100
    } else if lower.contains("cpu package") {
        95
    } else if lower.contains("core max") || lower.contains("cpu die") {
        85
    } else if lower.contains("cpu") && !lower.contains("fan") && !lower.contains("distance") {
        60
    } else {
        0
    }
}

/// Orchestrates CPU temperature lookup across official and optional safe providers.
pub struct CpuTempChain {
    acpi_detector: StaticAcpiDetector,
    #[cfg(windows)]
    acpi_pdh: Option<(
        crate::pdh::PdhQuery,
        windows::Win32::System::Performance::PDH_HCOUNTER,
        bool, // true = High Precision Temperature (tenths of Kelvin)
    )>,
    pawnio_installed: bool,
}

impl Default for CpuTempChain {
    fn default() -> Self {
        Self::new()
    }
}

impl CpuTempChain {
    #[must_use]
    pub fn new() -> Self {
        #[cfg(windows)]
        let acpi_pdh = init_acpi_pdh();
        let pawnio_installed = detect_pawnio_installed();
        Self {
            acpi_detector: StaticAcpiDetector::new(),
            #[cfg(windows)]
            acpi_pdh,
            pawnio_installed,
        }
    }

    #[must_use]
    pub const fn is_pawnio_installed(&self) -> bool {
        self.pawnio_installed
    }

    #[must_use]
    pub fn is_hwinfo_active(&self) -> bool {
        read_hwinfo_shared_memory_temp().is_some()
    }

    /// Samples CPU temperature according to the user's provider preference.
    pub fn sample(
        &mut self,
        pref: CpuTempProviderPref,
        now_ms: u64,
    ) -> (Option<f32>, CpuTempSource) {
        match pref {
            CpuTempProviderPref::Auto => {
                if let Some(temp) = read_hwinfo_shared_memory_temp() {
                    return (Some(temp), CpuTempSource::HwInfoSharedMemory);
                }
                if self.pawnio_installed
                    && let Some(temp) = read_pawnio_cpu_temp()
                {
                    return (Some(temp), CpuTempSource::PawnIoMsr);
                }
                self.sample_official_acpi(now_ms)
            }
            CpuTempProviderPref::OfficialAcpiOnly => self.sample_official_acpi(now_ms),
            CpuTempProviderPref::HwInfoOnly => match read_hwinfo_shared_memory_temp() {
                Some(t) => (Some(t), CpuTempSource::HwInfoSharedMemory),
                None => (None, CpuTempSource::Unavailable),
            },
            CpuTempProviderPref::PawnIoOnly => {
                if self.pawnio_installed
                    && let Some(t) = read_pawnio_cpu_temp()
                {
                    (Some(t), CpuTempSource::PawnIoMsr)
                } else {
                    (None, CpuTempSource::Unavailable)
                }
            }
        }
    }

    fn sample_official_acpi(&mut self, now_ms: u64) -> (Option<f32>, CpuTempSource) {
        #[cfg(windows)]
        {
            let Some((ref query, counter, high_precision)) = self.acpi_pdh else {
                return (None, CpuTempSource::Unavailable);
            };
            if query.collect().is_err() {
                return (None, CpuTempSource::Unavailable);
            }
            let items = query.read_double_array(counter);
            let mut best_c: Option<f32> = None;
            for (_, raw_val) in items {
                let celsius = if high_precision {
                    (raw_val / 10.0) - 273.15
                } else {
                    raw_val - 273.15
                };
                if (0.0..=130.0).contains(&celsius) {
                    let c = celsius as f32;
                    best_c = Some(best_c.map_or(c, |prev| prev.max(c)));
                }
            }
            match best_c {
                Some(c) => {
                    let src = self.acpi_detector.observe(c, now_ms);
                    (Some(c), src)
                }
                None => (None, CpuTempSource::Unavailable),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = now_ms;
            (None, CpuTempSource::Unavailable)
        }
    }
}

#[cfg(windows)]
fn init_acpi_pdh() -> Option<(
    crate::pdh::PdhQuery,
    windows::Win32::System::Performance::PDH_HCOUNTER,
    bool,
)> {
    let query = crate::pdh::PdhQuery::open().ok()?;
    if let Ok(counter) =
        query.add_english_counter(r"\Thermal Zone Information(*)\High Precision Temperature")
    {
        let _ = query.collect();
        return Some((query, counter, true));
    }
    if let Ok(counter) = query.add_english_counter(r"\Thermal Zone Information(*)\Temperature") {
        let _ = query.collect();
        return Some((query, counter, false));
    }
    None
}

#[cfg(windows)]
fn read_hwinfo_shared_memory_temp() -> Option<f32> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt as _;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Memory::{
        FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile,
    };
    use windows::Win32::System::Threading::{
        OpenMutexW, ReleaseMutex, SYNCHRONIZATION_ACCESS_RIGHTS, WaitForSingleObject,
    };
    use windows_core::PCWSTR;

    struct HandleGuard(HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            // SAFETY: Handle exclusively owned by this guard.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    struct ViewGuard(MEMORY_MAPPED_VIEW_ADDRESS);
    impl Drop for ViewGuard {
        fn drop(&mut self) {
            // SAFETY: View address returned by `MapViewOfFile` and unmapped once.
            unsafe {
                let _ = UnmapViewOfFile(self.0);
            }
        }
    }

    let wide = |s: &str| -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };
    let mem_name = wide(r"Global\HWiNFO_SENS_SM2");
    // SAFETY: NUL-terminated UTF-16 name; read-only access.
    let mapping =
        unsafe { OpenFileMappingW(FILE_MAP_READ.0, false, PCWSTR::from_raw(mem_name.as_ptr())) }
            .ok()?;
    let _mapping_guard = HandleGuard(mapping);

    // Optional synchronization mutex (if present, wait briefly to avoid torn read).
    let mutex_name = wide(r"Global\HWiNFO_SM2_MUTEX");
    const SYNCHRONIZE: u32 = 0x0010_0000;
    // SAFETY: Opening read/sync mutex if HWiNFO created it.
    let mutex_handle = unsafe {
        OpenMutexW(
            SYNCHRONIZATION_ACCESS_RIGHTS(SYNCHRONIZE),
            false,
            PCWSTR::from_raw(mutex_name.as_ptr()),
        )
    }
    .ok();
    let _mutex_guard = mutex_handle.map(HandleGuard);
    if let Some(m) = mutex_handle {
        // SAFETY: Valid mutex handle; short 50ms timeout prevents blocking UI/telemetry.
        let _ = unsafe { WaitForSingleObject(m, 50) };
    }

    // Map header first to learn exact total size.
    // SAFETY: Valid read-only mapping handle.
    let header_view = unsafe { MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, HWINFO_HEADER_MIN_LEN) };
    if header_view.Value.is_null() {
        if let Some(m) = mutex_handle {
            // SAFETY: Releasing acquired mutex before returning.
            let _ = unsafe { ReleaseMutex(m) };
        }
        return None;
    }
    // SAFETY: `header_view` maps `HWINFO_HEADER_MIN_LEN` readable bytes.
    let total_size = unsafe {
        let hdr = std::slice::from_raw_parts(header_view.Value.cast::<u8>(), HWINFO_HEADER_MIN_LEN);
        let magic = u32::from_le_bytes(hdr[0..4].try_into().ok()?);
        if magic != HWINFO_MAGIC {
            0
        } else {
            let off = u32::from_le_bytes(hdr[32..36].try_into().ok()?) as usize;
            let sz = u32::from_le_bytes(hdr[36..40].try_into().ok()?) as usize;
            let cnt = u32::from_le_bytes(hdr[40..44].try_into().ok()?) as usize;
            off.saturating_add(sz.saturating_mul(cnt))
                .min(16 * 1024 * 1024)
        }
    };
    drop(ViewGuard(header_view));

    let result = if total_size >= HWINFO_HEADER_MIN_LEN {
        // SAFETY: Mapping computed section bounds from valid read-only mapping.
        let full_view = unsafe { MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, total_size) };
        if full_view.Value.is_null() {
            None
        } else {
            let _full_guard = ViewGuard(full_view);
            // SAFETY: `full_view` maps `total_size` readable bytes.
            let slice =
                unsafe { std::slice::from_raw_parts(full_view.Value.cast::<u8>(), total_size) };
            parse_hwinfo_sm2_cpu_temp(slice)
        }
    } else {
        None
    };

    if let Some(m) = mutex_handle {
        // SAFETY: Releasing mutex after finishing read.
        let _ = unsafe { ReleaseMutex(m) };
    }
    result
}

#[cfg(not(windows))]
fn read_hwinfo_shared_memory_temp() -> Option<f32> {
    None
}

#[cfg(windows)]
fn detect_pawnio_installed() -> bool {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Services\PawnIO")
        .is_ok()
    {
        return true;
    }
    let candidates = [
        r"C:\Program Files\PawnIO\PawnIOLib.dll",
        r"C:\Windows\System32\PawnIOLib.dll",
    ];
    candidates.iter().any(|p| std::path::Path::new(p).exists())
}

#[cfg(not(windows))]
fn detect_pawnio_installed() -> bool {
    false
}

/// Optional PawnIO MSR reader hook.
///
/// PawnIO requires the user-installed signed driver (`winget install namazso.PawnIO`) and
/// signed Pawn bytecode module (`IntelMSR.bin` / `AMDFamily17.bin`) placed under PawnIO's
/// module directory; when absent or unprivileged, safely returns `None` without error spam.
#[cfg(windows)]
fn read_pawnio_cpu_temp() -> Option<f32> {
    // Probe `PawnIOLib.dll` dynamically; Wisp intentionally never bundles kernel drivers
    // or unsigned bytecode blobs, staying 100% compliant with Windows Defender / HVCI.
    let lib_paths = [r"C:\Program Files\PawnIO\PawnIOLib.dll", "PawnIOLib.dll"];
    let _lib = lib_paths
        .iter()
        .find_map(|&p| unsafe { libloading::Library::new(p) }.ok())?;
    // Full MSR module loading requires a signed external module + elevated token;
    // when available in a future PawnIO module integration, execute `ioctl_read_msr`.
    None
}

#[cfg(not(windows))]
fn read_pawnio_cpu_temp() -> Option<f32> {
    None
}
