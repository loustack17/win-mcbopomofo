//! C ABI declared in `src/Server/RustCore.h`. Every caller guarantees that:
//! handles come from the matching `_new` and are not used after `_free`, slices
//! are readable during the call, receivers and converters accept their context
//! and do not unwind, `*mut` handles are not used elsewhere during the call, and
//! `*const` handles are not changed during the call.

use std::ffi::{c_char, c_void};
use std::path::{Path, PathBuf};

use crate::annotation::{AnnotationDatabase, AnnotationUse, Annotator};
use crate::braille::Notation;
use crate::composed_text::OutputForm;
use crate::composition_owner::CompositionOwner;
use crate::dictionary::{Dictionary, DictionaryFile, Unigram};
use crate::icu::Timestamp;
use crate::key::{Key, KeyName};
use crate::keyboard_layout::KeyboardLayout;
use crate::messages::Messages;
use crate::phrase_table::TextSource;
use crate::session::{Effect, SelectionStyle, Session, Sources, View};
use crate::settings::{SelectionAction, SessionSettings, TypingMode};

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
    for unigram in dictionary.unigrams(reading, Timestamp::now()) {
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
    reading.is_some_and(|reading| dictionary.has_unigrams(reading, Timestamp::now()))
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
        has_variant_selector: annotation.used >= AnnotationUse::VariantSelector,
        has_pua: annotation.used == AnnotationUse::Pua,
    }
}

/// C++ keys are `char`, whose signedness depends on the target.
fn key_byte(key: c_char) -> u8 {
    u8::from_ne_bytes(key.to_ne_bytes())
}

