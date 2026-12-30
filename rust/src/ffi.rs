//! C ABI declared in `src/Server/RustCore.h`. Every caller guarantees that:
//! handles come from the matching `_new` and are not used after `_free`, slices
//! are readable during the call, receivers and converters accept their context
//! and do not unwind, `*mut` handles are not used elsewhere during the call, and
//! `*const` handles are not changed during the call.

use std::ffi::{c_char, c_void};
use std::path::{Path, PathBuf};

use crate::braille::Notation;
use crate::composed_text::OutputForm;
use crate::composition_owner::CompositionOwner;
use crate::icu::Timestamp;
use crate::key::{Key, KeyName};
use crate::keyboard_layout::KeyboardLayout;
use crate::language_data::LanguageData;
use crate::log::{self, Level};
use crate::messages::Messages;
use crate::session::{Effect, SelectionStyle, Session, View};
use crate::settings::{SelectionAction, SelectionKeys, SessionSettings, Settings, TypingMode};
use crate::settings_file::SettingsFile;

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

#[unsafe(no_mangle)]
pub extern "C" fn mcb_log_is_enabled() -> bool {
    log::is_enabled()
}

#[unsafe(no_mangle)]
pub extern "C" fn mcb_log_set_enabled(enabled: bool) {
    log::set_enabled(enabled);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_log_write(level: Level, message: Utf8Slice) {
    // SAFETY: The caller upholds the module contract.
    log::write(level, unsafe { message.as_bytes() });
}

#[unsafe(no_mangle)]
pub extern "C" fn mcb_log_path(receiver: TextReceiver) {
    receiver.send(&log::path().to_string_lossy());
}

/// An empty user directory keeps no user files.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_language_data_new(
    data_directory: Utf8Slice,
    user_directory: Utf8Slice,
) -> *mut LanguageData {
    // SAFETY: The caller upholds the module contract.
    let (data_directory, user_directory) =
        unsafe { (data_directory.as_str(), user_directory.as_str()) };
    let user_directory = user_directory.filter(|path| !path.is_empty());
    let data = LanguageData::open(
        Path::new(data_directory.unwrap_or_default()),
        user_directory.map(Path::new),
    );
    Box::into_raw(Box::new(data))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_language_data_free(data: *mut LanguageData) {
    // SAFETY: The caller upholds the module contract.
    unsafe { free_handle(data) };
}

/// Replaces the model of the data directory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_language_data_load_model(data: *mut LanguageData, path: Utf8Slice) {
    // SAFETY: The caller upholds the module contract.
    let (data, path) = unsafe { (&mut *data, path.as_str()) };
    data.load_model(Path::new(path.unwrap_or_default()));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_language_data_is_model_loaded(data: *const LanguageData) -> bool {
    // SAFETY: The caller upholds the module contract.
    unsafe { &*data }.is_model_loaded()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_language_data_reload_user_files(data: *mut LanguageData) {
    // SAFETY: The caller upholds the module contract.
    unsafe { &mut *data }.reload_changed_user_files();
}

/// The converter is kept and called on the threads that look up words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_language_data_set_converter(
    data: *mut LanguageData,
    converter: TextConverter,
) {
    // SAFETY: The caller upholds the module contract.
    let data = unsafe { &mut *data };
    data.set_converter(Box::new(move |text| converter.convert(text)));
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

impl From<Option<OutputForm>> for FfiCtrlEnter {
    fn from(form: Option<OutputForm>) -> Self {
        match form {
            None => Self::Disabled,
            Some(OutputForm::Readings) => Self::Readings,
            Some(OutputForm::HtmlRuby) => Self::HtmlRuby,
            Some(OutputForm::HanyuPinyin) => Self::HanyuPinyin,
            Some(OutputForm::Braille(Notation::Unicode)) => Self::BrailleUnicode,
            Some(OutputForm::Braille(Notation::Ascii)) => Self::BrailleAscii,
        }
    }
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

/// The enums hold only what Rust put there or what C++ names.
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
    selection_keys: SelectionKeys,
    page_size: usize,
    selection_action: SelectionAction,
    vertical_window: bool,
    candidate_font_size: i32,
    beep_on_error: bool,
    shift_toggles_open_close: bool,
    server_logging: bool,
    chinese_conversion: bool,
}

impl From<FfiSettings> for Settings {
    fn from(settings: FfiSettings) -> Self {
        Self {
            session: SessionSettings {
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
                selection_keys: settings.selection_keys,
                page_size: settings.page_size.max(1),
                selection_action: settings.selection_action,
                vertical_window: settings.vertical_window,
            },
            candidate_font_size: settings.candidate_font_size,
            beep_on_error: settings.beep_on_error,
            shift_toggles_open_close: settings.shift_toggles_open_close,
            server_logging: settings.server_logging,
            chinese_conversion: settings.chinese_conversion,
        }
    }
}

impl From<&Settings> for FfiSettings {
    fn from(settings: &Settings) -> Self {
        let session = &settings.session;
        Self {
            typing_mode: session.typing_mode,
            layout: session.layout,
            selects_after_cursor: session.selects_after_cursor,
            moves_cursor_after_selection: session.moves_cursor_after_selection,
            composes_uppercase_letters: session.composes_uppercase_letters,
            escape_clears_all: session.escape_clears_all,
            shift_enter_offers_phrases: session.shift_enter_offers_phrases,
            ctrl_enter: session.ctrl_enter.into(),
            offers_associated_phrases: session.offers_associated_phrases,
            half_width_punctuation: session.half_width_punctuation,
            repeated_punctuation_cycles: session.repeated_punctuation_cycles,
            space_chooses_candidates: session.space_chooses_candidates,
            orders_by_usage: session.orders_by_usage,
            font_annotation: session.font_annotation,
            selection_keys: session.selection_keys,
            page_size: session.page_size,
            selection_action: session.selection_action,
            vertical_window: session.vertical_window,
            candidate_font_size: settings.candidate_font_size,
            beep_on_error: settings.beep_on_error,
            shift_toggles_open_close: settings.shift_toggles_open_close,
            server_logging: settings.server_logging,
            chinese_conversion: settings.chinese_conversion,
        }
    }
}

/// What a user without a settings file gets.
#[unsafe(no_mangle)]
pub extern "C" fn mcb_settings_default() -> FfiSettings {
    FfiSettings::from(&Settings::default())
}

/// The keys in the order of the candidates they select.
#[unsafe(no_mangle)]
pub extern "C" fn mcb_selection_keys(keys: SelectionKeys) -> Utf8Slice {
    Utf8Slice::new(keys.as_str())
}

/// An empty user directory keeps no settings file.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_settings_file_new(user_directory: Utf8Slice) -> *mut SettingsFile {
    // SAFETY: The caller upholds the module contract.
    let directory = unsafe { user_directory.as_str() }.filter(|path| !path.is_empty());
    Box::into_raw(Box::new(SettingsFile::new(directory.map(Path::new))))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_settings_file_free(file: *mut SettingsFile) {
    // SAFETY: The caller upholds the module contract.
    unsafe { free_handle(file) };
}

/// Fills in the settings of the file. Returns false, filling in those of the
/// last successful read, if it cannot be read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_settings_file_read(
    file: *mut SettingsFile,
    settings: *mut FfiSettings,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    let file = unsafe { &mut *file };
    let is_current = file.read();
    // SAFETY: The caller passes a place for the settings.
    unsafe { settings.write(file.values().into()) };
    is_current
}

/// Returns false, leaving the file as it was, if it cannot be saved.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_settings_file_write(
    file: *mut SettingsFile,
    settings: *const FfiSettings,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    let (file, settings) = unsafe { (&mut *file, *settings) };
    file.write(&settings.into()).is_ok()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_settings_file_has_changed(file: *const SettingsFile) -> bool {
    // SAFETY: The caller upholds the module contract.
    unsafe { &*file }.has_changed()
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
    LookUp,
    UsageNotSaved,
}

/// The fields that a kind does not use are empty.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FfiEffect {
    kind: FfiEffectKind,
    /// The committed text or the phrase to look up.
    text: Utf8Slice,
    service: usize,
}

