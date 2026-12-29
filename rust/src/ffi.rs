//! C ABI declared in `src/Server/RustCore.h`. Every caller guarantees that:
//! handles come from the matching `_new` and are not used after `_free`, slices
//! are readable during the call, receivers and converters accept their context
//! and do not unwind, `*mut` handles are not used elsewhere during the call, and
//! `*const` handles are not changed during the call.

use std::ffi::{c_char, c_void};
use std::path::{Path, PathBuf};

use crate::annotation::{AnnotationDatabase, Annotator};
use crate::braille::Notation;
use crate::completions::{self, Completion, PrefixSearch, Word};
use crate::composed_text::{AnnotationUse, FontAnnotation, MarkingStatus, OutputForm};
use crate::composition::{Composition, CursorAfterChoice, CursorMove, Deletion, Words};
use crate::dictionary::{Dictionary, DictionaryFile, Unigram};
use crate::icu::Timestamp;
use crate::input_modes::{InputMode, Outcome};
use crate::keyboard_layout::KeyboardLayout;
use crate::macros::Macro;
use crate::phrase_table::TextSource;
use crate::reading_grid::{Candidate, join_readings};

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

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub enum FfiModeOutcome {
    NotHandled,
    Refused,
    Changed,
    Committed,
    Failed,
    Left,
}

