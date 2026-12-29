//! C ABI used by the remaining C++ code. Keep in sync with the declarations in
//! `src/Server/RustCore.h`.

use std::ffi::c_void;
use std::path::PathBuf;

use crate::braille::{self, Notation};
use crate::candidate_usage::CandidateUsage;
use crate::icu::Timestamp;
use crate::macros::Macro;
use crate::numbers;

/// Borrowed UTF-8 text.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Utf8Slice {
    data: *const u8,
    length: usize,
}

impl Utf8Slice {
    fn new(text: &str) -> Self {
        Self {
            data: text.as_ptr(),
            length: text.len(),
        }
    }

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

/// A C++ callback for results.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct TextReceiver {
    receive: unsafe extern "C" fn(context: *mut c_void, text: Utf8Slice),
    context: *mut c_void,
}

impl TextReceiver {
    /// The receiver gets text that is only valid during the call.
    fn send(self, text: &str) {
        // SAFETY: The fields are private and never set in Rust, so every
        // receiver comes from a caller of an exported function, which requires
        // that `receive` accepts `context` and does not unwind. `text` outlives
        // the call.
        unsafe { (self.receive)(self.context, Utf8Slice::new(text)) };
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

/// Sends each candidate in order.
///
/// # Safety
/// `number` must be a valid slice. `receiver.receive` must be safe to call with
/// `receiver.context` and must not unwind.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_number_candidates(number: Utf8Slice, receiver: TextReceiver) {
    // SAFETY: Guaranteed by the caller.
    if let Some(number) = unsafe { number.as_str() } {
        for candidate in numbers::candidates(number) {
            receiver.send(&candidate);
        }
    }
}

/// Sends the expansion and returns true if `text` is a macro.
///
/// # Safety
/// `text` must be a valid slice. `receiver.receive` must be safe to call with
/// `receiver.context` and must not unwind.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_expand_macro(text: Utf8Slice, receiver: TextReceiver) -> bool {
    // SAFETY: Guaranteed by the caller.
    let Some(parsed) = unsafe { text.as_str() }.and_then(Macro::parse) else {
        return false;
    };
    receiver.send(&parsed.expand(Timestamp::now()));
    true
}

/// Sends the Braille for Bopomofo text.
///
/// # Safety
/// `text` must be a valid slice. `receiver.receive` must be safe to call with
/// `receiver.context` and must not unwind.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_bopomofo_to_braille(
    text: Utf8Slice,
    ascii: bool,
    receiver: TextReceiver,
) {
    let notation = if ascii {
        Notation::Ascii
    } else {
        Notation::Unicode
    };
    // SAFETY: Guaranteed by the caller.
    if let Some(text) = unsafe { text.as_str() } {
        receiver.send(&braille::encode(text, notation));
    }
}
