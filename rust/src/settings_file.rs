//! The settings file, which the server, the settings window and the language bar
//! share.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::braille::Notation;
use crate::composed_text::OutputForm;
use crate::ini::Document;
use crate::keyboard_layout::KeyboardLayout;
use crate::settings::{SelectionAction, SelectionKeys, Settings, TypingMode};
use crate::{disk, log};

const FILE_NAME: &str = "mcbopomofo.ini";
const PAGE_SIZES: std::ops::RangeInclusive<usize> = 4..=9;
const FONT_SIZES: [i32; 8] = [10, 12, 14, 16, 18, 20, 24, 28];

/// What the values were last taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    /// The file is to be read whatever its modification time.
    Nothing,
    /// The file of this modification time, or none.
    File(Option<SystemTime>),
}

#[derive(Debug)]
pub struct SettingsFile {
    /// None without a user directory.
    path: Option<PathBuf>,
    seen: Seen,
    values: Settings,
}

impl SettingsFile {
    pub fn new(user_directory: Option<&Path>) -> Self {
        Self {
            path: user_directory.map(|directory| directory.join(FILE_NAME)),
            seen: Seen::Nothing,
            values: Settings::default(),
        }
    }

    /// The values of the last successful read.
    pub fn values(&self) -> &Settings {
        &self.values
    }

    /// Returns false, keeping the previous values, if the file cannot be read.
    pub fn read(&mut self) -> bool {
        let Some(path) = &self.path else {
            return true;
        };
        let modified = disk::modification_time(path);
        match content(path) {
            Ok(content) => {
                self.values = decode(&Document::parse(&content));
                self.seen = Seen::File(modified);
                true
            }
            Err(error) => {
                let path = path.display();
                log::warn(format_args!("Failed to read {path}: {error}"));
                self.seen = Seen::Nothing;
                false
            }
        }
    }

    /// Changes only what differs from the file, and keeps the rest of it.
    pub fn write(&mut self, settings: &Settings) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Err(io::ErrorKind::NotFound.into());
        };
        let written = write_to(path, settings);
        if let Err(error) = &written {
            let path = path.display();
            log::warn(format_args!("Failed to save {path}: {error}"));
        }
        // The next check reads the whole file, whoever else changed it.
        self.seen = Seen::Nothing;
        written
    }

    /// Whether the file is to be read again, also when it appeared or
    /// disappeared.
    pub fn has_changed(&self) -> bool {
        self.path
            .as_deref()
            .is_some_and(|path| self.seen != Seen::File(disk::modification_time(path)))
    }
}

/// A missing file is an empty one.
fn content(path: &Path) -> io::Result<Vec<u8>> {
    match fs::read(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        result => result,
    }
}

fn write_to(path: &Path, settings: &Settings) -> io::Result<()> {
    let content = content(path)?;
    let mut document = Document::parse(&content);
    let stored = texts(&decode(&document));
    for ((section, key, wanted), (.., stored)) in texts(settings).into_iter().zip(stored) {
        if wanted != stored || document.value(section, key).is_none() {
            document.set_value(section, key, &wanted);
        }
    }
    let edited = document.to_bytes();
    if edited == content {
        return Ok(());
    }
    disk::replace(path, &edited)
}

fn decode(document: &Document) -> Settings {
    let mut settings = Settings::default();
    for_each_key(&mut settings, |section, key, value| {
        if let Some(text) = document.value(section, key) {
            value.read(&text);
        }
    });
    settings
}

fn texts(settings: &Settings) -> Vec<(&'static str, &'static str, String)> {
    let mut texts = Vec::new();
    for_each_key(&mut settings.clone(), |section, key, value| {
        texts.push((section, key, value.text()));
    });
    texts
}

/// The one place that says where each setting is stored.
fn for_each_key(
    settings: &mut Settings,
    mut visit: impl FnMut(&'static str, &'static str, &mut dyn Stored),
) {
    let Settings {
        session,
        candidate_font_size,
        beep_on_error,
        shift_toggles_open_close,
        server_logging,
        chinese_conversion,
    } = settings;
    let mut general = |key, value: &mut dyn Stored| visit("General", key, value);
    general("InputMode", &mut session.typing_mode);
    general("KeyboardLayout", &mut session.layout);
    general(
        "SelectPhraseAfterCursorAsCandidate",
        &mut session.selects_after_cursor,
    );
    general(
        "MoveCursorAfterSelection",
        &mut session.moves_cursor_after_selection,
    );
    general(
        "PutLowercaseLettersToComposingBuffer",
        &mut session.composes_uppercase_letters,
    );
    general(
        "EscKeyClearsEntireComposingBuffer",
        &mut session.escape_clears_all,
    );
    general("ShiftEnterEnabled", &mut session.shift_enter_offers_phrases);
    general("CtrlEnterKeyBehavior", &mut session.ctrl_enter);
    general(
        "AssociatedPhrasesEnabled",
        &mut session.offers_associated_phrases,
    );
    general(
        "HalfWidthPunctuationEnabled",
        &mut session.half_width_punctuation,
    );
    general("ChineseConversionEnabled", chinese_conversion);
    general(
        "BopomofoFontAnnotationSupportEnabled",
        &mut session.font_annotation,
    );
    general(
        "RepeatedPunctuationToSelectCandidateEnabled",
        &mut session.repeated_punctuation_cycles,
    );
    general("CandidateUsageOrderEnabled", &mut session.orders_by_usage);
    general(
        "ChooseCandidateUsingSpace",
        &mut session.space_chooses_candidates,
    );
    general("CandidateKeys", &mut session.selection_keys);
    general("CandidateKeysCount", &mut PageSize(&mut session.page_size));
    general("ShiftToggleOpenClose", shift_toggles_open_close);
    general("BeepOnError", beep_on_error);
    visit(
        "UI",
        "CandidateWindowVertical",
        &mut session.vertical_window,
    );
    visit("UI", "SelectionAction", &mut session.selection_action);
    visit(
        "UI",
        "CandidateFontSize",
        &mut FontSize(candidate_font_size),
    );
    visit("Server", "LoggingEnabled", server_logging);
}

