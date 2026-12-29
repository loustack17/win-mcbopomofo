//! C ABI used by the remaining C++ code. Keep in sync with the declarations in
//! `src/Server/RustCore.h`.

use std::ffi::c_void;
use std::path::{Path, PathBuf};

use crate::annotation::{Annotator, Database};
use crate::braille::{self, Notation};
use crate::candidate_usage::CandidateUsage;
use crate::dictionary::{Data, Dictionary};
use crate::icu::Timestamp;
use crate::macros::Macro;
use crate::numbers;
use crate::table::Source;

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

    /// # Safety
    /// `data` must point to `length` readable bytes that outlive `'a`, unless
    /// `length` is zero.
    unsafe fn as_bytes<'a>(self) -> &'a [u8] {
        if self.length == 0 {
            return &[];
        }
        // SAFETY: Guaranteed by the caller.
        unsafe { std::slice::from_raw_parts(self.data, self.length) }
    }

    /// Returns `None` if the text is not valid UTF-8.
    ///
    /// # Safety
    /// As for `as_bytes`.
    unsafe fn as_str<'a>(self) -> Option<&'a str> {
        // SAFETY: Guaranteed by the caller.
        std::str::from_utf8(unsafe { self.as_bytes() }).ok()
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
        // SAFETY: The fields are private. A receiver is either built by
        // `appending_to` or comes from a caller of an exported function, which
        // requires that `receive` accepts `context` and does not unwind. `text`
        // outlives the call.
        unsafe { (self.receive)(self.context, Utf8Slice::new(text)) };
    }

    /// The receiver must not be used after `output`.
    fn appending_to(output: &mut String) -> Self {
        unsafe extern "C" fn append(context: *mut c_void, text: Utf8Slice) {
            // SAFETY: `context` is the string below, which nothing else uses
            // during the call, and the sender passes a valid slice.
            let (output, text) = unsafe { (&mut *context.cast::<String>(), text.as_bytes()) };
            output.push_str(&String::from_utf8_lossy(text));
        }
        Self {
            receive: append,
            context: std::ptr::from_mut(output).cast(),
        }
    }
}

/// A C++ text conversion, which sends its result to `output`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct TextConverter {
    convert: unsafe extern "C" fn(context: *mut c_void, text: Utf8Slice, output: TextReceiver),
    context: *mut c_void,
}

/// A C++ callback for unigrams.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct UnigramReceiver {
    receive: unsafe extern "C" fn(
        context: *mut c_void,
        value: Utf8Slice,
        score: f64,
        raw_value: Utf8Slice,
    ),
    context: *mut c_void,
}

/// A C++ callback for associated phrases.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PhraseReceiver {
    receive: unsafe extern "C" fn(
        context: *mut c_void,
        value: Utf8Slice,
        readings: *const Utf8Slice,
        reading_count: usize,
    ),
    context: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AnnotationFlags {
    has_variant_selector: bool,
    has_pua: bool,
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

/// Release the result with `mcb_dictionary_free`.
///
/// A dictionary is not synchronized: functions taking `*mut Dictionary` need
/// exclusive access, and the others may only run concurrently with each other.
#[unsafe(no_mangle)]
pub extern "C" fn mcb_dictionary_new() -> *mut Dictionary {
    Box::into_raw(Box::default())
}

/// # Safety
/// `dictionary` must come from `mcb_dictionary_new` and must not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_free(dictionary: *mut Dictionary) {
    if !dictionary.is_null() {
        // SAFETY: Guaranteed by the caller.
        drop(unsafe { Box::from_raw(dictionary) });
    }
}

/// An empty path, like a file that cannot be read, unloads the data.
///
/// # Safety
/// `dictionary` must be a live handle without concurrent access, and `path` a
/// valid slice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_load_file(
    dictionary: *mut Dictionary,
    data: Data,
    path: Utf8Slice,
) {
    // SAFETY: Guaranteed by the caller.
    let (dictionary, path) = unsafe { (&mut *dictionary, path.as_str()) };
    dictionary.load(data, Source::File(Path::new(path.unwrap_or_default())));
}

