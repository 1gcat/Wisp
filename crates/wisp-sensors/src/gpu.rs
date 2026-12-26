//! Official-first Windows GPU telemetry engine:
//! - Hardware adapter discovery via Microsoft DXGI (`CreateDXGIFactory1` / `EnumAdapters1`)
//! - NVIDIA user-mode official driver telemetry via dynamic `nvml.dll` (`libloading`)
//! - Vendor-agnostic GPU temperature via Microsoft WDDM `D3DKMTQueryAdapterInfo(KMTQAITYPE_ADAPTERPERFDATA)`
//! - Vendor-agnostic GPU utilization via Microsoft PDH `\GPU Engine(*)\Utilization Percentage`

use std::collections::HashMap;

use tracing::debug;
use wisp_core::model::{GpuMetrics, GpuTelemetrySource, GpuVendor};

/// Classifies whether an enumerated DXGI adapter is a software/virtual display adapter.
#[must_use]
pub fn is_virtual_display_adapter(
    name: &str,
    vendor_id: u32,
    dedicated_vram_bytes: usize,
    is_software_flag: bool,
) -> bool {
    if is_software_flag || vendor_id == 0x1414 {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    if lower.contains("virtual display")
        || lower.contains("microsoft basic")
        || lower.contains("indirect display")
        || lower.contains("gameviewer")
        || lower.contains("parsec virtual")
        || lower.contains("citrix")
    {
        return true;
    }
    vendor_id == 0 && dedicated_vram_bytes == 0
}

/// Parses a Windows PDH `\GPU Engine(*)\Utilization Percentage` instance string into
/// `((luid_high, luid_low), engine_type)`.
///
/// Example: `pid_9940_luid_0x00000000_0x00012A4C_phys_0_eng_0_engtype_3D`
#[must_use]
pub fn parse_pdh_gpu_luid_and_engine(instance: &str) -> Option<((i32, u32), &str)> {
    let after_luid = instance.split("luid_0x").nth(1)?;
    let mut parts = after_luid.split('_');
    let high_hex = parts.next()?;
    let low_hex = parts.next()?.strip_prefix("0x")?;
    let high = u32::from_str_radix(high_hex, 16).ok()? as i32;
    let low = u32::from_str_radix(low_hex, 16).ok()?;
    let eng_type = instance.split("engtype_").nth(1).unwrap_or("3D");
    Some(((high, low), eng_type))
}

/// Aggregates PDH GPU Engine utilization matching Windows Task Manager's per-adapter formula:
/// sum per `(adapter_luid, engine_type)` across processes, then take the maximum engine usage.
#[optimize(speed)]
#[must_use]
pub fn aggregate_pdh_gpu_engine_usage<'a, I>(samples: I) -> HashMap<(i32, u32), f32>
where
    I: IntoIterator<Item = (&'a str, f64)>,
{
    let mut per_engine: HashMap<((i32, u32), &'a str), f64> = HashMap::new();
    for (instance, value) in samples {
        if !value.is_finite() || value < 0.0 {
            continue;
        }
        if let Some((luid, eng)) = parse_pdh_gpu_luid_and_engine(instance) {
            *per_engine.entry((luid, eng)).or_insert(0.0) += value;
        }
    }

    let mut per_luid: HashMap<(i32, u32), f32> = HashMap::new();
    for ((luid, _eng), sum) in per_engine {
        let clamped = (sum as f32).clamp(0.0, 100.0);
        per_luid
            .entry(luid)
            .and_modify(|cur| *cur = cur.max(clamped))
            .or_insert(clamped);
    }
    per_luid
}

#[derive(Debug, Clone)]
struct DiscoveredAdapter {
    id: String,
    luid: (i32, u32),
    name: String,
    vendor: GpuVendor,
    vram_total_mb: Option<u64>,
    is_virtual: bool,
}

/// Live GPU telemetry collector combining DXGI, NVML, WDDM D3DKMT, and PDH GPU Engine counters.
pub struct GpuTelemetryEngine {
    adapters: Vec<DiscoveredAdapter>,
    #[cfg(windows)]
    nvml: Option<nvml::NvmlClient>,
    #[cfg(windows)]
    d3dkmt: Option<d3dkmt::D3dkmtClient>,
    #[cfg(windows)]
    pdh_gpu: Option<(
        crate::pdh::PdhQuery,
        windows::Win32::System::Performance::PDH_HCOUNTER,
    )>,
}

impl Default for GpuTelemetryEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl GpuTelemetryEngine {
    #[must_use]
    pub fn new() -> Self {
        let adapters = enumerate_dxgi_adapters();
        #[cfg(windows)]
        let nvml = nvml::NvmlClient::load();
        #[cfg(windows)]
        let d3dkmt = d3dkmt::D3dkmtClient::load();
        #[cfg(windows)]
        let pdh_gpu = init_pdh_gpu_engine();

        debug!(
            adapter_count = adapters.len(),
            "initialized Wisp GPU telemetry engine"
        );
        Self {
            adapters,
            #[cfg(windows)]
            nvml,
            #[cfg(windows)]
            d3dkmt,
            #[cfg(windows)]
            pdh_gpu,
        }
    }

    /// Samples all discovered GPUs using the highest-fidelity official source per adapter.
    pub fn sample(&mut self) -> Vec<GpuMetrics> {
        #[cfg(windows)]
        let pdh_usage = self.sample_pdh_usage();
        #[cfg(not(windows))]
        let pdh_usage: HashMap<(i32, u32), f32> = HashMap::new();

        #[cfg(windows)]
        let d3dkmt_temps = self
            .d3dkmt
            .as_ref()
            .map(d3dkmt::D3dkmtClient::query_temperatures)
            .unwrap_or_default();
        #[cfg(not(windows))]
        let d3dkmt_temps: HashMap<(i32, u32), f32> = HashMap::new();

        #[cfg(windows)]
        let nvml_devices = self
            .nvml
            .as_ref()
            .map(nvml::NvmlClient::sample_all)
            .unwrap_or_default();

        let mut nvidia_cursor = 0_usize;
        let mut results = Vec::with_capacity(self.adapters.len());

        // Match NVML devices to non-virtual NVIDIA DXGI adapters without duplicating a single
        // physical NVIDIA GPU when an Indirect Display Driver (e.g. GameViewer) mirrors a
        // secondary DXGI LUID.
        #[cfg(windows)]
        let mut nvml_seen_names: HashMap<String, usize> = HashMap::new();

        for adapter in &self.adapters {
            #[cfg(windows)]
            if adapter.vendor == GpuVendor::Nvidia
                && !adapter.is_virtual
                && !nvml_devices.is_empty()
            {
                let key = adapter.name.to_ascii_lowercase();
                let available_with_name = nvml_devices
                    .iter()
                    .filter(|d| d.name.eq_ignore_ascii_case(&adapter.name))
                    .count()
                    .max(1);
                let seen = nvml_seen_names.entry(key).or_insert(0);
                if *seen >= available_with_name {
                    continue;
                }
                *seen += 1;
            }

            let mut usage_percent = pdh_usage.get(&adapter.luid).copied();
            let mut temperature_c = d3dkmt_temps.get(&adapter.luid).copied();
            let mut vram_used_mb = None;
            let mut vram_total_mb = adapter.vram_total_mb;
            let mut source = if temperature_c.is_some() {
                GpuTelemetrySource::D3dkmtAndPdh
            } else if usage_percent.is_some() {
                GpuTelemetrySource::PdhOnly
            } else {
                GpuTelemetrySource::Unavailable
            };

            #[cfg(windows)]
            if adapter.vendor == GpuVendor::Nvidia && !adapter.is_virtual {
                let matched = nvml_devices
                    .iter()
                    .find(|d| d.name.eq_ignore_ascii_case(&adapter.name))
                    .or_else(|| nvml_devices.get(nvidia_cursor));
                if let Some(nv) = matched {
                    nvidia_cursor += 1;
                    if nv.temperature_c.is_some() {
                        temperature_c = nv.temperature_c;
                    }
                    if nv.usage_percent.is_some() {
                        usage_percent = nv.usage_percent;
                    }
                    if nv.vram_used_mb.is_some() {
                        vram_used_mb = nv.vram_used_mb;
                    }
                    if nv.vram_total_mb.is_some() {
                        vram_total_mb = nv.vram_total_mb;
                    }
                    source = GpuTelemetrySource::Nvml;
                }
            }

            results.push(GpuMetrics {
                id: adapter.id.clone(),
                name: adapter.name.clone(),
                vendor: adapter.vendor,
                usage_percent,
                temperature_c,
                vram_used_mb,
                vram_total_mb,
                source,
                is_virtual: adapter.is_virtual,
            });
        }

        // If DXGI returned nothing (e.g. headless) but NVML found an NVIDIA GPU, expose it.
        #[cfg(windows)]
        if results.is_empty() {
            for (idx, nv) in nvml_devices.into_iter().enumerate() {
                results.push(GpuMetrics {
                    id: format!("nvml-{idx}"),
                    name: nv.name,
                    vendor: GpuVendor::Nvidia,
                    usage_percent: nv.usage_percent,
                    temperature_c: nv.temperature_c,
                    vram_used_mb: nv.vram_used_mb,
                    vram_total_mb: nv.vram_total_mb,
                    source: GpuTelemetrySource::Nvml,
                    is_virtual: false,
                });
            }
        }

        results
    }

    #[cfg(windows)]
    fn sample_pdh_usage(&self) -> HashMap<(i32, u32), f32> {
        let Some((ref query, counter)) = self.pdh_gpu else {
            return HashMap::new();
        };
        if query.collect().is_err() {
            return HashMap::new();
        }
        let raw = query.read_double_array(counter);
        aggregate_pdh_gpu_engine_usage(raw.iter().map(|(k, v)| (k.as_str(), *v)))
    }
}

#[cfg(windows)]
fn init_pdh_gpu_engine() -> Option<(
    crate::pdh::PdhQuery,
    windows::Win32::System::Performance::PDH_HCOUNTER,
)> {
    let query = crate::pdh::PdhQuery::open().ok()?;
    let counter = query
        .add_english_counter(r"\GPU Engine(*)\Utilization Percentage")
        .ok()?;
    let _ = query.collect();
    Some((query, counter))
}

#[cfg(windows)]
fn enumerate_dxgi_adapters() -> Vec<DiscoveredAdapter> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1,
    };

    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let mut index = 0_u32;
    loop {
        // SAFETY: Valid COM factory pointer; breaks cleanly on `DXGI_ERROR_NOT_FOUND`.
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else {
            break;
        };
        index += 1;

        // SAFETY: Valid COM `IDXGIAdapter1` pointer.
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };

        let nul_pos = desc
            .Description
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..nul_pos])
            .trim()
            .to_string();
        let luid = (desc.AdapterLuid.HighPart, desc.AdapterLuid.LowPart);
        let is_software = (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0;
        let is_virtual = is_virtual_display_adapter(
            &name,
            desc.VendorId,
            desc.DedicatedVideoMemory,
            is_software,
        );
        let vram_total_mb = (desc.DedicatedVideoMemory > 0)
            .then_some((desc.DedicatedVideoMemory as u64) / (1024 * 1024));

        out.push(DiscoveredAdapter {
            id: format!("luid-{:08x}-{:08x}", luid.0 as u32, luid.1),
            luid,
            name,
            vendor: GpuVendor::from_pci_vendor_id(desc.VendorId),
            vram_total_mb,
            is_virtual,
        });
    }
    out
}