unsafe fn owned_text(text: Utf8Slice) -> String {
    // SAFETY: The caller upholds the module contract.
    unsafe { text.as_str() }.unwrap_or_default().to_owned()
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FfiKey {
    character: c_char,
    name: KeyName,
    shift: bool,
    ctrl: bool,
    from_number_pad: bool,
}

impl From<FfiKey> for Key {
    fn from(key: FfiKey) -> Self {
        Self {
            code: key_byte(key.character),
            name: key.name,
            shift: key.shift,
            ctrl: key.ctrl,
            from_number_pad: key.from_number_pad,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum FfiCtrlEnter {
    Disabled,
    Readings,
    HtmlRuby,
    HanyuPinyin,
    BrailleUnicode,
    BrailleAscii,
}

impl From<FfiCtrlEnter> for Option<OutputForm> {
    fn from(behavior: FfiCtrlEnter) -> Self {
        Some(match behavior {
            FfiCtrlEnter::Disabled => return None,
            FfiCtrlEnter::Readings => OutputForm::Readings,
            FfiCtrlEnter::HtmlRuby => OutputForm::HtmlRuby,
            FfiCtrlEnter::HanyuPinyin => OutputForm::HanyuPinyin,
            FfiCtrlEnter::BrailleUnicode => OutputForm::Braille(Notation::Unicode),
            FfiCtrlEnter::BrailleAscii => OutputForm::Braille(Notation::Ascii),
        })
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a switch of its own in the settings"
)]
pub struct FfiSettings {
    typing_mode: TypingMode,
    layout: KeyboardLayout,
    selects_after_cursor: bool,
    moves_cursor_after_selection: bool,
    composes_uppercase_letters: bool,
    escape_clears_all: bool,
    shift_enter_offers_phrases: bool,
    ctrl_enter: FfiCtrlEnter,
    offers_associated_phrases: bool,
    half_width_punctuation: bool,
    repeated_punctuation_cycles: bool,
    space_chooses_candidates: bool,
    orders_by_usage: bool,
    font_annotation: bool,
    selection_keys: Utf8Slice,
    page_size: usize,
    selection_action: SelectionAction,
    vertical_window: bool,
}

unsafe fn session_settings(settings: FfiSettings) -> SessionSettings {
    SessionSettings {
        typing_mode: settings.typing_mode,
        layout: settings.layout,
        selects_after_cursor: settings.selects_after_cursor,
        moves_cursor_after_selection: settings.moves_cursor_after_selection,
        composes_uppercase_letters: settings.composes_uppercase_letters,
        escape_clears_all: settings.escape_clears_all,
        shift_enter_offers_phrases: settings.shift_enter_offers_phrases,
        ctrl_enter: settings.ctrl_enter.into(),
        offers_associated_phrases: settings.offers_associated_phrases,
        half_width_punctuation: settings.half_width_punctuation,
        repeated_punctuation_cycles: settings.repeated_punctuation_cycles,
        space_chooses_candidates: settings.space_chooses_candidates,
        orders_by_usage: settings.orders_by_usage,
        font_annotation: settings.font_annotation,
        // SAFETY: The caller upholds the module contract.
        selection_keys: unsafe { settings.selection_keys.as_bytes() }.to_vec(),
        page_size: settings.page_size.max(1),
        selection_action: settings.selection_action,
        vertical_window: settings.vertical_window,
    }
}

/// Templates in which `%s` and `%d` stand for what is filled in.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FfiMessages {
    cursor_between_syllables: Utf8Slice,
    syllables_required: Utf8Slice,
    syllables_maximum: Utf8Slice,
    phrase_already_exists: Utf8Slice,
    press_enter_to_add: Utf8Slice,
    marking_unavailable: Utf8Slice,
    font_annotation: Utf8Slice,
    font_annotation_advanced: Utf8Slice,
    boost: Utf8Slice,
    exclude: Utf8Slice,
    cancel: Utf8Slice,
    boost_prompt: Utf8Slice,
    exclude_prompt: Utf8Slice,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub enum FfiEffectKind {
    ClearUi,
    Redraw,
    Commit,
    Beep,
    AddUserPhrase,
    ExcludeUserPhrase,
    LookUp,
    UsageNotSaved,
}

/// The fields that a kind does not use are empty.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FfiEffect {
    kind: FfiEffectKind,
    reading: Utf8Slice,
    /// The committed text or the phrase.
    text: Utf8Slice,
    service: usize,
}

impl From<&Effect> for FfiEffect {
    /// Borrows the texts of the effect.
    fn from(effect: &Effect) -> Self {
        let (kind, reading, text, service) = match effect {
            Effect::ClearUi => (FfiEffectKind::ClearUi, "", "", 0),
            Effect::Redraw => (FfiEffectKind::Redraw, "", "", 0),
            Effect::Commit(text) => (FfiEffectKind::Commit, "", &**text, 0),
            Effect::Beep => (FfiEffectKind::Beep, "", "", 0),
            Effect::AddUserPhrase { reading, phrase } => {
                (FfiEffectKind::AddUserPhrase, &**reading, &**phrase, 0)
            }
            Effect::ExcludeUserPhrase { reading, phrase } => {
                (FfiEffectKind::ExcludeUserPhrase, &**reading, &**phrase, 0)
            }
            Effect::LookUp { service, phrase } => (FfiEffectKind::LookUp, "", &**phrase, *service),
            Effect::UsageNotSaved => (FfiEffectKind::UsageNotSaved, "", "", 0),
        };
        Self {
            kind,
            reading: Utf8Slice::new(reading),
            text: Utf8Slice::new(text),
            service,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EffectReceiver {
    receive: unsafe extern "C" fn(context: *mut c_void, effect: FfiEffect),
    context: *mut c_void,
}

impl EffectReceiver {
    /// Called only once the session is no longer borrowed.
    fn send_all(self, effects: &[Effect]) {
        for effect in effects {
            // SAFETY: Only C callers bound by the module contract build receivers.
            unsafe { (self.receive)(self.context, effect.into()) };
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FfiView {
    text: Utf8Slice,
    cursor: i32,
    tooltip: Utf8Slice,
    hint: Utf8Slice,
    /// Both -1 when nothing is marked.
    mark_start: i32,
    mark_end: i32,
    /// -1 when there are no candidates.
    highlight: i32,
    selection_style: SelectionStyle,
    force_vertical: bool,
}

impl FfiView {
    /// Borrows the texts of the view, which are all but its candidates.
    fn new(view: &View) -> Self {
        let (mark_start, mark_end) = view.mark.as_ref().map_or((-1, -1), |mark| {
            (ui_position(mark.start), ui_position(mark.end))
        });
        Self {
            text: Utf8Slice::new(&view.text),
            cursor: ui_position(view.cursor),
            tooltip: Utf8Slice::new(view.tooltip),
            hint: Utf8Slice::new(view.hint),
            mark_start,
            mark_end,
            highlight: view.highlight.map_or(-1, ui_position),
            selection_style: view.selection_style,
            force_vertical: view.force_vertical,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ViewReceiver {
    receive: unsafe extern "C" fn(context: *mut c_void, view: FfiView),
    context: *mut c_void,
}

/// What a session call reads. `annotator` may be null.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FfiSources {
    dictionary: *const Dictionary,
    annotator: *const Annotator,
}

impl FfiSources {
    unsafe fn read<'a>(self) -> Sources<'a> {
        // SAFETY: The caller upholds the module contract.
        unsafe {
            Sources {
                dictionary: &*self.dictionary,
                annotator: self.annotator.as_ref(),
                now: Timestamp::now(),
            }
        }
    }
}

fn ui_position(position: usize) -> i32 {
    i32::try_from(position).unwrap_or(i32::MAX)
}

#[unsafe(no_mangle)]
pub extern "C" fn mcb_composition_owner_new() -> *mut CompositionOwner {
    Box::into_raw(Box::default())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_owner_free(owner: *mut CompositionOwner) {
    // SAFETY: The caller upholds the module contract.
    unsafe { free_handle(owner) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_owner_is(
    owner: *const CompositionOwner,
    client: u64,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    unsafe { &*owner }.is(client)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_owner_hand_over(
    owner: *mut CompositionOwner,
    client: u64,
    finished: Utf8Slice,
) {
    // SAFETY: The caller upholds the module contract.
    let (owner, finished) = unsafe { (&mut *owner, finished.as_bytes()) };
    owner.hand_over(client, &String::from_utf8_lossy(finished));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_composition_owner_take_text(
    owner: *mut CompositionOwner,
    client: u64,
    receiver: TextReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let text = unsafe { &mut *owner }.take_text(client);
    receiver.send(&text);
}

#[unsafe(no_mangle)]
pub extern "C" fn mcb_session_new() -> *mut Session {
    Box::into_raw(Box::default())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_session_free(session: *mut Session) {
    // SAFETY: The caller upholds the module contract.
    unsafe { free_handle(session) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_session_configure(
    session: *mut Session,
    sources: FfiSources,
    settings: FfiSettings,
    receiver: EffectReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let effects = unsafe { (*session).configure(sources.read(), session_settings(settings)) };
    receiver.send_all(&effects);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_session_set_messages(session: *mut Session, messages: FfiMessages) {
    // SAFETY: The caller upholds the module contract.
    unsafe {
        (*session).set_messages(Messages {
            cursor_between_syllables: owned_text(messages.cursor_between_syllables),
            syllables_required: owned_text(messages.syllables_required),
            syllables_maximum: owned_text(messages.syllables_maximum),
            phrase_already_exists: owned_text(messages.phrase_already_exists),
            press_enter_to_add: owned_text(messages.press_enter_to_add),
            marking_unavailable: owned_text(messages.marking_unavailable),
            font_annotation: owned_text(messages.font_annotation),
            font_annotation_advanced: owned_text(messages.font_annotation_advanced),
            boost: owned_text(messages.boost),
            exclude: owned_text(messages.exclude),
            cancel: owned_text(messages.cancel),
            boost_prompt: owned_text(messages.boost_prompt),
            exclude_prompt: owned_text(messages.exclude_prompt),
        });
    }
}

/// The names of the dictionaries a phrase can be looked up in.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_session_set_services(
    session: *mut Session,
    names: *const Utf8Slice,
    count: usize,
) {
    // SAFETY: The caller upholds the module contract.
    unsafe {
        let names = borrow_array(names, count);
        (*session).set_services(names.iter().map(|&name| owned_text(name)).collect());
    }
}

/// An empty path keeps the usage counts in memory only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_session_set_usage_path(session: *mut Session, path: Utf8Slice) {
    // SAFETY: The caller upholds the module contract.
    let (session, path) = unsafe { (&mut *session, path.as_str()) };
    session.set_usage_path(path.filter(|path| !path.is_empty()).map(PathBuf::from));
}

/// Returns whether the key was consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_session_press(
    session: *mut Session,
    sources: FfiSources,
    key: FfiKey,
    receiver: EffectReceiver,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    let (consumed, effects) = unsafe { (*session).press(sources.read(), key.into()) };
    receiver.send_all(&effects);
    consumed
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_session_select(
    session: *mut Session,
    sources: FfiSources,
    index: usize,
    receiver: EffectReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let effects = unsafe { (*session).select(sources.read(), index) };
    receiver.send_all(&effects);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_session_reset(
    session: *mut Session,
    sources: FfiSources,
    receiver: EffectReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let effects = unsafe { (*session).reset(sources.read()) };
    receiver.send_all(&effects);
}

/// `candidates` receives one call for each candidate.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_session_view(
    session: *const Session,
    receiver: ViewReceiver,
    candidates: TextReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let view = unsafe { &*session }.view();
    // SAFETY: Only C callers bound by the module contract build receivers.
    unsafe { (receiver.receive)(receiver.context, FfiView::new(&view)) };
    for candidate in view.candidates {
        candidates.send(candidate);
    }
}