impl FfiEffect {
    /// Borrows the texts of the effect. None for the edits of user phrases,
    /// which are not for C++.
    fn new(effect: &Effect) -> Option<Self> {
        let (kind, text, service) = match effect {
            Effect::ClearUi => (FfiEffectKind::ClearUi, "", 0),
            Effect::Redraw => (FfiEffectKind::Redraw, "", 0),
            Effect::Commit(text) => (FfiEffectKind::Commit, &**text, 0),
            Effect::Beep => (FfiEffectKind::Beep, "", 0),
            Effect::AddUserPhrase { .. } | Effect::ExcludeUserPhrase { .. } => return None,
            Effect::LookUp { service, phrase } => (FfiEffectKind::LookUp, &**phrase, *service),
            Effect::UsageNotSaved => (FfiEffectKind::UsageNotSaved, "", 0),
        };
        Some(Self {
            kind,
            text: Utf8Slice::new(text),
            service,
        })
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
        for effect in effects.iter().filter_map(FfiEffect::new) {
            // SAFETY: Only C callers bound by the module contract build receivers.
            unsafe { (self.receive)(self.context, effect) };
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
    data: *mut LanguageData,
    settings: FfiSettings,
    receiver: EffectReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let data = unsafe { &mut *data };
    let settings = Settings::from(settings);
    data.set_converter_enabled(settings.chinese_conversion);
    // SAFETY: The caller upholds the module contract.
    let effects = unsafe { (*session).configure(data.sources(Timestamp::now()), settings.session) };
    data.carry_out_phrase_edits(&effects);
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
    data: *mut LanguageData,
    key: FfiKey,
    receiver: EffectReceiver,
) -> bool {
    // SAFETY: The caller upholds the module contract.
    let data = unsafe { &mut *data };
    // SAFETY: The caller upholds the module contract.
    let (consumed, effects) =
        unsafe { (*session).press(data.sources(Timestamp::now()), key.into()) };
    data.carry_out_phrase_edits(&effects);
    receiver.send_all(&effects);
    consumed
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_session_select(
    session: *mut Session,
    data: *mut LanguageData,
    index: usize,
    receiver: EffectReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let data = unsafe { &mut *data };
    // SAFETY: The caller upholds the module contract.
    let effects = unsafe { (*session).select(data.sources(Timestamp::now()), index) };
    data.carry_out_phrase_edits(&effects);
    receiver.send_all(&effects);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mcb_session_reset(
    session: *mut Session,
    data: *mut LanguageData,
    receiver: EffectReceiver,
) {
    // SAFETY: The caller upholds the module contract.
    let data = unsafe { &mut *data };
    // SAFETY: The caller upholds the module contract.
    let effects = unsafe { (*session).reset(data.sources(Timestamp::now())) };
    data.carry_out_phrase_edits(&effects);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::every_setting_changed;

    #[test]
    fn settings_cross_the_boundary_unchanged() {
        for settings in [Settings::default(), every_setting_changed()] {
            let crossed = Settings::from(FfiSettings::from(&settings));
            assert_eq!(crossed, settings);
        }
    }
}