#[cfg(not(windows))]
fn enumerate_dxgi_adapters() -> Vec<DiscoveredAdapter> {
    Vec::new()
}

/// Official NVIDIA user-mode management library (`nvml.dll`) dynamic wrapper.
#[cfg(windows)]
mod nvml {
    use std::ffi::{CStr, c_char, c_uint, c_ulonglong, c_void};

    use libloading::Library;
    use tracing::debug;

    const NVML_SUCCESS: c_uint = 0;
    const NVML_TEMPERATURE_GPU: c_uint = 0;

    #[repr(C)]
    #[derive(Default)]
    struct NvmlUtilization {
        gpu: c_uint,
        memory: c_uint,
    }

    #[repr(C)]
    #[derive(Default)]
    struct NvmlMemory {
        total: c_ulonglong,
        free: c_ulonglong,
        used: c_ulonglong,
    }

    #[derive(Debug, Clone)]
    pub struct NvmlDeviceSample {
        pub name: String,
        pub temperature_c: Option<f32>,
        pub usage_percent: Option<f32>,
        pub vram_used_mb: Option<u64>,
        pub vram_total_mb: Option<u64>,
    }

    type FnInit = unsafe extern "C" fn() -> c_uint;
    type FnShutdown = unsafe extern "C" fn() -> c_uint;
    type FnGetCount = unsafe extern "C" fn(*mut c_uint) -> c_uint;
    type FnGetHandle = unsafe extern "C" fn(c_uint, *mut *mut c_void) -> c_uint;
    type FnGetName = unsafe extern "C" fn(*mut c_void, *mut c_char, c_uint) -> c_uint;
    type FnGetTemp = unsafe extern "C" fn(*mut c_void, c_uint, *mut c_uint) -> c_uint;
    type FnGetUtil = unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> c_uint;
    type FnGetMem = unsafe extern "C" fn(*mut c_void, *mut NvmlMemory) -> c_uint;

