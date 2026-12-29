//! C ABI declared in `src/Server/RustCore.h`. Every caller guarantees that:
//! handles come from the matching `_new` and are not used after `_free`, slices
//! are readable during the call, receivers and converters accept their context
//! and do not unwind, `*mut` handles are not used elsewhere during the call, and
//! `*const` handles are not changed during the call.

use std::ffi::{c_char, c_void};
use std::path::{Path, PathBuf};

use crate::annotation::{AnnotationDatabase, Annotator};
use crate::associated_phrases::Phrase;
use crate::braille::{self, Notation};
use crate::candidate_usage::CandidateUsage;
use crate::dictionary::{Dictionary, DictionaryFile, Unigram};
use crate::icu::Timestamp;
use crate::keyboard_layout::KeyboardLayout;
use crate::macros::Macro;
use crate::numbers;
use crate::phrase_table::TextSource;
use crate::pinyin;
use crate::reading::Reading;
use crate::syllable::Syllable;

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

    unsafe fn as_bytes<'a>(self) -> &'a [u8] {
        // SAFETY: The caller upholds the module contract.
        unsafe { borrow_array(self.data, self.length) }
    }

    unsafe fn as_str<'a>(self) -> Option<&'a str> {
        // SAFETY: The caller upholds the module contract.
        std::str::from_utf8(unsafe { self.as_bytes() }).ok()
    }
}

/// An empty array may come with a null pointer.
unsafe fn borrow_array<'a, T>(data: *const T, length: usize) -> &'a [T] {
    if length == 0 {
        return &[];
    }
    // SAFETY: The caller upholds the module contract.
    unsafe { std::slice::from_raw_parts(data, length) }
}

