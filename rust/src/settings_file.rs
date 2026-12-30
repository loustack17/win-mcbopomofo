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
        // An empty value counts as none, as for `GetPrivateProfileInt`.
        let text = document.value(section, key).filter(|text| !text.is_empty());
        if let Some(text) = text {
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

/// As `GetPrivateProfileInt` reads it: blanks, an optional sign and the leading
/// digits, or zero without any.
fn integer(text: &str) -> i32 {
    let text = text.trim_start_matches(|blank: char| blank <= ' ');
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
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::LINE_END;
    use crate::ffi::FfiSettings;
    use crate::settings::SessionSettings;
    use crate::test_support::{TemporaryDirectory, every_setting_changed};

    const CHANGED: &[&str] = &[
        "[General]",
        "InputMode=1",
        "KeyboardLayout=ETen26",
        "SelectPhraseAfterCursorAsCandidate=1",
        "MoveCursorAfterSelection=1",
        "PutLowercaseLettersToComposingBuffer=1",
        "EscKeyClearsEntireComposingBuffer=1",
        "ShiftEnterEnabled=0",
        "CtrlEnterKeyBehavior=2",
        "AssociatedPhrasesEnabled=1",
        "HalfWidthPunctuationEnabled=1",
        "ChineseConversionEnabled=1",
        "BopomofoFontAnnotationSupportEnabled=1",
        "RepeatedPunctuationToSelectCandidateEnabled=1",
        "CandidateUsageOrderEnabled=0",
        "ChooseCandidateUsingSpace=0",
        "CandidateKeys=asdfzxcvb",
        "CandidateKeysCount=4",
        "ShiftToggleOpenClose=0",
        "BeepOnError=0",
        "[UI]",
        "CandidateWindowVertical=1",
        "SelectionAction=HL",
        "CandidateFontSize=24",
        "[Server]",
        "LoggingEnabled=1",
    ];

    fn text_of(lines: &[&str]) -> String {
        lines.iter().flat_map(|line| [line, LINE_END]).collect()
    }

    fn settings_of(content: &str) -> Settings {
        decode(&Document::parse(content.as_bytes()))
    }

    #[cfg(not(windows))]
    fn open_to_set_times(path: &Path) -> io::Result<fs::File> {
        fs::File::open(path)
    }

    /// Windows opens a directory only with backup semantics.
    #[cfg(windows)]
    fn open_to_set_times(path: &Path) -> io::Result<fs::File> {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        fs::File::options()
            .access_mode(FILE_WRITE_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
    }

    fn set_modified(path: &Path, seconds: u64) {
        let file = open_to_set_times(path).unwrap();
        let moment = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
        file.set_modified(moment).unwrap();
    }

    #[test]
    fn unknown_ctrl_enter_setting_counts_as_disabled() {
        let settings = settings_of("[General]\nCtrlEnterKeyBehavior=99\n");
        assert_eq!(settings.session.ctrl_enter, None);
    }

    #[test]
    fn a_missing_file_gives_the_defaults() {
        let directory = TemporaryDirectory::new();
        let mut file = SettingsFile::new(Some(directory.path()));
        assert!(file.read());
        let expected = Settings {
            session: SessionSettings {
                typing_mode: TypingMode::McBopomofo,
                layout: KeyboardLayout::Standard,
                selects_after_cursor: false,
                moves_cursor_after_selection: false,
                composes_uppercase_letters: false,
                escape_clears_all: false,
                shift_enter_offers_phrases: true,
                ctrl_enter: None,
                offers_associated_phrases: false,
                half_width_punctuation: false,
                repeated_punctuation_cycles: false,
                space_chooses_candidates: true,
                orders_by_usage: true,
                font_annotation: false,
                selection_keys: SelectionKeys::Digits,
                page_size: 9,
                selection_action: SelectionAction::None,
                vertical_window: false,
            },
            candidate_font_size: 16,
            beep_on_error: true,
            shift_toggles_open_close: true,
            server_logging: false,
            chinese_conversion: false,
        };
        assert_eq!(*file.values(), expected);
        assert!(!directory.path().join(FILE_NAME).exists());
    }

    #[test]
    fn every_setting_is_stored_under_its_own_key() {
        let directory = TemporaryDirectory::new();
        let mut file = SettingsFile::new(Some(directory.path()));
        file.write(&every_setting_changed()).unwrap();
        let written = fs::read_to_string(directory.path().join(FILE_NAME)).unwrap();
        assert_eq!(written, text_of(CHANGED));
        assert!(file.read());
        assert_eq!(*file.values(), every_setting_changed());
    }

    type Change = fn(&mut Settings);

    #[test]
    fn each_key_stores_its_own_setting() {
        let cases: [(&str, &str, Change); 23] = [
            ("General", "InputMode=1", |s| {
                s.session.typing_mode = TypingMode::PlainBopomofo;
            }),
            ("General", "KeyboardLayout=Hsu", |s| {
                s.session.layout = KeyboardLayout::Hsu;
            }),
            ("General", "SelectPhraseAfterCursorAsCandidate=1", |s| {
                s.session.selects_after_cursor = true;
            }),
            ("General", "MoveCursorAfterSelection=1", |s| {
                s.session.moves_cursor_after_selection = true;
            }),
            ("General", "PutLowercaseLettersToComposingBuffer=1", |s| {
                s.session.composes_uppercase_letters = true;
            }),
            ("General", "EscKeyClearsEntireComposingBuffer=1", |s| {
                s.session.escape_clears_all = true;
            }),
            ("General", "ShiftEnterEnabled=0", |s| {
                s.session.shift_enter_offers_phrases = false;
            }),
            ("General", "CtrlEnterKeyBehavior=1", |s| {
                s.session.ctrl_enter = Some(OutputForm::Readings);
            }),
            ("General", "AssociatedPhrasesEnabled=1", |s| {
                s.session.offers_associated_phrases = true;
            }),
            ("General", "HalfWidthPunctuationEnabled=1", |s| {
                s.session.half_width_punctuation = true;
            }),
            ("General", "ChineseConversionEnabled=1", |s| {
                s.chinese_conversion = true;
            }),
            ("General", "BopomofoFontAnnotationSupportEnabled=1", |s| {
                s.session.font_annotation = true;
            }),
            (
                "General",
                "RepeatedPunctuationToSelectCandidateEnabled=1",
                |s| {
                    s.session.repeated_punctuation_cycles = true;
                },
            ),
            ("General", "CandidateUsageOrderEnabled=0", |s| {
                s.session.orders_by_usage = false;
            }),
            ("General", "ChooseCandidateUsingSpace=0", |s| {
                s.session.space_chooses_candidates = false;
            }),
            ("General", "CandidateKeys=asdfghjkl", |s| {
                s.session.selection_keys = SelectionKeys::HomeRow;
            }),
            ("General", "CandidateKeysCount=5", |s| {
                s.session.page_size = 5;
            }),
            ("General", "ShiftToggleOpenClose=0", |s| {
                s.shift_toggles_open_close = false;
            }),
            ("General", "BeepOnError=0", |s| {
                s.beep_on_error = false;
            }),
            ("UI", "CandidateWindowVertical=1", |s| {
                s.session.vertical_window = true;
            }),
            ("UI", "SelectionAction=JK", |s| {
                s.session.selection_action = SelectionAction::Jk;
            }),
            ("UI", "CandidateFontSize=20", |s| {
                s.candidate_font_size = 20;
            }),
            ("Server", "LoggingEnabled=1", |s| {
                s.server_logging = true;
            }),
        ];
        for (section, line, change) in cases {
            let mut expected = Settings::default();
            change(&mut expected);
            assert_ne!(expected, Settings::default(), "{line}");
            let content = format!("[{section}]\n{line}\n");
            assert_eq!(settings_of(&content), expected, "{line}");
            let crossed = Settings::from(FfiSettings::from(&expected));
            assert_eq!(crossed, expected, "{line}");
        }
    }

    #[test]
    fn every_spelling_of_a_choice_is_read_and_written() {
        let cases = [
            ("General", "InputMode", &["0", "1"][..]),
            (
                "General",
                "KeyboardLayout",
                &["Standard", "ETen", "Hsu", "ETen26", "IBM", "HanyuPinyin"],
            ),
            (
                "General",
                "CtrlEnterKeyBehavior",
                &["0", "1", "2", "3", "4", "5"],
            ),
            (
                "General",
                "CandidateKeys",
                &["123456789", "asdfghjkl", "asdfzxcvb"],
            ),
            (
                "General",
                "CandidateKeysCount",
                &["4", "5", "6", "7", "8", "9"],
            ),
            ("UI", "SelectionAction", &["None", "JK", "HL"]),
            (
                "UI",
                "CandidateFontSize",
                &["10", "12", "14", "16", "18", "20", "24", "28"],
            ),
        ];
        for (section, key, spellings) in cases {
            let mut seen = Vec::new();
            for &spelling in spellings {
                let settings = settings_of(&format!("[{section}]\n{key}={spelling}\n"));
                let text = texts(&settings).into_iter().find(|text| text.1 == key);
                assert_eq!(text.unwrap().2, spelling, "{key}");
                assert!(!seen.contains(&settings), "{key}={spelling}");
                seen.push(settings);
            }
        }
    }

    #[test]
    fn a_value_that_is_not_offered_leaves_the_default() {
        let cases = [
            (
                "General",
                "CandidateKeysCount",
                &["3", "10", "abc", "-4", ""][..],
            ),
            ("UI", "CandidateFontSize", &["13", "abc", "-16", ""]),
            ("General", "KeyboardLayout", &["eten", "Dvorak", ""]),
            ("General", "CandidateKeys", &["ASDFGHJKL", "12345", ""]),
            ("UI", "SelectionAction", &["jk", "KJ", ""]),
            (
                "General",
                "CtrlEnterKeyBehavior",
                &["99", "6", "-1", "abc", ""],
            ),
            ("General", "InputMode", &["2", "-1", "abc", ""]),
            ("General", "ShiftEnterEnabled", &["", "\"\"", "''", "   "]),
            ("General", "BeepOnError", &[""]),
            ("Unknown", "BeepOnError", &["0"]),
            ("General", "Unknown", &["0"]),
        ];
        for (section, key, values) in cases {
            for value in values {
                let settings = settings_of(&format!("[{section}]\n{key}={value}\n"));
                assert_eq!(settings, Settings::default(), "{key}={value}");
            }
        }
    }

    #[test]
    fn numbers_are_read_as_the_windows_functions_read_them() {
        let cases = [
            ("0", 0),
            ("12", 12),
            ("+12", 12),
            ("-12", -12),
            ("007", 7),
            ("12abc", 12),
            ("12 ; comment", 12),
            (" 12", 12),
            ("\t-1", -1),
            ("abc", 0),
            ("+-1", 0),
            ("4294967297", 1),
            ("-4294967297", -1),
        ];
        for (text, expected) in cases {
            assert_eq!(integer(text), expected, "{text:?}");
        }
    }

    #[test]
    fn a_switch_is_on_for_any_number_but_zero() {
        let cases = [("1", true), ("2", true), ("-1", true), ("\" 1\"", true)];
        let off = [("0", false), ("abc", false), ("\"0\"", false)];
        for (value, expected) in cases.into_iter().chain(off) {
            let content = format!("[General]\nChineseConversionEnabled={value}\n");
            assert_eq!(
                settings_of(&content).chinese_conversion,
                expected,
                "{value}"
            );
        }
    }

    #[test]
    fn only_what_differs_is_written() {
        let directory = TemporaryDirectory::new();
        let kept = [
            "; mine",
            "[General]",
            "Unknown = 1",
            "ShiftEnterEnabled=2",
            "CandidateKeysCount=12",
        ];
        let before = format!("{}  beeponerror = 1 \n[Mine]\nA=b\n", text_of(&kept));
        let path = directory.write(FILE_NAME, &before);
        let settings = Settings {
            beep_on_error: false,
            ..Settings::default()
        };
        let mut file = SettingsFile::new(Some(directory.path()));

        file.write(&settings).unwrap();

        let after = fs::read_to_string(&path).unwrap();
        let start = format!("{}  beeponerror = 0 \n", text_of(&kept));
        assert!(after.starts_with(&start), "{after}");
        assert!(after.contains("[Mine]\nA=b\n"), "{after}");
        assert!(after.contains("InputMode=0"), "{after}");
        assert_eq!(after.matches("ShiftEnterEnabled").count(), 1);
        assert_eq!(after.matches("CandidateKeysCount").count(), 1);
        assert!(file.read());
        assert_eq!(*file.values(), settings);
    }

    #[test]
    fn writing_what_the_file_holds_leaves_it_alone() {
        let directory = TemporaryDirectory::new();
        let path = directory.write(FILE_NAME, &text_of(CHANGED));
        set_modified(&path, 1);
        let mut file = SettingsFile::new(Some(directory.path()));
        file.write(&every_setting_changed()).unwrap();
        let unchanged = SystemTime::UNIX_EPOCH + Duration::from_secs(1);
        assert_eq!(disk::modification_time(&path), Some(unchanged));
    }

    #[test]
    fn an_unreadable_file_keeps_the_values_and_is_tried_again() {
        let directory = TemporaryDirectory::new();
        let path = directory.write(FILE_NAME, &text_of(CHANGED));
        let mut file = SettingsFile::new(Some(directory.path()));
        assert!(file.read());

        // Reading a directory fails, whoever runs the test. It gets the time of
        // the file that was read, as a file that another program locks has it.
        set_modified(&path, 1);
        assert!(file.read());
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        set_modified(&path, 1);
        assert!(!file.has_changed());
        assert!(!file.read());
        assert_eq!(*file.values(), every_setting_changed());
        assert!(file.has_changed());
        assert!(file.write(&Settings::default()).is_err());
        assert!(path.is_dir());

        fs::remove_dir(&path).unwrap();
        fs::write(&path, "[General]\nBeepOnError=0\n").unwrap();
        assert!(file.read());
        assert!(!file.values().beep_on_error);
    }

    #[test]
    fn a_change_appearance_or_deletion_of_the_file_is_noticed() {
        let directory = TemporaryDirectory::new();
        let mut file = SettingsFile::new(Some(directory.path()));
        assert!(file.has_changed());
        assert!(file.read());
        assert!(!file.has_changed());

        let path = directory.write(FILE_NAME, "[General]\n");
        set_modified(&path, 1);
        assert!(file.has_changed());
        assert!(file.read());
        assert!(!file.has_changed());

        set_modified(&path, 2);
        assert!(file.has_changed());
        assert!(file.read());

        fs::remove_file(&path).unwrap();
        assert!(file.has_changed());
        assert!(file.read());
        assert!(!file.has_changed());
    }

    #[test]
    fn a_write_is_followed_by_a_read() {
        let directory = TemporaryDirectory::new();
        let mut file = SettingsFile::new(Some(directory.path()));
        assert!(file.read());
        file.write(&every_setting_changed()).unwrap();
        assert!(file.has_changed());
    }

    #[test]
    fn without_a_user_directory_nothing_is_stored() {
        let mut file = SettingsFile::new(None);
        assert!(file.read());
        assert_eq!(*file.values(), Settings::default());
        assert!(!file.has_changed());
        let error = file.write(&every_setting_changed()).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn a_user_directory_with_other_characters_than_ascii_works() {
        let directory = TemporaryDirectory::new();
        let user_directory = directory.path().join("使用者 José");
        fs::create_dir(&user_directory).unwrap();
        let mut file = SettingsFile::new(Some(&user_directory));
        file.write(&every_setting_changed()).unwrap();
        assert!(file.read());
        assert_eq!(*file.values(), every_setting_changed());
        assert!(user_directory.join(FILE_NAME).is_file());
    }
}