/// C++ keys are `char`, whose signedness depends on the target.
fn key_byte(key: c_char) -> u8 {
    u8::from_ne_bytes(key.to_ne_bytes())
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

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CandidateReceiver {
    receive: unsafe extern "C" fn(
        context: *mut c_void,
        reading: Utf8Slice,
        value: Utf8Slice,
        raw_value: Utf8Slice,
    ),
    context: *mut c_void,
}

impl CandidateReceiver {
    /// The candidates of a phrase show its value as the dictionary has it.
    fn send_completions(self, completions: &[Completion]) {
        for completion in completions {
            self.send(Candidate {
                reading: &completion.reading,
                value: &completion.value,
                raw_value: &completion.value,
            });
        }
    }

    fn send(self, candidate: Candidate) {
        let reading = Utf8Slice::new(candidate.reading);
        let value = Utf8Slice::new(candidate.value);
        let raw_value = Utf8Slice::new(candidate.raw_value);
        // SAFETY: Only C callers bound by the module contract build receivers.
        unsafe { (self.receive)(self.context, reading, value, raw_value) };
    }
}

/// The dictionary as it reads now.
unsafe fn words_of<'a>(dictionary: *const Dictionary) -> Words<'a> {
    // SAFETY: The caller upholds the module contract.
    let dictionary = unsafe { &*dictionary };
    Words {
        dictionary,
        now: Timestamp::now(),
    }
}

/// `annotator` may be null.
unsafe fn font_annotation<'a>(enabled: bool, annotator: *const Annotator) -> FontAnnotation<'a> {
    if enabled {
        // SAFETY: The caller upholds the module contract.
        FontAnnotation::On(unsafe { annotator.as_ref() })
    } else {
        FontAnnotation::Off
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mcb_composition_new() -> *mut Composition {
    Box::into_raw(Box::default())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_free(composition: *mut Composition) {
    // SAFETY: The caller upholds the module contract.
    unsafe { free_handle(composition) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_set_layout(
    composition: *mut Composition,
    layout: KeyboardLayout,
) {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *composition }
        .reading_mut()
        .set_layout(layout);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_set_selects_after_cursor(
    composition: *mut Composition,
    selects_after_cursor: bool,
) {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *composition }.set_selects_after_cursor(selects_after_cursor);
}

/// An empty path keeps the usage counts in memory only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_set_usage_path(
    composition: *mut Composition,
    path: Utf8Slice,
) {
    // SAFETY: The caller upholds the module contract.
    let (composition, path) = unsafe { (&mut *composition, path.as_str()) };
    composition.set_usage_path(path.filter(|path| !path.is_empty()).map(PathBuf::from));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_accepts_key(
    composition: *const Composition,
    key: c_char,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    unsafe { &*composition }.reading().accepts(key_byte(key))
}

/// Returns false, changing nothing, when the key is not accepted.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_push_key(
    composition: *mut Composition,
    key: c_char,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *composition }
        .reading_mut()
        .push(key_byte(key))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_reading_backspace(composition: *mut Composition) {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *composition }.reading_mut().backspace();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_clear_reading(composition: *mut Composition) {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *composition }.reading_mut().clear();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_reading_state(
    composition: *const Composition,
) -> ReadingState {
    // SAFETY: The caller upholds the module contract.
    let syllable = unsafe { &*composition }.reading().syllable();
    ReadingState {
        is_empty: syllable.is_empty(),
        has_tone: syllable.has_tone(),
        has_tone_only: syllable.has_tone_only(),
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Position {
    length: usize,
    cursor: usize,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_position(composition: *const Composition) -> Position {
    // SAFETY: The caller upholds the module contract.
    let composition = unsafe { &*composition };
    Position {
        length: composition.readings().len(),
        cursor: composition.cursor(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_candidate_position(
    composition: *const Composition,
    cursor: usize,
) -> usize {
    // SAFETY: The caller upholds the module contract.
    unsafe { &*composition }.candidate_position(cursor)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_clear(composition: *mut Composition) {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *composition }.clear();
}

/// Returns false when the dictionary has no word for the reading.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_compose_reading(
    composition: *mut Composition,
    dictionary: *const Dictionary,
    apply_memory: bool,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    let (composition, words) = unsafe { (&mut *composition, words_of(dictionary)) };
    composition.compose_reading(words, apply_memory)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_insert(
    composition: *mut Composition,
    dictionary: *const Dictionary,
    reading: Utf8Slice,
) {
    // SAFETY: The caller upholds the module contract.
    let (composition, words, reading) = unsafe {
        (
            &mut *composition,
            words_of(dictionary),
            reading.as_str().unwrap_or_default(),
        )
    };
    composition.insert(words, reading);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_insert_with_value(
    composition: *mut Composition,
    dictionary: *const Dictionary,
    reading: Utf8Slice,
    value: Utf8Slice,
) {
    // SAFETY: The caller upholds the module contract.
    let (composition, words, reading, value) = unsafe {
        (
            &mut *composition,
            words_of(dictionary),
            reading.as_str().unwrap_or_default(),
            value.as_str().unwrap_or_default(),
        )
    };
    composition.insert_with_value(words, reading, value);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_delete(
    composition: *mut Composition,
    dictionary: *const Dictionary,
    deletion: Deletion,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    let (composition, words) = unsafe { (&mut *composition, words_of(dictionary)) };
    composition.delete(words, deletion)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_delete_candidate_reading(
    composition: *mut Composition,
    dictionary: *const Dictionary,
) {
    // SAFETY: The caller upholds the module contract.
    let (composition, words) = unsafe { (&mut *composition, words_of(dictionary)) };
    composition.delete_candidate_reading(words);
}

/// A cursor beyond the end moves to the end.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_set_cursor(composition: *mut Composition, cursor: usize) {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *composition }.set_cursor(cursor);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_move_cursor(
    composition: *mut Composition,
    movement: CursorMove,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *composition }.move_cursor(movement)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_step_back_to_candidates(composition: *mut Composition) {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *composition }.step_back_to_candidates();
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ComposedText {
    text: Utf8Slice,
    cursor: usize,
    /// Both empty when the cursor is not between readings.
    reading_before: Utf8Slice,
    reading_after: Utf8Slice,
    is_annotated: bool,
    annotation: AnnotationFlags,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ComposedReceiver {
    receive: unsafe extern "C" fn(context: *mut c_void, composed: ComposedText),
    context: *mut c_void,
}

/// `annotator` may be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_text(
    composition: *const Composition,
    annotation_enabled: bool,
    annotator: *const Annotator,
    receiver: ComposedReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let (composition, annotation) = unsafe {
        (
            &*composition,
            font_annotation(annotation_enabled, annotator),
        )
    };
    let composed = composition.composed(annotation);
    let (before, after) = composed.between_readings.unwrap_or_default();
    let text = ComposedText {
        text: Utf8Slice::new(&composed.text),
        cursor: composed.cursor,
        reading_before: Utf8Slice::new(&before),
        reading_after: Utf8Slice::new(&after),
        is_annotated: composed.annotation.is_some(),
        annotation: composed.annotation.unwrap_or_default().into(),
    };
    // SAFETY: Only C callers bound by the module contract build receivers.
    unsafe { (receiver.receive)(receiver.context, text) };
}

impl From<AnnotationUse> for AnnotationFlags {
    fn from(used: AnnotationUse) -> Self {
        Self {
            has_variant_selector: used.variant_selector,
            has_pua: used.pua,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub enum FfiMarkingStatus {
    UnavailableWithFontAnnotation,
    TooShort,
    TooLong,
    AlreadyExists,
    Addable,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FfiMarking {
    text: Utf8Slice,
    cursor: usize,
    head: Utf8Slice,
    marked: Utf8Slice,
    tail: Utf8Slice,
    /// Joined by `-`, as a user phrase is stored.
    reading: Utf8Slice,
    /// Separated by spaces, to be shown.
    spoken_reading: Utf8Slice,
    status: FfiMarkingStatus,
    /// The fewest or most readings, for a marking that is too short or long.
    reading_limit: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MarkingReceiver {
    receive: unsafe extern "C" fn(context: *mut c_void, marking: FfiMarking),
    context: *mut c_void,
}

/// `annotator` may be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_marking(
    composition: *const Composition,
    dictionary: *const Dictionary,
    begin: usize,
    annotation_enabled: bool,
    annotator: *const Annotator,
    receiver: MarkingReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let (composition, words, annotation) = unsafe {
        (
            &*composition,
            words_of(dictionary),
            font_annotation(annotation_enabled, annotator),
        )
    };
    let marking = composition.marking(words, begin, annotation);
    let (status, reading_limit) = match marking.status {
        MarkingStatus::UnavailableWithFontAnnotation => {
            (FfiMarkingStatus::UnavailableWithFontAnnotation, 0)
        }
        MarkingStatus::TooShort { minimum } => (FfiMarkingStatus::TooShort, minimum),
        MarkingStatus::TooLong { maximum } => (FfiMarkingStatus::TooLong, maximum),
        MarkingStatus::AlreadyExists => (FfiMarkingStatus::AlreadyExists, 0),
        MarkingStatus::Addable => (FfiMarkingStatus::Addable, 0),
    };
    let reading = join_readings(&marking.readings);
    let spoken_reading = marking.readings.join(" ");
    let marking = FfiMarking {
        text: Utf8Slice::new(&marking.text),
        cursor: marking.cursor,
        head: Utf8Slice::new(&marking.head),
        marked: Utf8Slice::new(&marking.marked),
        tail: Utf8Slice::new(&marking.tail),
        reading: Utf8Slice::new(&reading),
        spoken_reading: Utf8Slice::new(&spoken_reading),
        status,
        reading_limit,
    };
    // SAFETY: Only C callers bound by the module contract build receivers.
    unsafe { (receiver.receive)(receiver.context, marking) };
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum FfiOutputForm {
    Readings,
    HtmlRuby,
    HanyuPinyin,
    BrailleUnicode,
    BrailleAscii,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_output(
    composition: *const Composition,
    form: FfiOutputForm,
    receiver: TextReceiver,
) {
    let form = match form {
        FfiOutputForm::Readings => OutputForm::Readings,
        FfiOutputForm::HtmlRuby => OutputForm::HtmlRuby,
        FfiOutputForm::HanyuPinyin => OutputForm::HanyuPinyin,
        FfiOutputForm::BrailleUnicode => OutputForm::Braille(Notation::Unicode),
        FfiOutputForm::BrailleAscii => OutputForm::Braille(Notation::Ascii),
    };
    // SAFETY: The caller upholds the module contract.
    receiver.send(&unsafe { &*composition }.written_as(form));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_candidates(
    composition: *const Composition,
    ordered_by_usage: bool,
    receiver: CandidateReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    for candidate in unsafe { &*composition }.candidates(ordered_by_usage) {
        receiver.send(candidate);
    }
}

/// The cursor moves past the chosen word, or else to `cursor`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_choose(
    composition: *mut Composition,
    reading: Utf8Slice,
    value: Utf8Slice,
    cursor: usize,
    move_past_word: bool,
) {
    // SAFETY: The caller upholds the module contract.
    let (composition, reading, value) =
        unsafe { (&mut *composition, reading.as_str(), value.as_str()) };
    let cursor_after = if move_past_word {
        CursorAfterChoice::WordEnd
    } else {
        CursorAfterChoice::At(cursor)
    };
    if let Some((reading, value)) = reading.zip(value) {
        composition.choose(reading, value, cursor_after, Timestamp::now());
    }
}

/// Returns false when the count could not be saved.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_record_selection(
    composition: *mut Composition,
    reading: Utf8Slice,
    value: Utf8Slice,
    raw_value: Utf8Slice,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    let (composition, reading, value, raw_value) = unsafe {
        (
            &mut *composition,
            reading.as_str().unwrap_or_default(),
            value.as_str().unwrap_or_default(),
            raw_value.as_str().unwrap_or_default(),
        )
    };
    composition.record_selection(reading, value, raw_value)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_cycle_candidate(
    composition: *mut Composition,
    backwards: bool,
    ordered_by_usage: bool,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *composition }.cycle_candidate(backwards, ordered_by_usage, Timestamp::now())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_has_alternatives_before_cursor(
    composition: *const Composition,
    reading: Utf8Slice,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    let (composition, reading) = unsafe { (&*composition, reading.as_str()) };
    reading.is_some_and(|reading| composition.has_alternatives_before_cursor(reading))
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub enum FfiPrefixSearch {
    NoWord,
    NothingContinues,
    Found,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PrefixReceiver {
    receive: unsafe extern "C" fn(
        context: *mut c_void,
        position: usize,
        reading: Utf8Slice,
        value: Utf8Slice,
    ),
    context: *mut c_void,
}

/// Calls the receiver when a prefix is found.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_prefix_before_cursor(
    composition: *const Composition,
    dictionary: *const Dictionary,
    receiver: PrefixReceiver,
) -> FfiPrefixSearch {
    // SAFETY: The caller upholds the module contract.
    let (composition, dictionary) = unsafe { (&*composition, &*dictionary) };
    match completions::prefix_before_cursor(composition, dictionary) {
        PrefixSearch::NoWord => FfiPrefixSearch::NoWord,
        PrefixSearch::NothingContinues => FfiPrefixSearch::NothingContinues,
        PrefixSearch::Found {
            position,
            reading,
            value,
        } => {
            let (reading, value) = (Utf8Slice::new(&reading), Utf8Slice::new(&value));
            // SAFETY: Only C callers bound by the module contract build receivers.
            unsafe { (receiver.receive)(receiver.context, position, reading, value) };
            FfiPrefixSearch::Found
        }
    }
}

unsafe fn word_of<'a>(reading: Utf8Slice, value: Utf8Slice) -> Word<'a> {
    // SAFETY: The caller upholds the module contract.
    unsafe {
        Word {
            reading: reading.as_str().unwrap_or_default(),
            value: value.as_str().unwrap_or_default(),
        }
    }
}

/// The associated phrases that begin with the prefix.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_completions(
    dictionary: *const Dictionary,
    reading: Utf8Slice,
    value: Utf8Slice,
    receiver: CandidateReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let (dictionary, prefix) = unsafe { (&*dictionary, word_of(reading, value)) };
    receiver.send_completions(&completions::continuing(dictionary, prefix));
}

/// What follows the prefix in the associated phrases that begin with it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_completion_endings(
    dictionary: *const Dictionary,
    reading: Utf8Slice,
    value: Utf8Slice,
    receiver: CandidateReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let (dictionary, prefix) = unsafe { (&*dictionary, word_of(reading, value)) };
    receiver.send_completions(&completions::endings(dictionary, prefix));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_insert_completion(
    composition: *mut Composition,
    dictionary: *const Dictionary,
    position: usize,
    prefix_reading: Utf8Slice,
    prefix_value: Utf8Slice,
    reading: Utf8Slice,
    value: Utf8Slice,
) {
    // SAFETY: The caller upholds the module contract.
    let (composition, words, prefix, phrase) = unsafe {
        (
            &mut *composition,
            words_of(dictionary),
            word_of(prefix_reading, prefix_value),
            word_of(reading, value),
        )
    };
    completions::insert(composition, words, position, prefix, phrase);
}

/// `text` receives the new typed text or the committed text, and `candidates`
/// one call for each candidate of the new text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_input_mode_press(
    mode: InputMode,
    dictionary: *const Dictionary,
    typed: Utf8Slice,
    shown_candidates: usize,
    key: c_char,
    text: TextReceiver,
    candidates: TextReceiver,
) -> FfiModeOutcome {
    // SAFETY: The caller upholds the module contract.
    let (dictionary, typed) = unsafe { (&*dictionary, typed.as_str()) };
    let typed = typed.unwrap_or_default();
    match mode.press(typed, shown_candidates, key_byte(key)) {
        Outcome::NotHandled => FfiModeOutcome::NotHandled,
        Outcome::Refused => FfiModeOutcome::Refused,
        Outcome::Changed(changed) => {
            text.send(&changed);
            for candidate in mode.candidates(dictionary, &changed, Timestamp::now) {
                candidates.send(&candidate);
            }
            FfiModeOutcome::Changed
        }
        Outcome::Committed(committed) => {
            text.send(&committed);
            FfiModeOutcome::Committed
        }
        Outcome::Failed => FfiModeOutcome::Failed,
        Outcome::Left => FfiModeOutcome::Left,
    }
}