unsafe fn free_handle<T>(handle: *mut T) {
    if !handle.is_null() {
        // SAFETY: The caller upholds the module contract.
        drop(unsafe { Box::from_raw(handle) });
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct TextReceiver {
    receive: unsafe extern "C" fn(context: *mut c_void, text: Utf8Slice),
    context: *mut c_void,
}

impl TextReceiver {
    fn send(self, text: &str) {
        // SAFETY: Only `appending_to` and C callers bound by the module contract
        // build receivers.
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

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct TextConverter {
    convert: unsafe extern "C" fn(context: *mut c_void, text: Utf8Slice, output: TextReceiver),
    context: *mut c_void,
}

impl TextConverter {
    fn convert(self, text: &str) -> String {
        let mut converted = String::new();
        let receiver = TextReceiver::appending_to(&mut converted);
        // SAFETY: Only C callers bound by the module contract build converters.
        unsafe { (self.convert)(self.context, Utf8Slice::new(text), receiver) };
        converted
    }
}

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

impl UnigramReceiver {
    fn send(self, unigram: &Unigram) {
        let value = Utf8Slice::new(&unigram.value);
        let raw_value = Utf8Slice::new(&unigram.raw_value);
        // SAFETY: Only C callers bound by the module contract build receivers.
        unsafe { (self.receive)(self.context, value, unigram.score, raw_value) };
    }
}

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

impl PhraseReceiver {
    fn send(self, phrase: &Phrase) {
        let value = Utf8Slice::new(&phrase.value);
        let readings: Vec<Utf8Slice> = phrase
            .readings
            .iter()
            .map(|reading| Utf8Slice::new(reading))
            .collect();
        // SAFETY: Only C callers bound by the module contract build receivers.
        unsafe { (self.receive)(self.context, value, readings.as_ptr(), readings.len()) };
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct AnnotationFlags {
    has_variant_selector: bool,
    has_pua: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ReadingState {
    is_empty: bool,
    has_tone: bool,
    has_tone_only: bool,
}

/// C++ keys are `char`, whose signedness depends on the target.
fn key_byte(key: c_char) -> u8 {
    u8::from_ne_bytes(key.to_ne_bytes())
}

/// An empty path keeps the counts in memory only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_candidate_usage_new(path: Utf8Slice) -> *mut CandidateUsage {
    // SAFETY: The caller upholds the module contract.
    let path = unsafe { path.as_str() };
    let usage = match path {
        Some(path) if !path.is_empty() => CandidateUsage::open(PathBuf::from(path)),
        _ => CandidateUsage::default(),
    };
    Box::into_raw(Box::new(usage))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_candidate_usage_free(usage: *mut CandidateUsage) {
    // SAFETY: The caller upholds the module contract.
    unsafe { free_handle(usage) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_candidate_usage_record(
    usage: *mut CandidateUsage,
    reading: Utf8Slice,
    value: Utf8Slice,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    let (usage, reading, value) = unsafe { (&mut *usage, reading.as_str(), value.as_str()) };
    let (Some(reading), Some(value)) = (reading, value) else {
        return true;
    };
    usage.record(reading, value).is_ok()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_candidate_usage_weight(
    usage: *const CandidateUsage,
    reading: Utf8Slice,
    value: Utf8Slice,
) -> usize {
    // SAFETY: The caller upholds the module contract.
    let (usage, reading, value) = unsafe { (&*usage, reading.as_str(), value.as_str()) };
    reading
        .zip(value)
        .map_or(0, |(reading, value)| usage.weight(reading, value))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_number_candidates(number: Utf8Slice, receiver: TextReceiver) {
    // SAFETY: The caller upholds the module contract.
    let Some(number) = (unsafe { number.as_str() }) else {
        return;
    };
    for candidate in numbers::candidates(number) {
        receiver.send(&candidate);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_expand_macro(text: Utf8Slice, receiver: TextReceiver) -> bool {
    // SAFETY: The caller upholds the module contract.
    let Some(parsed) = unsafe { text.as_str() }.and_then(Macro::parse) else {
        return false;
    };
    receiver.send(&parsed.expand(Timestamp::now()));
    true
}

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
    // SAFETY: The caller upholds the module contract.
    if let Some(text) = unsafe { text.as_str() } {
        receiver.send(&braille::encode(text, notation));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mcb_reading_new() -> *mut Reading {
    Box::into_raw(Box::default())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_reading_free(reading: *mut Reading) {
    // SAFETY: The caller upholds the module contract.
    unsafe { free_handle(reading) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_reading_set_layout(reading: *mut Reading, layout: KeyboardLayout) {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *reading }.set_layout(layout);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_reading_accepts(reading: *const Reading, key: c_char) -> bool {
    // SAFETY: The caller upholds the module contract.
    unsafe { &*reading }.accepts(key_byte(key))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_reading_push(reading: *mut Reading, key: c_char) -> bool {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *reading }.push(key_byte(key))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_reading_backspace(reading: *mut Reading) {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *reading }.backspace();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_reading_clear(reading: *mut Reading) {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *reading }.clear();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_reading_state(reading: *const Reading) -> ReadingState {
    // SAFETY: The caller upholds the module contract.
    let syllable = unsafe { &*reading }.syllable();
    ReadingState {
        is_empty: syllable.is_empty(),
        has_tone: syllable.has_tone(),
        has_tone_only: syllable.has_tone_only(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_reading_display_text(reading: *const Reading, receiver: TextReceiver) {
    // SAFETY: The caller upholds the module contract.
    receiver.send(&unsafe { &*reading }.display_text());
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_reading_syllable(reading: *const Reading, receiver: TextReceiver) {
    // SAFETY: The caller upholds the module contract.
    receiver.send(&unsafe { &*reading }.syllable().to_string());
}

/// Spells the syllables of a reading joined by `-` as one Pinyin word.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_bopomofo_to_pinyin(reading: Utf8Slice, receiver: TextReceiver) {
    // SAFETY: The caller upholds the module contract.
    let reading = String::from_utf8_lossy(unsafe { reading.as_bytes() });
    let spelled: String = reading
        .split('-')
        .map(|syllable| pinyin::spell(&Syllable::parse(syllable)))
        .collect();
    receiver.send(&spelled);
}

#[unsafe(no_mangle)]
pub extern "C" fn mcb_dictionary_new() -> *mut Dictionary {
    Box::into_raw(Box::default())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_free(dictionary: *mut Dictionary) {
    // SAFETY: The caller upholds the module contract.
    unsafe { free_handle(dictionary) };
}

/// An empty path, like a file that cannot be read, unloads the data.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_load_file(
    dictionary: *mut Dictionary,
    file: DictionaryFile,
    path: Utf8Slice,
) {
    // SAFETY: The caller upholds the module contract.
    let (dictionary, path) = unsafe { (&mut *dictionary, path.as_str()) };
    dictionary.load(file, TextSource::File(Path::new(path.unwrap_or_default())));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_load_data(
    dictionary: *mut Dictionary,
    file: DictionaryFile,
    text: Utf8Slice,
) {
    // SAFETY: The caller upholds the module contract.
    let (dictionary, text) = unsafe { (&mut *dictionary, text.as_bytes()) };
    dictionary.load(file, TextSource::Memory(text));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_is_model_loaded(dictionary: *const Dictionary) -> bool {
    // SAFETY: The caller upholds the module contract.
    unsafe { &*dictionary }.is_model_loaded()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_set_replacement_enabled(
    dictionary: *mut Dictionary,
    enabled: bool,
) {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *dictionary }.replacement_enabled = enabled;
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_is_replacement_enabled(
    dictionary: *const Dictionary,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    unsafe { &*dictionary }.replacement_enabled
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_set_converter_enabled(
    dictionary: *mut Dictionary,
    enabled: bool,
) {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *dictionary }.converter_enabled = enabled;
}

/// The converter is kept and called on the threads that look up words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_set_converter(
    dictionary: *mut Dictionary,
    converter: TextConverter,
) {
    // SAFETY: The caller upholds the module contract.
    let dictionary = unsafe { &mut *dictionary };
    dictionary.converter = Some(Box::new(move |text| converter.convert(text)));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_unigrams(
    dictionary: *const Dictionary,
    reading: Utf8Slice,
    receiver: UnigramReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let (dictionary, reading) = unsafe { (&*dictionary, reading.as_str()) };
    let Some(reading) = reading else { return };
    for unigram in dictionary.unigrams(reading, Timestamp::now) {
        receiver.send(&unigram);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_has_unigrams(
    dictionary: *const Dictionary,
    reading: Utf8Slice,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    let (dictionary, reading) = unsafe { (&*dictionary, reading.as_str()) };
    reading.is_some_and(|reading| dictionary.has_unigrams(reading, Timestamp::now))
}

unsafe fn borrow_strings<'a>(slices: *const Utf8Slice, count: usize) -> Option<Vec<&'a str>> {
    // SAFETY: The caller upholds the module contract.
    let slices = unsafe { borrow_array(slices, count) };
    slices
        .iter()
        // SAFETY: The caller upholds the module contract.
        .map(|slice| unsafe { slice.as_str() })
        .collect()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_dictionary_associated_phrases(
    dictionary: *const Dictionary,
    value: Utf8Slice,
    readings: *const Utf8Slice,
    reading_count: usize,
    receiver: PhraseReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let (dictionary, value, readings) = unsafe {
        (
            &*dictionary,
            value.as_str(),
            borrow_strings(readings, reading_count),
        )
    };
    let (Some(value), Some(readings)) = (value, readings) else {
        return;
    };
    for phrase in dictionary.associated_phrases(value, &readings) {
        receiver.send(&phrase);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mcb_annotator_new() -> *mut Annotator {
    Box::into_raw(Box::default())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_annotator_free(annotator: *mut Annotator) {
    // SAFETY: The caller upholds the module contract.
    unsafe { free_handle(annotator) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_annotator_load_file(
    annotator: *mut Annotator,
    database: AnnotationDatabase,
    path: Utf8Slice,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    let (annotator, path) = unsafe { (&mut *annotator, path.as_str()) };
    path.is_some_and(|path| annotator.load(database, TextSource::File(Path::new(path))))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_annotator_load_data(
    annotator: *mut Annotator,
    database: AnnotationDatabase,
    text: Utf8Slice,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    let (annotator, text) = unsafe { (&mut *annotator, text.as_bytes()) };
    annotator.load(database, TextSource::Memory(text))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_annotator_is_loaded(annotator: *const Annotator) -> bool {
    // SAFETY: The caller upholds the module contract.
    unsafe { &*annotator }.is_loaded()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_annotator_annotate(
    annotator: *const Annotator,
    character: Utf8Slice,
    reading: Utf8Slice,
    receiver: TextReceiver,
) -> AnnotationFlags {
    // SAFETY: The caller upholds the module contract.
    let (annotator, character, reading) =
        unsafe { (&*annotator, character.as_str(), reading.as_str()) };
    let annotation = character
        .zip(reading)
        .and_then(|(character, reading)| annotator.annotate(character, reading));
    let Some(annotation) = annotation else {
        return AnnotationFlags::default();
    };
    receiver.send(&annotation.text);
    AnnotationFlags {
        has_variant_selector: annotation.has_variant_selector,
        has_pua: annotation.has_pua,
    }
}