/// A value as the file spells it.
trait Stored {
    /// Keeps the value, which is the default, for a text it does not know.
    fn read(&mut self, text: &str);
    fn text(&self) -> String;
}

/// As `GetPrivateProfileInt` reads it: an optional sign and the leading digits,
/// or zero without any.
fn integer(text: &str) -> i32 {
    let is_negative = text.starts_with('-');
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let value = digits
        .bytes()
        .take_while(u8::is_ascii_digit)
        .fold(0_i32, |value, digit| {
            value.wrapping_mul(10).wrapping_add(i32::from(digit - b'0'))
        });
    if is_negative {
        value.wrapping_neg()
    } else {
        value
    }
}

impl Stored for bool {
    fn read(&mut self, text: &str) {
        *self = integer(text) != 0;
    }

    fn text(&self) -> String {
        u8::from(*self).to_string()
    }
}

impl Stored for TypingMode {
    fn read(&mut self, text: &str) {
        *self = match integer(text) {
            1 => Self::PlainBopomofo,
            _ => Self::McBopomofo,
        };
    }

    fn text(&self) -> String {
        match self {
            Self::McBopomofo => "0",
            Self::PlainBopomofo => "1",
        }
        .to_owned()
    }
}

/// What Ctrl+Enter commits.
impl Stored for Option<OutputForm> {
    fn read(&mut self, text: &str) {
        *self = match integer(text) {
            1 => Some(OutputForm::Readings),
            2 => Some(OutputForm::HtmlRuby),
            3 => Some(OutputForm::HanyuPinyin),
            4 => Some(OutputForm::Braille(Notation::Unicode)),
            5 => Some(OutputForm::Braille(Notation::Ascii)),
            _ => None,
        };
    }

    fn text(&self) -> String {
        match self {
            None => "0",
            Some(OutputForm::Readings) => "1",
            Some(OutputForm::HtmlRuby) => "2",
            Some(OutputForm::HanyuPinyin) => "3",
            Some(OutputForm::Braille(Notation::Unicode)) => "4",
            Some(OutputForm::Braille(Notation::Ascii)) => "5",
        }
        .to_owned()
    }
}

impl Stored for KeyboardLayout {
    fn read(&mut self, text: &str) {
        *self = Self::from_name(text).unwrap_or(*self);
    }

    fn text(&self) -> String {
        self.name().to_owned()
    }
}

impl Stored for SelectionKeys {
    fn read(&mut self, text: &str) {
        let offered = [Self::Digits, Self::HomeRow, Self::BottomRow];
        let named = offered.into_iter().find(|keys| keys.as_str() == text);
        *self = named.unwrap_or(*self);
    }

    fn text(&self) -> String {
        self.as_str().to_owned()
    }
}

impl Stored for SelectionAction {
    fn read(&mut self, text: &str) {
        *self = match text {
            "JK" => Self::Jk,
            "HL" => Self::Hl,
            _ => Self::None,
        };
    }

    fn text(&self) -> String {
        match self {
            Self::None => "None",
            Self::Jk => "JK",
            Self::Hl => "HL",
        }
        .to_owned()
    }
}

struct PageSize<'a>(&'a mut usize);

impl Stored for PageSize<'_> {
    fn read(&mut self, text: &str) {
        let size = usize::try_from(integer(text)).ok();
        if let Some(size) = size.filter(|size| PAGE_SIZES.contains(size)) {
            *self.0 = size;
        }
    }

    fn text(&self) -> String {
        self.0.to_string()
    }
}

struct FontSize<'a>(&'a mut i32);

impl Stored for FontSize<'_> {
    fn read(&mut self, text: &str) {
        let size = integer(text);
        if FONT_SIZES.contains(&size) {
            *self.0 = size;
        }
    }

    fn text(&self) -> String {
        self.0.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_ctrl_enter_setting_counts_as_disabled() {
        let document = Document::parse(b"[General]\nCtrlEnterKeyBehavior=99\n");
        assert_eq!(decode(&document).session.ctrl_enter, None);
    }
}