/// Loads a copy of `text`.
///
/// # Safety
/// `dictionary` must be a live handle without concurrent access, and `text` a
/// valid slice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_load_data(
    dictionary: *mut Dictionary,
    data: Data,
    text: Utf8Slice,
) {
    // SAFETY: Guaranteed by the caller.
    let (dictionary, text) = unsafe { (&mut *dictionary, text.as_bytes()) };
    dictionary.load(data, Source::Memory(text));
}

/// # Safety
/// `dictionary` must be a live handle without concurrent writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_is_model_loaded(dictionary: *const Dictionary) -> bool {
    // SAFETY: Guaranteed by the caller.
    unsafe { &*dictionary }.is_model_loaded()
}

/// # Safety
/// `dictionary` must be a live handle without concurrent access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_set_replacement_enabled(
    dictionary: *mut Dictionary,
    enabled: bool,
) {
    // SAFETY: Guaranteed by the caller.
    unsafe { &mut *dictionary }.replacement_enabled = enabled;
}

/// # Safety
/// `dictionary` must be a live handle without concurrent writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_is_replacement_enabled(
    dictionary: *const Dictionary,
) -> bool {
    // SAFETY: Guaranteed by the caller.
    unsafe { &*dictionary }.replacement_enabled
}

/// # Safety
/// `dictionary` must be a live handle without concurrent access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_set_converter_enabled(
    dictionary: *mut Dictionary,
    enabled: bool,
) {
    // SAFETY: Guaranteed by the caller.
    unsafe { &mut *dictionary }.converter_enabled = enabled;
}

/// # Safety
/// `dictionary` must be a live handle without concurrent access. For as long as
/// it lives, `converter.convert` must be safe to call with `converter.context`
/// from the threads that look up words, and must not unwind.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_set_converter(
    dictionary: *mut Dictionary,
    converter: TextConverter,
) {
    // SAFETY: Guaranteed by the caller.
    let dictionary = unsafe { &mut *dictionary };
    dictionary.converter = Some(Box::new(move |text| {
        let mut output = String::new();
        let receiver = TextReceiver::appending_to(&mut output);
        // SAFETY: Guaranteed by the caller of `mcb_dictionary_set_converter`.
        unsafe { (converter.convert)(converter.context, Utf8Slice::new(text), receiver) };
        output
    }));
}

/// Sends the unigrams of a reading in order.
///
/// # Safety
/// `dictionary` must be a live handle without concurrent writes, and `reading`
/// a valid slice. `receiver.receive` must be safe to call with
/// `receiver.context` and must not unwind.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_unigrams(
    dictionary: *const Dictionary,
    reading: Utf8Slice,
    receiver: UnigramReceiver,
) {
    // SAFETY: Guaranteed by the caller.
    let (dictionary, reading) = unsafe { (&*dictionary, reading.as_str()) };
    let Some(reading) = reading else { return };
    for unigram in dictionary.unigrams(reading, Timestamp::now) {
        // SAFETY: Guaranteed by the caller. The slices outlive the call.
        unsafe {
            (receiver.receive)(
                receiver.context,
                Utf8Slice::new(&unigram.value),
                unigram.score,
                Utf8Slice::new(&unigram.raw),
            );
        }
    }
}

/// # Safety
/// `dictionary` must be a live handle without concurrent writes, and `reading`
/// a valid slice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_has_unigrams(
    dictionary: *const Dictionary,
    reading: Utf8Slice,
) -> bool {
    // SAFETY: Guaranteed by the caller.
    let (dictionary, reading) = unsafe { (&*dictionary, reading.as_str()) };
    reading.is_some_and(|reading| dictionary.has_unigrams(reading, Timestamp::now))
}

