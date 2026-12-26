//! Safe RAII wrapper around Microsoft Performance Data Helper (PDH) queries.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt as _;

use windows::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE,
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW,
};
use windows_core::PCWSTR;

use crate::SensorError;

const ERROR_SUCCESS_U32: u32 = 0;

/// Owning RAII handle for a Win32 PDH query (`PdhCloseQuery` on drop).
pub struct PdhQuery {
    handle: PDH_HQUERY,
}

impl PdhQuery {
    /// Opens a real-time PDH query handle.
    pub fn open() -> Result<Self, SensorError> {
        let mut handle = PDH_HQUERY::default();
        // SAFETY: Passing NULL datasource opens a real-time query; `handle` is a valid out-ptr.
        let status = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut handle) };
        if status != ERROR_SUCCESS_U32 {
            return Err(SensorError::Pdh(status));
        }
        Ok(Self { handle })
    }

    /// Adds a locale-independent English counter path to this query.
    pub fn add_english_counter(&self, path: &str) -> Result<PDH_HCOUNTER, SensorError> {
        let wide: Vec<u16> = OsStr::new(path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut counter = PDH_HCOUNTER::default();
        // SAFETY: `self.handle` is valid and `wide` is NUL-terminated UTF-16.
        let status = unsafe {
            PdhAddEnglishCounterW(
                self.handle,
                PCWSTR::from_raw(wide.as_ptr()),
                0,
                &mut counter,
            )
        };
        if status != ERROR_SUCCESS_U32 {
            return Err(SensorError::Pdh(status));
        }
        Ok(counter)
    }

    /// Collects the latest raw sample for all counters in this query.
    pub fn collect(&self) -> Result<(), SensorError> {
        // SAFETY: `self.handle` is a live PDH query owned by `self`.
        let status = unsafe { PdhCollectQueryData(self.handle) };
        if status != ERROR_SUCCESS_U32 {
            return Err(SensorError::Pdh(status));
        }
        Ok(())
    }

    /// Reads a single scalar double counter value.
    #[must_use]
    pub fn read_double(&self, counter: PDH_HCOUNTER) -> Option<f64> {
        let mut value = PDH_FMT_COUNTERVALUE::default();
        // SAFETY: `counter` belongs to `self.handle`; `value` is a valid out-pointer.
        let status = unsafe {
            PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut value)
        };
        if status != ERROR_SUCCESS_U32 {
            return None;
        }
        if value.CStatus != PDH_CSTATUS_VALID_DATA && value.CStatus != PDH_CSTATUS_NEW_DATA {
            return None;
        }
        // SAFETY: `PDH_FMT_DOUBLE` populates `Anonymous.doubleValue`.
        let v = unsafe { value.Anonymous.doubleValue };
        v.is_finite().then_some(v)
    }

    /// Reads all wildcard instances of a counter as `(instance_name, value)` pairs.
    #[must_use]
    pub fn read_double_array(&self, counter: PDH_HCOUNTER) -> Vec<(String, f64)> {
        let mut buf_size: u32 = 0;
        let mut item_count: u32 = 0;

        // SAFETY: First call queries required buffer byte size with NULL buffer.
        let status = unsafe {
            PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut buf_size,
                &mut item_count,
                None,
            )
        };
        if status != PDH_MORE_DATA || buf_size == 0 {
            return Vec::new();
        }

        // Allocate properly aligned storage for `PDH_FMT_COUNTERVALUE_ITEM_W` plus trailing strings.
        let align = std::mem::align_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let units = (buf_size as usize).div_ceil(align);
        let mut raw_buf: Vec<u64> = vec![0; units.max(1)];
        let ptr = raw_buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let mut actual_size = (raw_buf.len() * std::mem::size_of::<u64>()) as u32;

        // SAFETY: `ptr` points to a zeroed buffer of at least `actual_size` bytes aligned >= 8.
        let status2 = unsafe {
            PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut actual_size,
                &mut item_count,
                Some(ptr),
            )
        };
        if status2 != ERROR_SUCCESS_U32 {
            return Vec::new();
        }

        let count = item_count as usize;
        let mut out = Vec::with_capacity(count);
        for idx in 0..count {
            // SAFETY: `PdhGetFormattedCounterArrayW` populated `item_count` contiguous structs.
            let item = unsafe { &*ptr.add(idx) };
            let cstatus = item.FmtValue.CStatus;
            if cstatus != PDH_CSTATUS_VALID_DATA && cstatus != PDH_CSTATUS_NEW_DATA {
                continue;
            }
            // SAFETY: `szName` is a valid NUL-terminated UTF-16 string inside `raw_buf`.
            let name = unsafe { item.szName.to_string() }.unwrap_or_default();
            // SAFETY: `PDH_FMT_DOUBLE` populates `Anonymous.doubleValue`.
            let val = unsafe { item.FmtValue.Anonymous.doubleValue };
            if val.is_finite() {
                out.push((name, val));
            }
        }
        out
    }
}

impl Drop for PdhQuery {
    fn drop(&mut self) {
        // SAFETY: Closing our exclusively owned PDH query handle exactly once.
        unsafe {
            let _ = PdhCloseQuery(self.handle);
        }
    }
}