    pub struct NvmlClient {
        _lib: Library,
        shutdown: FnShutdown,
        get_count: FnGetCount,
        get_handle: FnGetHandle,
        get_name: FnGetName,
        get_temp: FnGetTemp,
        get_util: FnGetUtil,
        get_mem: FnGetMem,
    }

    impl NvmlClient {
        pub fn load() -> Option<Self> {
            let candidates = [
                "nvml.dll",
                r"C:\Windows\System32\nvml.dll",
                r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll",
            ];
            let lib = candidates
                .iter()
                .find_map(|&p| unsafe { Library::new(p) }.ok())?;

            // SAFETY: Loading standard documented C ABI exports from NVIDIA's `nvml.dll`.
            let (init, shutdown, get_count, get_handle, get_name, get_temp, get_util, get_mem) = unsafe {
                (
                    *lib.get::<FnInit>(b"nvmlInit_v2\0").ok()?,
                    *lib.get::<FnShutdown>(b"nvmlShutdown\0").ok()?,
                    *lib.get::<FnGetCount>(b"nvmlDeviceGetCount_v2\0").ok()?,
                    *lib.get::<FnGetHandle>(b"nvmlDeviceGetHandleByIndex_v2\0")
                        .ok()?,
                    *lib.get::<FnGetName>(b"nvmlDeviceGetName\0").ok()?,
                    *lib.get::<FnGetTemp>(b"nvmlDeviceGetTemperature\0").ok()?,
                    *lib.get::<FnGetUtil>(b"nvmlDeviceGetUtilizationRates\0")
                        .ok()?,
                    *lib.get::<FnGetMem>(b"nvmlDeviceGetMemoryInfo\0").ok()?,
                )
            };

            // SAFETY: Calling `nvmlInit_v2` once on newly loaded library.
            if unsafe { init() } != NVML_SUCCESS {
                return None;
            }
            debug!("loaded official NVIDIA NVML user-mode driver DLL");
            Some(Self {
                _lib: lib,
                shutdown,
                get_count,
                get_handle,
                get_name,
                get_temp,
                get_util,
                get_mem,
            })
        }