/// Sends the phrases beginning with `value` in order.
///
/// # Safety
/// `dictionary` must be a live handle without concurrent writes. `value` must
/// be a valid slice, and `readings` point to `reading_count` valid slices unless
/// that is zero. `receiver.receive` must be safe to call with `receiver.context`
/// and must not unwind.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_associated_phrases(
    dictionary: *const Dictionary,
    value: Utf8Slice,
    readings: *const Utf8Slice,
    reading_count: usize,
    receiver: PhraseReceiver,
) {
    let readings = if reading_count == 0 {
        &[]
    } else {
        // SAFETY: Guaranteed by the caller.
        unsafe { std::slice::from_raw_parts(readings, reading_count) }
    };
    // SAFETY: Guaranteed by the caller.
    let (dictionary, value) = unsafe { (&*dictionary, value.as_str()) };
    let readings: Option<Vec<&str>> = readings
        .iter()
        // SAFETY: Guaranteed by the caller.
        .map(|reading| unsafe { reading.as_str() })
        .collect();
    let (Some(value), Some(readings)) = (value, readings) else {
        return;
    };
    for phrase in dictionary.associated_phrases(value, &readings) {
        let readings: Vec<Utf8Slice> = phrase.readings.iter().map(|r| Utf8Slice::new(r)).collect();
        // SAFETY: Guaranteed by the caller. The slices outlive the call.
        unsafe {
            (receiver.receive)(
                receiver.context,
                Utf8Slice::new(&phrase.value),
                readings.as_ptr(),
                readings.len(),
            );
        }
    }
}

/// Release the result with `mcb_annotator_free`. Access is as for dictionaries.
#[unsafe(no_mangle)]
pub extern "C" fn mcb_annotator_new() -> *mut Annotator {
    Box::into_raw(Box::default())
}

/// # Safety
/// `annotator` must come from `mcb_annotator_new` and must not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_annotator_free(annotator: *mut Annotator) {
    if !annotator.is_null() {
        // SAFETY: Guaranteed by the caller.
        drop(unsafe { Box::from_raw(annotator) });
    }
}

/// Returns false, keeping the previous database, if the file cannot be used.
///
/// # Safety
/// `annotator` must be a live handle without concurrent access, and `path` a
/// valid slice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_annotator_load_file(
    annotator: *mut Annotator,
    database: Database,
    path: Utf8Slice,
) -> bool {
    // SAFETY: Guaranteed by the caller.
    let (annotator, path) = unsafe { (&mut *annotator, path.as_str()) };
    path.is_some_and(|path| annotator.load(database, Source::File(Path::new(path))))
}

/// Loads a copy of `text`, like `mcb_annotator_load_file`.
///
/// # Safety
/// `annotator` must be a live handle without concurrent access, and `text` a
/// valid slice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_annotator_load_data(
    annotator: *mut Annotator,
    database: Database,
    text: Utf8Slice,
) -> bool {
    // SAFETY: Guaranteed by the caller.
    let (annotator, text) = unsafe { (&mut *annotator, text.as_bytes()) };
    annotator.load(database, Source::Memory(text))
}

/// # Safety
/// `annotator` must be a live handle without concurrent writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_annotator_is_loaded(annotator: *const Annotator) -> bool {
    // SAFETY: Guaranteed by the caller.
    unsafe { &*annotator }.is_loaded()
}

/// Sends the annotated character. Sends nothing while the databases are not
/// loaded.
///
/// # Safety
/// `annotator` must be a live handle without concurrent writes, and both slices
/// valid. `receiver.receive` must be safe to call with `receiver.context` and
/// must not unwind.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_annotator_annotate(
    annotator: *const Annotator,
    character: Utf8Slice,
    reading: Utf8Slice,
    receiver: TextReceiver,
) -> AnnotationFlags {
    // SAFETY: Guaranteed by the caller.
    let (annotator, character, reading) =
        unsafe { (&*annotator, character.as_str(), reading.as_str()) };
    let annotation = character
        .zip(reading)
        .and_then(|(character, reading)| annotator.annotate(character, reading));
    let mut flags = AnnotationFlags {
        has_variant_selector: false,
        has_pua: false,
    };
    if let Some(annotation) = annotation {
        receiver.send(&annotation.text);
        flags.has_variant_selector = annotation.has_variant_selector;
        flags.has_pua = annotation.has_pua;
    }
    flags
}
