//! What tests need around the code under test.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::annotation::{AnnotationDatabase, Annotator};
use crate::composed_text::OutputForm;
use crate::dictionary::{Dictionary, DictionaryFile};
use crate::icu::Timestamp;
use crate::keyboard_layout::KeyboardLayout;
use crate::phrase_table::HEADER;
use crate::settings::{SelectionAction, SelectionKeys, SessionSettings, Settings, TypingMode};

/// The moment at which text is composed: 14 July 2022.
pub const NOW: Timestamp = Timestamp::from_millis(1_657_772_432_000.0);
/// The moment that date macros are expanded at: 15 June 2026, 11:30 UTC.
pub const JUNE_2026: Timestamp = Timestamp::from_millis(1_781_523_000_000.0);

pub fn dictionary_from(files: &[(DictionaryFile, &str)]) -> Dictionary {
    let mut dictionary = Dictionary::default();
    for &(file, text) in files {
        load_text(&mut dictionary, file, text);
    }
    dictionary
}

pub fn load_text(dictionary: &mut Dictionary, file: DictionaryFile, text: &str) {
    let text = match file {
        DictionaryFile::Model | DictionaryFile::AssociatedPhrases => sorted_table_text(text),
        _ => Cow::Borrowed(text),
    };
    // Windows keeps a mapped table, so its directory may be left behind.
    let directory = TemporaryDirectory::new();
    dictionary
        .load(file, &directory.write("dictionary.txt", &text))
        .unwrap();
}

pub fn annotator_of(variants: &Path, pua: &Path) -> Annotator {
    let mut annotator = Annotator::default();
    assert!(annotator.load(AnnotationDatabase::Variants, variants));
    assert!(annotator.load(AnnotationDatabase::PuaBlocks, pua));
    annotator
}

pub fn annotator_from(variants: &str, pua: &str) -> Annotator {
    let directory = TemporaryDirectory::new();
    let variants = directory.write("variants.txt", &sorted_table_text(variants));
    let pua = directory.write("pua.txt", &sorted_table_text(pua));
    annotator_of(&variants, &pua)
}

pub fn sample_annotator() -> Annotator {
    let variants = "\
一-na 一\u{E01E0}
一-ㄧ 一
一-ㄧˊ 一\u{E01E1}
一-ㄧˋ 一\u{E01E2}
個-na 個\u{E01E0}
個-ㄍㄜˇ 個\u{E01E2}
個-ㄍㄜˋ 個
個-ㄍㄜ˙ 個\u{E01E1}";
    let pua = "\
ㄍㄚˋ \u{F145}
ㄧㄚˊ \u{F4BB}";
    annotator_from(variants, pua)
}

/// A table file without the header has no rows.
pub fn sorted_table_text(rows: &str) -> Cow<'_, str> {
    if rows.starts_with(HEADER) {
        Cow::Borrowed(rows)
    } else {
        Cow::Owned(format!("{HEADER}\n{rows}"))
    }
}

/// A directory of its own, removed when dropped. Its name is not ASCII, as a
/// user's may not be.
pub struct TemporaryDirectory(PathBuf);

impl TemporaryDirectory {
    pub fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "mcbopomofo-測試-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    pub fn file(&self) -> PathBuf {
        self.0.join("candidate-usage.txt")
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Settings in which every value differs from the default.
pub fn every_setting_changed() -> Settings {
    Settings {
        session: SessionSettings {
            typing_mode: TypingMode::PlainBopomofo,
            layout: KeyboardLayout::ETen26,
            selects_after_cursor: true,
            moves_cursor_after_selection: true,
            composes_uppercase_letters: true,
            escape_clears_all: true,
            shift_enter_offers_phrases: false,
            ctrl_enter: Some(OutputForm::HtmlRuby),
            offers_associated_phrases: true,
            half_width_punctuation: true,
            repeated_punctuation_cycles: true,
            space_chooses_candidates: false,
            orders_by_usage: false,
            font_annotation: true,
            selection_keys: SelectionKeys::BottomRow,
            page_size: 4,
            selection_action: SelectionAction::Hl,
            vertical_window: true,
        },
        candidate_font_size: 24,
        beep_on_error: false,
        shift_toggles_open_close: false,
        server_logging: true,
        chinese_conversion: true,
    }
}