        pub fn sample_all(&self) -> Vec<NvmlDeviceSample> {
            let mut count: c_uint = 0;
            // SAFETY: NVML is initialized and `_lib` stays alive for `&self`.
            if unsafe { (self.get_count)(&mut count) } != NVML_SUCCESS {
                return Vec::new();
            }

            let mut out = Vec::with_capacity(count as usize);
            for i in 0..count {
                let mut handle: *mut c_void = std::ptr::null_mut();
                // SAFETY: Valid NVML device index `< count`.
                if unsafe { (self.get_handle)(i, &mut handle) } != NVML_SUCCESS || handle.is_null()
                {
                    continue;
                }

                let mut name_buf = [0_i8; 128];
                // SAFETY: `name_buf` is 128 bytes writable.
                let name = if unsafe {
                    (self.get_name)(handle, name_buf.as_mut_ptr(), name_buf.len() as c_uint)
                } == NVML_SUCCESS
                {
                    name_buf[name_buf.len() - 1] = 0;
                    // SAFETY: Buffer is guaranteed NUL-terminated.
                    unsafe { CStr::from_ptr(name_buf.as_ptr()) }
                        .to_string_lossy()
                        .trim()
                        .to_string()
                } else {
                    format!("NVIDIA GPU {i}")
                };

                let mut temp: c_uint = 0;
                // SAFETY: Valid device handle and out-ptr.
                let temperature_c =
                    (unsafe { (self.get_temp)(handle, NVML_TEMPERATURE_GPU, &mut temp) }
                        == NVML_SUCCESS)
                        .then_some(temp as f32);

                let mut util = NvmlUtilization::default();
                // SAFETY: Valid device handle and out-ptr.
                let usage_percent = (unsafe { (self.get_util)(handle, &mut util) } == NVML_SUCCESS)
                    .then_some((util.gpu as f32).clamp(0.0, 100.0));

                let mut mem = NvmlMemory::default();
                // SAFETY: Valid device handle and out-ptr.
                let (vram_used_mb, vram_total_mb) =
                    if unsafe { (self.get_mem)(handle, &mut mem) } == NVML_SUCCESS {
                        (
                            Some(mem.used / (1024 * 1024)),
                            Some(mem.total / (1024 * 1024)),
                        )
                    } else {
                        (None, None)
                    };

                out.push(NvmlDeviceSample {
                    name,
                    temperature_c,
                    usage_percent,
                    vram_used_mb,
                    vram_total_mb,
                });
            }
            out
        }
    }

