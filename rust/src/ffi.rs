//! C ABI used by the remaining C++ code. Keep in sync with the declarations in
//! `src/Server/CandidateUsage.cpp`.

use std::path::PathBuf;

use crate::candidate_usage::CandidateUsage;

/// Borrowed UTF-8 text owned by the caller.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Utf8Slice {
    data: *const u8,
    length: usize,
}

impl Utf8Slice {
    /// Returns `None` if the text is not valid UTF-8.
    ///
    /// # Safety
    /// `data` must point to `length` readable bytes that outlive `'a`.
    unsafe fn as_str<'a>(self) -> Option<&'a str> {
        if self.length == 0 {
            return Some("");
        }
        // SAFETY: Guaranteed by the caller.
        let bytes = unsafe { std::slice::from_raw_parts(self.data, self.length) };
        std::str::from_utf8(bytes).ok()
    }
}

/// An empty path keeps the counts in memory only.
///
/// # Safety
/// `path` must be a valid slice. Release the result with
/// `mcb_candidate_usage_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_candidate_usage_new(path: Utf8Slice) -> *mut CandidateUsage {
    // SAFETY: Guaranteed by the caller.
    let usage = match unsafe { path.as_str() } {
        Some(path) if !path.is_empty() => CandidateUsage::open(PathBuf::from(path)),
        _ => CandidateUsage::default(),
    };
    Box::into_raw(Box::new(usage))
}

/// # Safety
/// `usage` must come from `mcb_candidate_usage_new` and must not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_candidate_usage_free(usage: *mut CandidateUsage) {
    if !usage.is_null() {
        // SAFETY: Guaranteed by the caller.
        drop(unsafe { Box::from_raw(usage) });
    }
}

/// Returns false if the counts could not be saved.
///
/// # Safety
/// `usage` must be a live handle without concurrent access, and both slices
/// must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_candidate_usage_record(
    usage: *mut CandidateUsage,
    reading: Utf8Slice,
    value: Utf8Slice,
) -> bool {
    // SAFETY: Guaranteed by the caller.
    let (usage, reading, value) = unsafe { (&mut *usage, reading.as_str(), value.as_str()) };
    match (reading, value) {
        (Some(reading), Some(value)) => usage.record(reading, value).is_ok(),
        _ => true,
    }
}

/// # Safety
/// `usage` must be a live handle without concurrent writes, and both slices
/// must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_candidate_usage_weight(
    usage: *const CandidateUsage,
    reading: Utf8Slice,
    value: Utf8Slice,
) -> usize {
    // SAFETY: Guaranteed by the caller.
    let (usage, reading, value) = unsafe { (&*usage, reading.as_str(), value.as_str()) };
    match (reading, value) {
        (Some(reading), Some(value)) => usage.weight(reading, value),
        _ => 0,
    }
}