    impl Drop for NvmlClient {
        fn drop(&mut self) {
            // SAFETY: Matching `nvmlInit_v2` call before `_lib` unloads.
            unsafe {
                let _ = (self.shutdown)();
            }
        }
    }
}

/// Official Microsoft WDDM `D3DKMT` adapter performance telemetry (`gdi32.dll`),
/// matching how Windows 10/11 Task Manager reads discrete GPU temperatures vendor-agnostically.
#[cfg(windows)]
mod d3dkmt {
    use std::collections::HashMap;
    use std::ffi::c_void;

    use libloading::Library;
    use tracing::debug;

    const STATUS_SUCCESS: i32 = 0;
    const KMTQAITYPE_ADAPTERPERFDATA: u32 = 62;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Luid {
        low_part: u32,
        high_part: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct D3dkmtAdapterInfo {
        h_adapter: u32,
        adapter_luid: Luid,
        num_of_sources: u32,
        present_move_regions_preferred: i32,
    }

    #[repr(C)]
    struct D3dkmtEnumAdapters2 {
        num_adapters: u32,
        p_adapters: *mut D3dkmtAdapterInfo,
    }

    #[repr(C)]
    struct D3dkmtQueryAdapterInfo {
        h_adapter: u32,
        query_type: u32,
        p_private_driver_data: *mut c_void,
        private_driver_data_size: u32,
    }

    #[repr(C)]
    struct D3dkmtCloseAdapter {
        h_adapter: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct D3dkmtAdapterPerfData {
        physical_adapter_index: u32,
        memory_frequency: u64,
        max_memory_frequency: u64,
        max_memory_frequency_oc: u64,
        memory_bandwidth: u64,
        pcie_bandwidth: u64,
        fan_rpm: u32,
        power: u32,
        temperature: u32, // Tenths of degree Celsius (e.g., 520 = 52.0 C)
        power_state_override: u8,
    }

    type FnEnumAdapters2 = unsafe extern "system" fn(*mut D3dkmtEnumAdapters2) -> i32;
    type FnQueryAdapterInfo = unsafe extern "system" fn(*mut D3dkmtQueryAdapterInfo) -> i32;
    type FnCloseAdapter = unsafe extern "system" fn(*const D3dkmtCloseAdapter) -> i32;

    pub struct D3dkmtClient {
        _lib: Library,
        enum_adapters2: FnEnumAdapters2,
        query_adapter_info: FnQueryAdapterInfo,
        close_adapter: FnCloseAdapter,
    }

    impl D3dkmtClient {
        pub fn load() -> Option<Self> {
            // SAFETY: `gdi32.dll` is a core Windows system DLL always present on desktop Windows.
            let lib = unsafe { Library::new("gdi32.dll") }.ok()?;
            // SAFETY: Loading documented WDDM kernel-mode thunk exports from `gdi32.dll`.
            let (enum_adapters2, query_adapter_info, close_adapter) = unsafe {
                (
                    *lib.get::<FnEnumAdapters2>(b"D3DKMTEnumAdapters2\0").ok()?,
                    *lib.get::<FnQueryAdapterInfo>(b"D3DKMTQueryAdapterInfo\0")
                        .ok()?,
                    *lib.get::<FnCloseAdapter>(b"D3DKMTCloseAdapter\0").ok()?,
                )
            };
            debug!("loaded Windows WDDM D3DKMT telemetry thunks from gdi32.dll");
            Some(Self {
                _lib: lib,
                enum_adapters2,
                query_adapter_info,
                close_adapter,
            })
        }

        pub fn query_temperatures(&self) -> HashMap<(i32, u32), f32> {
            let mut count_req = D3dkmtEnumAdapters2 {
                num_adapters: 0,
                p_adapters: std::ptr::null_mut(),
            };
            // SAFETY: Two-pass enumeration per Microsoft WDK `D3DKMTEnumAdapters2` docs.
            if unsafe { (self.enum_adapters2)(&mut count_req) } != STATUS_SUCCESS
                || count_req.num_adapters == 0
            {
                return HashMap::new();
            }

            let mut list = vec![D3dkmtAdapterInfo::default(); count_req.num_adapters as usize];
            let mut fill_req = D3dkmtEnumAdapters2 {
                num_adapters: list.len() as u32,
                p_adapters: list.as_mut_ptr(),
            };
            // SAFETY: `list` has room for `num_adapters` entries.
            if unsafe { (self.enum_adapters2)(&mut fill_req) } != STATUS_SUCCESS {
                return HashMap::new();
            }

            let mut temps = HashMap::new();
            for info in list.into_iter().take(fill_req.num_adapters as usize) {
                let mut perf = D3dkmtAdapterPerfData::default();
                let mut query = D3dkmtQueryAdapterInfo {
                    h_adapter: info.h_adapter,
                    query_type: KMTQAITYPE_ADAPTERPERFDATA,
                    p_private_driver_data: (&mut perf as *mut D3dkmtAdapterPerfData)
                        .cast::<c_void>(),
                    private_driver_data_size: std::mem::size_of::<D3dkmtAdapterPerfData>() as u32,
                };
                // SAFETY: Valid adapter handle and exact struct size for `KMTQAITYPE_ADAPTERPERFDATA`.
                if unsafe { (self.query_adapter_info)(&mut query) } == STATUS_SUCCESS
                    && perf.temperature > 0
                {
                    let c = perf.temperature as f32 / 10.0;
                    if (1.0..=135.0).contains(&c) {
                        temps.insert((info.adapter_luid.high_part, info.adapter_luid.low_part), c);
                    }
                }
                let close = D3dkmtCloseAdapter {
                    h_adapter: info.h_adapter,
                };
                // SAFETY: Closing each adapter handle returned by `D3DKMTEnumAdapters2`.
                unsafe {
                    let _ = (self.close_adapter)(&close);
                }
            }
            temps
        }
    }
}
