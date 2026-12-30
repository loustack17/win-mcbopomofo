//! Behaviour of a whole session: keys and clicks in, effects and a view out.

use std::path::Path;

#[path = "keyboard_layout_session_tests.rs"]
mod keyboard_layouts;

use super::*;
use crate::braille::Notation;
use crate::composed_text::OutputForm;
use crate::dictionary::DictionaryFile;
use crate::key::{self, KeyName};
use crate::keyboard_layout::KeyboardLayout;
use crate::settings::{SelectionAction, TypingMode};
use crate::test_support::{NOW, TemporaryDirectory, dictionary_from};

const MODEL: &str = "\
ㄋㄧˇ 你 -1.0
ㄋㄧˇ 妳 -2.0
ㄋㄧˇ-ㄏㄠˇ 你好 -1.0
ㄏㄠˇ 好 -1.0
ㄏㄠˇ 郝 -2.0
ㄐㄧㄣ 今 -1.0
ㄐㄧㄣ-ㄊㄧㄢ 今天 -1.0
ㄐㄧㄣ-ㄊㄧㄢ MACRO@THIS_YEAR_ROC -8
ㄐㄧㄣ-ㄊㄧㄢ MACRO@UNKNOWN -8
ㄊㄧㄢ 天 -1.0
_punctuation_< ， -1.0
_punctuation_list ， -1.0
_punctuation_list 。 -2.0
_punctuation_list_a 甲 -1.0
_punctuation_list_a 乙 -2.0
_number_12 XII 0.0
_number_12 ⑫ 0.0
";

const ASSOCIATED: &str = "\
# format org.openvanilla.mcbopomofo.sorted
你-ㄋㄧˇ-好-ㄏㄠˇ -1.0
好-ㄏㄠˇ-人-ㄖㄣˊ -1.0
好-ㄏㄠˇ-看-ㄎㄢˋ -2.0
妳-ㄋㄧˇ-好-ㄏㄠˇ -1.0
";

const NI: &str = "su3";
const HAO: &str = "cl3";
const JIN_TIAN: &str = "rup wu0 ";

fn dictionary(model: &str) -> Dictionary {
    let mut rows: Vec<&str> = model.lines().collect();
    rows.sort_by_key(|row| row.split(' ').next());
    let text = rows.join("\n") + "\n";
    dictionary_from(&[
        (DictionaryFile::Model, &text),
        (DictionaryFile::AssociatedPhrases, ASSOCIATED),
    ])
}

fn messages() -> Messages {
    let text = str::to_owned;
    Messages {
        cursor_between_syllables: text("between %s and %s"),
        syllables_required: text("%d required"),
        syllables_maximum: text("%d maximum"),
        phrase_already_exists: text("exists"),
        press_enter_to_add: text("enter adds"),
        marking_unavailable: text("unavailable"),
        font_annotation: text("annotated"),
        font_annotation_advanced: text("annotated+"),
        boost: text("Boost"),
        exclude: text("Exclude"),
        cancel: text("Cancel"),
        boost_prompt: text("Boost?"),
        exclude_prompt: text("Exclude?"),
    }
}

fn character(code: u8) -> Key {
    Key {
        code,
        ..Key::default()
    }
}

fn shift(code: u8) -> Key {
    Key {
        shift: true,
        ..character(code)
    }
}

fn ctrl(code: u8) -> Key {
    Key {
        ctrl: true,
        ..character(code)
    }
}

fn named(name: KeyName) -> Key {
    Key {
        name,
        ..Key::default()
    }
}

fn sources<'a>(dictionary: &'a Dictionary, annotator: Option<&'a Annotator>) -> Sources<'a> {
    Sources {
        dictionary,
        annotator,
        now: NOW,
    }
}

struct Harness {
    session: Session,
    dictionary: Dictionary,
    annotator: Option<Annotator>,
    settings: SessionSettings,
    committed: String,
    beeps: usize,
    effects: Vec<Effect>,
}

impl Harness {
    fn new(model: &str) -> Self {
        let mut session = Session::default();
        session.set_messages(messages());
        Self {
            session,
            dictionary: dictionary(model),
            annotator: None,
            settings: SessionSettings::default(),
            committed: String::new(),
            beeps: 0,
            effects: Vec::new(),
        }
    }

    fn set(&mut self, change: impl FnOnce(&mut SessionSettings)) {
        change(&mut self.settings);
        let at = sources(&self.dictionary, self.annotator.as_ref());
        let effects = self.session.configure(at, self.settings.clone());
        self.record(effects);
    }

    fn record(&mut self, effects: Vec<Effect>) {
        for effect in &effects {
            match effect {
                Effect::Commit(text) => self.committed.push_str(text),
                Effect::Beep => self.beeps += 1,
                _ => {}
            }
        }
        self.effects.extend(effects);
    }

    fn press(&mut self, key: Key) -> bool {
        let at = sources(&self.dictionary, self.annotator.as_ref());
        let (consumed, effects) = self.session.press(at, key);
        self.record(effects);
        consumed
    }

    fn keys(&mut self, keys: &str) {
        for code in keys.bytes() {
            self.press(character(code));
        }
    }

    fn select(&mut self, index: usize) {
        let at = sources(&self.dictionary, self.annotator.as_ref());
        let effects = self.session.select(at, index);
        self.record(effects);
    }

    fn reset(&mut self) {
        let at = sources(&self.dictionary, self.annotator.as_ref());
        let effects = self.session.reset(at);
        self.record(effects);
    }

    /// Starts over and leaves the cursor before the first reading.
    fn type_from_start(&mut self, keys: &str) {
        self.reset();
        self.keys(keys);
        self.press(named(KeyName::Home));
    }

    fn open_feature(&mut self, number: u8) {
        self.press(ctrl(b'\\'));
        self.press(character(b'0' + number));
    }

    fn text(&self) -> String {
        self.session.view().text.into_owned()
    }

    fn candidates(&self) -> Vec<String> {
        let view = self.session.view();
        view.candidates
            .iter()
            .map(|&value| value.to_owned())
            .collect()
    }

    fn highlight(&self) -> Option<usize> {
        self.session.view().highlight
    }

    fn cursor(&self) -> usize {
        self.session.view().cursor
    }

    fn tooltip(&self) -> String {
        self.session.view().tooltip.to_owned()
    }

    fn choose(&mut self, value: &str) {
        let index = self.candidates().iter().position(|item| item == value);
        self.select(index.expect("the candidate is listed"));
    }

    fn is_blank(&self) -> bool {
        self.text().is_empty() && self.candidates().is_empty()
    }
}

#[test]
fn typing_composes_and_return_commits() {
    let mut harness = Harness::new(MODEL);
    harness.keys(NI);
    harness.keys(HAO);
    assert_eq!(harness.text(), "你好");
    assert_eq!(harness.cursor(), "你好".len());
    assert!(harness.press(character(key::RETURN)));
    assert_eq!(harness.committed, "你好");
    assert!(harness.is_blank());
}

#[test]
fn keys_pass_through_while_nothing_is_composed() {
    let mut harness = Harness::new(MODEL);
    for code in [
        key::RETURN,
        key::ESCAPE,
        key::BACKSPACE,
        key::DELETE,
        key::TAB,
        key::SPACE,
    ] {
        assert!(!harness.press(character(code)), "{code}");
    }
    assert!(!harness.press(named(KeyName::Left)));
    assert_eq!(harness.beeps, 0);
}

#[test]
fn escape_drops_the_reading_or_everything() {
    let mut harness = Harness::new(MODEL);
    harness.keys(NI);
    harness.keys("c");
    harness.press(character(key::ESCAPE));
    assert_eq!(harness.text(), "你");
    harness.set(|settings| settings.escape_clears_all = true);
    harness.press(character(key::ESCAPE));
    assert!(harness.is_blank());
    assert_eq!(harness.committed, "");
}

#[test]
fn deleting_the_last_reading_empties_the_session() {
    let mut harness = Harness::new(MODEL);
    harness.keys(NI);
    assert!(harness.press(character(key::BACKSPACE)));
    assert!(harness.is_blank());
    assert!(!harness.press(character(key::BACKSPACE)));
}

#[test]
fn space_opens_candidates_and_escape_returns_to_the_same_cursor() {
    let mut harness = Harness::new(MODEL);
    harness.set(|settings| settings.moves_cursor_after_selection = true);
    harness.keys(HAO);
    harness.press(character(key::SPACE));
    assert_eq!(harness.candidates(), ["好", "郝"]);
    harness.press(character(key::ESCAPE));
    assert_eq!(harness.candidates(), [""; 0]);
    assert_eq!((harness.text(), harness.cursor()), ("好".to_owned(), 3));
}

#[test]
fn reset_commits_what_is_shown_over_a_list() {
    let mut harness = Harness::new(MODEL);
    harness.keys(NI);
    harness.press(named(KeyName::Down));
    harness.reset();
    assert_eq!(harness.committed, "你");
    assert!(harness.is_blank());
}

#[test]
fn marking_a_new_phrase_adds_it_on_return() {
    let mut harness = Harness::new(MODEL);
    harness.keys(NI);
    harness.keys(NI);
    harness.press(Key {
        shift: true,
        ..named(KeyName::Left)
    });
    assert_eq!(harness.tooltip(), "2 required");
    harness.press(Key {
        shift: true,
        ..named(KeyName::Left)
    });
    assert_eq!(harness.tooltip(), "enter adds");
    assert_eq!(harness.session.view().mark, Some(0..6));
    harness.press(character(key::RETURN));
    assert!(harness.effects.contains(&Effect::AddUserPhrase {
        reading: "ㄋㄧˇ-ㄋㄧˇ".to_owned(),
        phrase: "你你".to_owned(),
    }));
    assert_eq!(harness.text(), "你你");
    assert_eq!(harness.session.view().mark, None);
}

#[test]
fn shift_return_on_a_candidate_offers_phrases_and_escape_returns() {
    let mut harness = Harness::new(MODEL);
    harness.type_from_start(NI);
    harness.press(character(key::SPACE));
    harness.press(shift(key::RETURN));
    assert_eq!(harness.candidates(), ["你好"]);
    harness.press(character(key::ESCAPE));
    assert_eq!(harness.candidates(), ["你", "妳"]);
}

#[test]
fn a_hint_of_associated_phrases_expands_with_tab() {
    let mut harness = Harness::new(MODEL);
    harness.set(|settings| settings.offers_associated_phrases = true);
    harness.keys(NI);
    assert_eq!(harness.candidates(), ["你好"]);
    assert_eq!(
        harness.session.view().selection_style,
        SelectionStyle::ShiftReturn
    );
    assert!(harness.press(character(key::TAB)));
    assert_eq!(harness.candidates(), ["你好"]);
    assert_eq!(
        harness.session.view().selection_style,
        SelectionStyle::Standard
    );
}

#[test]
fn selection_action_keys_move_the_highlight() {
    for (action, back, forward) in [
        (SelectionAction::Jk, b'j', b'k'),
        (SelectionAction::Hl, b'h', b'l'),
    ] {
        let mut harness = Harness::new(MODEL);
        harness.set(|settings| {
            settings.selection_keys = b"asdfghjkl".to_vec();
            settings.selection_action = action;
        });
        harness.keys(HAO);
        harness.press(character(key::SPACE));
        harness.press(character(forward));
        assert_eq!(harness.highlight(), Some(1));
        harness.press(character(back));
        assert_eq!(harness.highlight(), Some(0));
        assert_eq!(harness.committed, "");
    }
}

#[test]
fn punctuation_without_associated_phrases_does_not_beep() {
    let mut harness = Harness::new("_punctuation_, ， -1.0");
    harness.set(|settings| settings.offers_associated_phrases = true);
    assert!(harness.press(character(b',')));
    assert_eq!(harness.beeps, 0);
}

#[test]
fn number_row_commits_for_layouts_without_number_keys() {
    for layout in [KeyboardLayout::Hsu, KeyboardLayout::ETen26] {
        for digit in b'0'..=b'9' {
            let mut harness = Harness::new(MODEL);
            harness.set(|settings| settings.layout = layout);
            assert!(harness.press(character(digit)));
            assert_eq!(harness.beeps, 0);
            assert_eq!(harness.committed, char::from(digit).to_string());
        }
    }
}

#[test]
fn ctrl_return_commits_braille() {
    for (notation, braille) in [(Notation::Unicode, "⠆⠝⠡⠈⠗⠩⠈"), (Notation::Ascii, "2n*`r%`")]
    {
        let mut harness = Harness::new(MODEL);
        harness.set(|settings| settings.ctrl_enter = Some(OutputForm::Braille(notation)));
        // Punctuation typed at the end would commit the buffer.
        harness.type_from_start(&format!("{NI}{HAO}"));
        harness.press(character(b'<'));
        harness.committed.clear();
        harness.press(ctrl(key::RETURN));
        assert_eq!(harness.committed, braille);
    }
}

#[test]
fn number_candidates_follow_typing_and_backspace() {
    let twelve = ["一十二", "壹拾貳", "XII", "Ⅻ", "ⅻ", "⑫", "〡二\n十單位"];
    let mut harness = Harness::new(MODEL);
    harness.open_feature(3);
    harness.keys("12");
    assert_eq!(harness.text(), "[數字] 12");
    assert_eq!(harness.candidates(), twelve);
    harness.keys(".5");
    assert_eq!(
        harness.candidates(),
        ["一十二點五", "壹拾貳點伍", "〡二〥\n十單位"]
    );
    harness.keys(".");
    assert_eq!(harness.text(), "[數字] 12.5");
    assert_eq!(harness.beeps, 1);
    harness.press(character(key::BACKSPACE));
    harness.press(character(key::BACKSPACE));
    assert_eq!(harness.text(), "[數字] 12");
    assert_eq!(harness.candidates(), twelve);
    harness.press(character(key::BACKSPACE));
    harness.press(character(key::BACKSPACE));
    assert_eq!(harness.text(), "[數字] ");
    assert_eq!(harness.candidates(), [""; 0]);
}

#[test]
fn number_input_stops_at_21_digits() {
    let longest = format!("1{}", "0".repeat(20));
    let mut harness = Harness::new(MODEL);
    harness.open_feature(3);
    harness.keys(&longest);
    assert_eq!(harness.beeps, 0);
    harness.keys("0");
    assert_eq!(harness.beeps, 1);
    assert_eq!(harness.text(), format!("[數字] {longest}"));
    assert_eq!(harness.candidates(), ["一垓", "壹垓", "〡垓單位"]);
}

#[test]
fn dictionary_macros_are_expanded_or_hidden() {
    let mut harness = Harness::new(MODEL);
    harness.type_from_start(JIN_TIAN);
    harness.press(character(key::SPACE));
    assert_eq!(harness.candidates(), ["今天", "民國111年", "今"]);
}

#[test]
fn leaving_hanyu_pinyin_restores_bopomofo_typing() {
    let mut harness = Harness::new(MODEL);
    harness.set(|settings| settings.layout = KeyboardLayout::HanyuPinyin);
    harness.keys("n");
    harness.set(|settings| settings.layout = KeyboardLayout::Standard);
    harness.keys(NI);
    assert_eq!(harness.text(), "你");
}

#[test]
fn a_selected_candidate_is_suggested_in_the_same_context() {
    let mut harness = Harness::new("ㄋㄧˇ 你 -1.0\nㄋㄧˇ 妳 -2.0\nㄐㄧㄣ 今 -1.0");
    harness.keys("rup su3");
    harness.press(named(KeyName::Down));
    assert_eq!(harness.candidates().len(), 2);
    harness.select(1);
    harness.press(character(key::RETURN));
    assert_eq!(harness.committed, "今妳");
    harness.keys("rup su3");
    assert_eq!(harness.text(), "今妳");
    harness.reset();
    harness.keys(NI);
    assert_eq!(harness.text(), "你");
}

const USAGE_MODEL: &str = "\
ㄕˊ 時 -1.0
ㄕˋ 是 -1.0
ㄕˋ 事 -2.0
ㄕˋ 市 -3.0
ㄕˋ-ㄕˊ 事實 -1.0
ㄕˋ-ㄕˊ 適時 -2.0
";

const SHI4: &str = "g4";
const SHI4_SHI2: &str = "g4g6";

fn usage_harness(path: &Path) -> Harness {
    let mut harness = Harness::new(USAGE_MODEL);
    harness.session.set_usage_path(Some(path.to_owned()));
    harness.set(|settings| settings.orders_by_usage = true);
    harness
}

fn offered(harness: &mut Harness, keys: &str) -> Vec<String> {
    harness.type_from_start(keys);
    harness.press(character(key::SPACE));
    let values = harness.candidates();
    harness.press(character(key::ESCAPE));
    values
}

fn pick(harness: &mut Harness, keys: &str, value: &str, times: usize) {
    for _ in 0..times {
        harness.type_from_start(keys);
        harness.press(character(key::SPACE));
        harness.choose(value);
    }
}

#[test]
fn a_frequent_candidate_moves_up_after_its_second_selection() {
    let directory = TemporaryDirectory::new();
    let mut harness = usage_harness(&directory.file());
    assert_eq!(offered(&mut harness, SHI4), ["是", "事", "市"]);
    pick(&mut harness, SHI4, "市", 1);
    assert_eq!(offered(&mut harness, SHI4), ["是", "事", "市"]);
    pick(&mut harness, SHI4, "市", 1);
    assert_eq!(offered(&mut harness, SHI4), ["市", "是", "事"]);
}

#[test]
fn a_higher_count_ranks_first() {
    let directory = TemporaryDirectory::new();
    let mut harness = usage_harness(&directory.file());
    pick(&mut harness, SHI4, "市", 2);
    pick(&mut harness, SHI4, "事", 3);
    assert_eq!(offered(&mut harness, SHI4), ["事", "市", "是"]);
}

#[test]
fn usage_reorders_only_within_the_same_length() {
    let directory = TemporaryDirectory::new();
    let mut harness = usage_harness(&directory.file());
    pick(&mut harness, SHI4, "市", 3);
    assert_eq!(
        offered(&mut harness, SHI4_SHI2),
        ["事實", "適時", "市", "是", "事"]
    );
    pick(&mut harness, SHI4_SHI2, "適時", 2);
    assert_eq!(
        offered(&mut harness, SHI4_SHI2),
        ["適時", "事實", "市", "是", "事"]
    );
}

#[test]
fn usage_counts_survive_a_restart() {
    let directory = TemporaryDirectory::new();
    pick(&mut usage_harness(&directory.file()), SHI4, "市", 2);
    let mut restarted = usage_harness(&directory.file());
    assert_eq!(offered(&mut restarted, SHI4), ["市", "是", "事"]);
}

#[test]
fn disabled_usage_ordering_neither_reorders_nor_records() {
    let directory = TemporaryDirectory::new();
    let mut harness = usage_harness(&directory.file());
    pick(&mut harness, SHI4, "市", 2);
    harness.set(|settings| settings.orders_by_usage = false);
    assert_eq!(offered(&mut harness, SHI4), ["是", "事", "市"]);
    pick(&mut harness, SHI4, "事", 3);
    harness.set(|settings| settings.orders_by_usage = true);
    assert_eq!(offered(&mut harness, SHI4), ["市", "是", "事"]);
}

#[test]
fn tab_cycling_is_not_recorded() {
    let directory = TemporaryDirectory::new();
    let mut harness = usage_harness(&directory.file());
    for _ in 0..4 {
        harness.type_from_start(SHI4);
        harness.press(character(key::TAB));
    }
    assert!(!directory.file().exists());
}

#[test]
fn deleting_the_usage_file_clears_the_counts() {
    let directory = TemporaryDirectory::new();
    let mut harness = usage_harness(&directory.file());
    pick(&mut harness, SHI4, "市", 5);
    std::fs::remove_file(directory.file()).unwrap();
    pick(&mut harness, SHI4, "事", 1);
    assert_eq!(offered(&mut harness, SHI4), ["是", "事", "市"]);
}

// F1: a new list starts at its first item, and returning restores the highlight.
#[test]
fn a_new_list_starts_at_its_first_item() {
    let mut harness = Harness::new(&format!("{MODEL}ㄋㄧˇ-ㄏㄠˇ 妳好 -2.0"));
    harness.type_from_start(&format!("{NI}{HAO}"));
    harness.press(character(key::SPACE));
    harness.press(named(KeyName::Right));
    assert_eq!(harness.highlight(), Some(1));
    harness.press(character(b'+'));
    assert_eq!(harness.candidates(), ["Boost", "Cancel"]);
    assert_eq!(harness.highlight(), Some(0));
}

#[test]
fn returning_to_a_list_restores_its_highlight() {
    let mut harness = Harness::new(MODEL);
    harness.type_from_start(NI);
    harness.press(character(key::SPACE));
    harness.press(named(KeyName::Right));
    harness.press(shift(key::RETURN));
    harness.press(character(key::ESCAPE));
    assert_eq!(harness.highlight(), Some(1));
    harness.press(character(key::RETURN));
    harness.press(character(key::SPACE));
    assert_eq!(harness.highlight(), Some(0));
}

// F2
#[test]
fn shifted_digits_select_from_the_highlighted_page() {
    let mut harness = Harness::new(MODEL);
    harness.open_feature(2);
    let dates = harness.candidates();
    harness.press(named(KeyName::PageDown));
    harness.press(shift(b'2'));
    assert_eq!(harness.committed, dates[10]);
}

#[test]
fn shifted_digits_of_follow_ups_and_number_input_use_the_page() {
    let mut harness = Harness::new(MODEL);
    harness.set(|settings| settings.page_size = 4);
    harness.open_feature(3);
    harness.keys("12");
    harness.press(named(KeyName::PageDown));
    harness.press(shift(b'!'));
    assert_eq!(harness.committed, "ⅻ");
}

// F3
#[test]
fn reset_in_an_input_mode_commits_nothing() {
    for (number, typed) in [(3, "123"), (4, "a")] {
        let mut harness = Harness::new(MODEL);
        harness.open_feature(number);
        harness.keys(typed);
        harness.reset();
        assert_eq!(harness.committed, "");
        assert!(harness.is_blank());
    }
}

// F4
#[test]
fn a_second_backtick_opens_the_feature_menu_without_the_punctuation() {
    let mut harness = Harness::new(MODEL);
    harness.keys(NI);
    harness.keys("``");
    assert_eq!(harness.committed, "你");
    assert_eq!(harness.candidates().len(), 4);
    assert_eq!(harness.text(), "");
    harness.press(character(key::ESCAPE));
    harness.keys(NI);
    assert_eq!(harness.text(), "你");
}

#[test]
fn a_letter_narrows_the_punctuation_list() {
    let mut harness = Harness::new(MODEL);
    harness.keys("`");
    assert_eq!(harness.candidates(), ["，", "。"]);
    harness.keys("a");
    assert_eq!(harness.text(), "甲");
    assert_eq!(harness.candidates(), [""; 0]);
}

#[test]
fn cancelling_the_punctuation_list_removes_what_it_inserted() {
    let mut harness = Harness::new(MODEL);
    harness.keys(NI);
    harness.keys("`");
    harness.press(character(key::ESCAPE));
    assert_eq!(harness.text(), "你");
}

// F5
#[test]
fn confirming_or_cancelling_a_phrase_menu_keeps_the_original_cursor() {
    for answer in [0, 1] {
        let mut harness = Harness::new(MODEL);
        harness.set(|settings| settings.moves_cursor_after_selection = true);
        harness.keys(&format!("{NI}{HAO}"));
        harness.press(character(key::SPACE));
        harness.press(character(b'+'));
        harness.select(answer);
        if answer == 1 {
            assert_eq!(harness.candidates()[0], "你好");
            harness.press(character(key::ESCAPE));
        }
        assert_eq!(harness.text(), "你好");
        assert_eq!(harness.cursor(), "你好".len());
        assert_eq!(harness.candidates(), [""; 0]);
    }
}

#[test]
fn a_phrase_menu_boosts_or_excludes() {
    for (code, boosts) in [(b'+', true), (b'-', false)] {
        let mut harness = Harness::new(MODEL);
        harness.type_from_start(&format!("{NI}{HAO}"));
        harness.press(character(key::SPACE));
        harness.press(character(code));
        harness.press(character(key::RETURN));
        let reading = "ㄋㄧˇ-ㄏㄠˇ".to_owned();
        let phrase = "你好".to_owned();
        let expected = if boosts {
            Effect::AddUserPhrase { reading, phrase }
        } else {
            Effect::ExcludeUserPhrase { reading, phrase }
        };
        assert!(harness.effects.contains(&expected));
    }
}

// F6
#[test]
fn looking_up_a_marked_phrase_without_dictionaries_beeps() {
    let mut harness = Harness::new(MODEL);
    harness.keys(&format!("{NI}{NI}"));
    for _ in 0..2 {
        harness.press(Key {
            shift: true,
            ..named(KeyName::Left)
        });
    }
    harness.press(character(b'?'));
    assert_eq!(harness.beeps, 1);
    assert_eq!(harness.session.view().mark, Some(0..6));
    assert_eq!(harness.candidates(), [""; 0]);
}

#[test]
fn a_dictionary_service_looks_up_and_returns() {
    let mut harness = Harness::new(MODEL);
    harness
        .session
        .set_services(vec!["A".to_owned(), "B".to_owned()]);
    harness.type_from_start(NI);
    harness.press(character(key::SPACE));
    harness.press(named(KeyName::Right));
    harness.press(character(b'?'));
    assert_eq!(harness.candidates(), ["A", "B"]);
    harness.select(1);
    assert!(harness.effects.contains(&Effect::LookUp {
        service: 1,
        phrase: "妳".to_owned(),
    }));
    assert_eq!(harness.candidates(), ["你", "妳"]);
    assert_eq!(harness.highlight(), Some(1));
}

#[test]
fn feature_input_modes_commit_their_choice() {
    let mut harness = Harness::new(MODEL);
    harness.open_feature(1);
    assert_eq!(harness.text(), "[Big5碼] ");
    harness.keys("A440");
    assert_eq!(harness.committed, "一");
    assert!(harness.is_blank());
    harness.committed.clear();
    harness.open_feature(4);
    harness.keys("a");
    assert_eq!(harness.candidates()[0], "あ");
    harness.select(0);
    assert_eq!(harness.committed, "あ");
}

#[test]
fn plain_bopomofo_lists_candidates_and_commits_the_choice() {
    let mut harness = Harness::new(MODEL);
    harness.set(|settings| settings.typing_mode = TypingMode::PlainBopomofo);
    harness.keys(NI);
    assert_eq!(harness.candidates(), ["你", "妳"]);
    harness.keys("2");
    assert_eq!(harness.committed, "妳");
    harness.keys(NI);
    harness.keys("c");
    assert_eq!(harness.committed, "妳你");
    harness.press(character(key::ESCAPE));
    assert!(harness.is_blank());
}

#[test]
fn a_click_outside_the_list_does_nothing() {
    let mut harness = Harness::new(MODEL);
    harness.keys(HAO);
    harness.press(character(key::SPACE));
    harness.effects.clear();
    harness.select(2);
    assert_eq!(harness.effects, []);
    assert_eq!(harness.candidates().len(), 2);
}

#[test]
fn shift_return_while_composing_offers_phrases_and_escape_returns() {
    let mut harness = Harness::new(MODEL);
    harness.keys(NI);
    harness.press(shift(key::RETURN));
    assert_eq!(harness.candidates(), ["你好"]);
    harness.press(character(key::ESCAPE));
    assert_eq!(harness.candidates(), [""; 0]);
    assert_eq!(harness.text(), "你");
}

#[test]
fn a_key_typed_over_a_hint_dismisses_it() {
    let mut harness = Harness::new(MODEL);
    harness.set(|settings| settings.offers_associated_phrases = true);
    harness.keys(NI);
    harness.keys("c");
    assert_eq!(harness.candidates(), [""; 0]);
    assert_eq!(harness.text(), "你ㄏ");
}

#[test]
fn plain_bopomofo_offers_follow_ups_after_a_word() {
    let mut harness = Harness::new(MODEL);
    harness.set(|settings| {
        settings.typing_mode = TypingMode::PlainBopomofo;
        settings.offers_associated_phrases = true;
    });
    harness.keys(NI);
    harness.keys("1");
    assert_eq!(harness.committed, "你");
    assert_eq!(harness.candidates(), ["好"]);
    assert_eq!(
        harness.session.view().selection_style,
        SelectionStyle::ShiftDigits
    );
    harness.press(shift(b'!'));
    assert_eq!(harness.committed, "你好");
}

#[test]
fn typing_over_follow_ups_dismisses_them() {
    let mut harness = Harness::new(MODEL);
    harness.set(|settings| {
        settings.typing_mode = TypingMode::PlainBopomofo;
        settings.offers_associated_phrases = true;
    });
    harness.keys(NI);
    harness.keys("1");
    harness.keys("c");
    assert_eq!(harness.candidates(), [""; 0]);
    assert_eq!(harness.text(), "ㄏ");
    assert_eq!(harness.committed, "你");
}

#[test]
fn leaving_the_feature_menu_or_the_dates_shows_nothing() {
    for open_dates in [false, true] {
        let mut harness = Harness::new(MODEL);
        harness.press(ctrl(b'\\'));
        if open_dates {
            harness.keys("2");
        }
        harness.press(character(key::ESCAPE));
        assert!(harness.is_blank());
        assert_eq!(harness.committed, "");
    }
}

#[test]
fn cancelling_services_over_a_marking_returns_to_it() {
    let mut harness = Harness::new(MODEL);
    harness.session.set_services(vec!["A".to_owned()]);
    harness.keys(&format!("{NI}{NI}"));
    for _ in 0..2 {
        harness.press(Key {
            shift: true,
            ..named(KeyName::Left)
        });
    }
    harness.press(character(b'?'));
    assert_eq!(harness.candidates(), ["A"]);
    harness.press(character(key::ESCAPE));
    assert_eq!(harness.session.view().mark, Some(0..6));
}

#[test]
fn ctrl_return_without_an_output_form_is_left_to_the_application() {
    let mut harness = Harness::new(MODEL);
    harness.keys(NI);
    assert!(!harness.press(ctrl(key::RETURN)));
    assert_eq!(harness.text(), "你");
}

#[test]
fn a_ctrl_combination_that_types_nothing_is_left_to_the_application() {
    const CTRL_C: u8 = 3;
    let mut harness = Harness::new(MODEL);
    harness.keys(NI);
    for code in [CTRL_C, b'c'] {
        assert!(!harness.press(ctrl(code)));
        assert_eq!(harness.text(), "你");
    }
    assert!(!harness.effects.contains(&Effect::Beep));
}

#[test]
fn the_tooltip_names_the_readings_around_a_cursor_inside_a_character() {
    let mut harness = Harness::new(&format!("{MODEL}ㄋㄧˇ-ㄏㄠˇ 👋 -0.5"));
    harness.keys(&format!("{NI}{HAO}"));
    harness.press(named(KeyName::Left));
    assert_eq!(harness.tooltip(), "between ㄋㄧˇ and ㄏㄠˇ");
}

// F7
#[test]
fn reset_in_the_punctuation_list_commits_only_what_was_composed() {
    for (composed, typing_mode, committed) in [
        (NI, TypingMode::McBopomofo, "你"),
        ("", TypingMode::McBopomofo, ""),
        ("", TypingMode::PlainBopomofo, ""),
    ] {
        let mut harness = Harness::new(MODEL);
        harness.set(|settings| settings.typing_mode = typing_mode);
        harness.keys(composed);
        harness.keys("`");
        assert_eq!(harness.candidates(), ["，", "。"]);
        harness.reset();
        assert_eq!(harness.committed, committed);
        assert!(harness.is_blank());
    }
}

// F8
#[test]
fn space_does_not_commit_an_unfinished_reading() {
    for (space_chooses, key) in [(true, shift(key::SPACE)), (false, ctrl(key::SPACE))] {
        let mut harness = Harness::new(MODEL);
        harness.set(|settings| settings.space_chooses_candidates = space_chooses);
        harness.keys(NI);
        harness.keys("c");
        assert!(harness.press(key));
        assert_eq!(harness.beeps, 1);
        assert_eq!(harness.committed, "");
        assert_eq!(harness.text(), "你ㄏ");
    }
}

// F9
#[test]
fn an_unasked_hint_that_finds_nothing_does_not_beep() {
    let mut harness = Harness::new(&format!("{MODEL}ㄋㄧˇ-ㄏㄠˇ 👋 -0.5"));
    harness.set(|settings| settings.offers_associated_phrases = true);
    harness.keys(&format!("{NI}{HAO}"));
    assert_eq!(harness.text(), "👋");
    assert_eq!(harness.beeps, 0);
}

// F10
#[test]
fn looking_up_a_candidate_without_dictionaries_beeps() {
    let mut harness = Harness::new(MODEL);
    harness.type_from_start(NI);
    harness.press(character(key::SPACE));
    harness.press(character(b'?'));
    assert_eq!(harness.beeps, 1);
    assert_eq!(harness.candidates(), ["你", "妳"]);
    harness.reset();
    harness.keys("`");
    harness.press(character(b'?'));
    assert_eq!(harness.beeps, 1);
}

/// Symbols under every kind of reading, and words for the conditions on them.
const SYMBOLS: &str = "\
_half_punctuation_! ! -1.0
_half_punctuation_! ！ -1.0
_half_punctuation_@ ＠ -1.0
_half_punctuation_@ @ -2.0
_punctuation_< 〈 -2.0
_punctuation_> 。 -1.0
_ctrl_punctuation_, 、 -1.0
_numpad_5 ５ -1.0
_letter_A A -0.5
_letter_A Ａ -1.0
_letter_A ａ -2.0
ㄇㄚ 一二三四五六七八 -1.0
ㄇㄚˇ 一二三四五六七八九 -1.0
";

fn symbol_model() -> String {
    format!("{MODEL}{SYMBOLS}")
}

fn number_pad(code: u8) -> Key {
    Key {
        from_number_pad: true,
        ..character(code)
    }
}

fn shifted(name: KeyName) -> Key {
    Key {
        shift: true,
        ..named(name)
    }
}

/// A word list of ten words, four to a page.
fn paging_harness(vertical_window: bool) -> Harness {
    let words: Vec<String> = (0..10)
        .map(|index| format!("ㄋㄧˇ {index}字 -{index}.5"))
        .collect();
    let mut harness = Harness::new(&words.join("\n"));
    harness.set(|settings| {
        settings.page_size = 4;
        settings.vertical_window = vertical_window;
    });
    harness.keys(NI);
    harness.press(named(KeyName::Down));
    harness
}

#[test]
fn the_highlight_moves_by_item_and_page_in_either_direction() {
    use KeyName::{Down, End, Home, Left, PageDown, PageUp, Right, Up};
    for (vertical_window, [previous, next, previous_page, next_page]) in [
        (false, [Left, Right, Up, Down]),
        (true, [Up, Down, Left, Right]),
    ] {
        let mut harness = paging_harness(vertical_window);
        for (step, (key, highlight)) in [
            (next, 1),
            (previous, 0),
            (previous, 9),
            (next, 0),
            (previous_page, 8),
            (next_page, 0),
            (next_page, 4),
            (next, 5),
            (next_page, 8),
            (previous_page, 4),
            (PageDown, 8),
            (PageUp, 4),
            (End, 9),
            (Home, 0),
        ]
        .into_iter()
        .enumerate()
        {
            harness.press(named(key));
            assert_eq!(harness.highlight(), Some(highlight), "step {step}");
        }
        harness.press(character(key::SPACE));
        assert_eq!(harness.highlight(), Some(4));
        // The last page has two items.
        harness.press(named(End));
        harness.press(character(b'3'));
        assert_eq!(harness.candidates().len(), 10);
        harness.press(named(Home));
        harness.press(named(PageDown));
        harness.press(named(next));
        harness.press(character(b'2'));
        assert_eq!(harness.text(), "5字");
    }
}

#[test]
fn a_word_too_long_for_a_row_makes_the_list_vertical() {
    for (typed, is_forced) in [("a8 ", false), ("a83", true)] {
        let model = format!("{}ㄇㄚ 媽 -2.0\nㄇㄚˇ 馬 -2.0\n", symbol_model());
        let mut harness = Harness::new(&model);
        harness.keys(typed);
        harness.press(named(KeyName::Down));
        assert_eq!(harness.session.view().force_vertical, is_forced);
        harness.press(named(KeyName::Down));
        assert_eq!(harness.highlight(), Some(usize::from(is_forced)));
    }
}

#[test]
fn plain_bopomofo_selects_and_types_only_keys_that_start_new_input() {
    for (key, committed) in [
        (character(b'c'), "你"),
        (character(b'>'), "你。"),
        (character(b'A'), "你A"),
        (character(b'B'), ""),
        (character(b'^'), ""),
        (character(key::TAB), ""),
        (named(KeyName::Other), ""),
    ] {
        let mut harness = Harness::new(&symbol_model());
        harness.set(|settings| settings.typing_mode = TypingMode::PlainBopomofo);
        harness.keys(NI);
        assert!(harness.press(key));
        // 。 is the only word of its key, so it is committed right away.
        assert_eq!(harness.committed, committed, "{key:?}");
    }
    for (typing_mode, keys) in [
        (TypingMode::McBopomofo, "c<`a"),
        (TypingMode::PlainBopomofo, ""),
    ] {
        let mut harness = Harness::new(&symbol_model());
        harness.set(|settings| settings.typing_mode = typing_mode);
        harness.keys(NI);
        if typing_mode == TypingMode::McBopomofo {
            harness.press(named(KeyName::Down));
        }
        harness.keys(keys);
        assert_eq!(harness.candidates(), ["你", "妳"]);
    }
    let mut harness = Harness::new(&symbol_model());
    harness.set(|settings| settings.typing_mode = TypingMode::PlainBopomofo);
    harness.keys("`c");
    assert_eq!(harness.candidates(), ["，", "。"]);
    assert_eq!(harness.committed, "");
}

#[test]
fn an_expanded_phrase_list_is_typed_over_or_selected_from() {
    let expanded = || {
        let mut harness = Harness::new(MODEL);
        harness.set(|settings| settings.offers_associated_phrases = true);
        harness.keys(HAO);
        assert_eq!(harness.candidates(), ["好人"]);
        harness.press(character(key::TAB));
        assert_eq!(harness.candidates(), ["好人", "好看"]);
        harness
    };
    let mut harness = expanded();
    assert!(harness.press(Key {
        shift: true,
        ..character(key::TAB)
    }));
    assert_eq!(harness.candidates(), ["好人", "好看"]);
    assert_eq!(harness.beeps, 0);
    harness.keys("c");
    assert_eq!(
        (harness.text(), harness.candidates().len()),
        ("好ㄏ".to_owned(), 0)
    );

    let mut harness = expanded();
    assert!(harness.press(character(key::DELETE)));
    assert_eq!(harness.beeps, 1);
    assert_eq!(harness.text(), "好");

    let mut harness = expanded();
    harness.press(character(b'2'));
    assert_eq!(harness.text(), "好看");

    // Shift+Return takes the phrase of a hint without expanding it.
    let mut harness = Harness::new(MODEL);
    harness.set(|settings| settings.offers_associated_phrases = true);
    harness.keys(NI);
    harness.press(shift(key::RETURN));
    assert_eq!(harness.text(), "你好");
}

#[test]
fn follow_ups_ignore_a_shifted_key_and_take_a_symbol() {
    let mut harness = Harness::new(MODEL);
    harness.set(|settings| {
        settings.typing_mode = TypingMode::PlainBopomofo;
        settings.offers_associated_phrases = true;
    });
    harness.keys(NI);
    harness.keys("1");
    assert!(harness.press(Key {
        shift: true,
        ..character(key::TAB)
    }));
    assert_eq!(harness.candidates(), ["好"]);
    harness.press(shift(b'1'));
    assert_eq!(harness.committed, "你好");
}

#[test]
fn a_symbol_is_typed_by_the_key_that_stands_for_it() {
    // (composes uppercase letters, the key, what follows 你, what is committed)
    for (composes, key, text, committed) in [
        (false, character(b'A'), "", "你A"),
        (true, character(b'A'), "", "你A"),
        (false, number_pad(b'5'), "你５", ""),
        (false, ctrl(b','), "", "你、"),
        (false, character(b'<'), "", "你，"),
    ] {
        let mut harness = Harness::new(&symbol_model());
        harness.set(|settings| settings.composes_uppercase_letters = composes);
        harness.keys(NI);
        assert!(harness.press(key));
        assert_eq!(
            (harness.text(), &*harness.committed),
            (text.to_owned(), committed)
        );
    }
    // With nothing composed, the number pad is left to the application.
    let mut harness = Harness::new(&symbol_model());
    assert!(!harness.press(number_pad(b'5')));
    assert!(harness.press(character(b'A')));
    assert_eq!(harness.committed, "A");
    assert!(harness.is_blank());
}

#[test]
fn a_digit_is_typed_only_without_an_unfinished_reading() {
    let mut harness = Harness::new(MODEL);
    harness.set(|settings| settings.layout = KeyboardLayout::Hsu);
    harness.keys("n");
    let reading = harness.text();
    harness.keys("1");
    assert_eq!((harness.beeps, harness.text()), (1, reading));
    assert_eq!(harness.committed, "");
}

#[test]
fn half_width_punctuation_passes_through_only_when_nothing_depends_on_it() {
    // (mode, cycles, composed before, key, consumed, committed)
    use TypingMode::{McBopomofo, PlainBopomofo};
    for (typing_mode, cycles, composed, code, consumed, committed) in [
        (McBopomofo, false, "", b'!', false, ""),
        (McBopomofo, false, "", b'@', true, "＠"),
        (McBopomofo, false, NI, b'!', true, "你!"),
        (McBopomofo, true, "", b'!', true, ""),
        (PlainBopomofo, false, "", b'@', true, ""),
    ] {
        let mut harness = Harness::new(&symbol_model());
        harness.set(|settings| {
            settings.half_width_punctuation = true;
            settings.typing_mode = typing_mode;
            settings.repeated_punctuation_cycles = cycles;
        });
        harness.keys(composed);
        assert_eq!(
            harness.press(character(code)),
            consumed,
            "{typing_mode:?} {code}"
        );
        assert_eq!(harness.committed, committed);
    }
}

#[test]
fn repeated_punctuation_cycles_in_place_only_when_asked_to() {
    for (cycles, key, text) in [
        (false, b'<', "，，你"),
        (true, b'<', "〈你"),
        (true, b'>', "。。你"),
    ] {
        let mut harness = Harness::new(&symbol_model());
        harness.set(|settings| settings.repeated_punctuation_cycles = cycles);
        harness.type_from_start(NI);
        harness.keys(std::str::from_utf8(&[key, key]).unwrap());
        assert_eq!(harness.text(), text);
        assert_eq!(harness.cursor(), text.len() - "你".len());
        assert_eq!(harness.beeps, 0);
    }
}

#[test]
fn tab_cycles_candidates_both_ways_and_beeps_where_it_cannot() {
    let mut harness = Harness::new(&format!("{MODEL}ㄋㄧˇ 擬 -3.0\n"));
    harness.type_from_start(NI);
    let back = Key {
        shift: true,
        ..character(key::TAB)
    };
    for (key, text) in [
        (character(key::TAB), "妳"),
        (character(key::TAB), "擬"),
        (back, "妳"),
    ] {
        assert!(harness.press(key));
        assert_eq!(harness.text(), text);
    }
    assert_eq!(harness.beeps, 0);
    harness.keys("c");
    harness.press(character(key::TAB));
    assert_eq!(harness.beeps, 1);
    harness.press(character(key::BACKSPACE));
    harness.press(shifted(KeyName::End));
    harness.press(character(key::TAB));
    assert_eq!(harness.beeps, 2);
    assert!(harness.session.view().mark.is_some());
}

#[test]
fn editing_keys_move_delete_and_insert_at_the_cursor() {
    let mut harness = Harness::new(MODEL);
    harness.type_from_start(&format!("{NI}{NI}"));
    for (key, text, cursor) in [
        (named(KeyName::Right), "你你", 3),
        (named(KeyName::End), "你你", 6),
        (named(KeyName::Home), "你你", 0),
        (character(key::DELETE), "你", 0),
        (shift(key::SPACE), " 你", 1),
    ] {
        harness.press(key);
        assert_eq!(
            (harness.text(), harness.cursor()),
            (text.to_owned(), cursor)
        );
    }
    assert_eq!((harness.beeps, &*harness.committed), (0, ""));
    harness.press(named(KeyName::End));
    harness.press(shift(key::SPACE));
    assert_eq!(harness.committed, " 你 ");
    // An unfinished reading loses its last symbol to Backspace only.
    harness.keys("su");
    harness.press(character(key::DELETE));
    assert_eq!((harness.beeps, harness.text()), (1, "ㄋㄧ".to_owned()));
    harness.press(character(key::BACKSPACE));
    assert_eq!((harness.beeps, harness.text()), (1, "ㄋ".to_owned()));
}

#[test]
fn either_deletion_key_removes_a_tone_typed_on_its_own() {
    for deletion in [key::BACKSPACE, key::DELETE] {
        let mut harness = Harness::new(MODEL);
        harness.keys("3");
        assert_eq!(harness.text(), "ˇ");
        harness.press(character(deletion));
        assert_eq!((harness.beeps, harness.text()), (0, String::new()));
    }
}

#[test]
fn opening_candidates_steps_back_from_the_end_only_when_the_cursor_follows() {
    for (moves_cursor, at_end, cursor) in [
        (true, true, 3),
        (false, true, 6),
        (true, false, 0),
        (false, false, 0),
    ] {
        let mut harness = Harness::new(MODEL);
        harness.set(|settings| {
            settings.selects_after_cursor = true;
            settings.moves_cursor_after_selection = moves_cursor;
        });
        harness.type_from_start(&format!("{NI}{NI}"));
        if at_end {
            harness.press(named(KeyName::End));
        }
        harness.press(character(key::SPACE));
        assert_eq!(harness.cursor(), cursor, "{moves_cursor} {at_end}");
    }
}

#[test]
fn accepting_a_marking_made_backwards_from_the_end_returns_there() {
    // (moves to the start of the marking, direction of marking, cursor after)
    for (keys, mark, cursor) in [
        (&[][..], KeyName::Left, 9),
        (&[KeyName::Home][..], KeyName::Right, 6),
        (&[KeyName::Left][..], KeyName::Left, 0),
    ] {
        let mut harness = Harness::new(MODEL);
        harness.keys(&format!("{NI}{NI}{NI}"));
        for &key in keys {
            harness.press(named(key));
        }
        harness.press(shifted(mark));
        harness.press(shifted(mark));
        harness.press(character(key::RETURN));
        assert_eq!(harness.cursor(), cursor);
        assert_eq!(harness.beeps, 0);
    }
}

#[test]
fn keys_without_a_meaning_beep_while_composing_but_not_while_marking() {
    let ignored = [named(KeyName::PageUp), number_pad(0), character(b'^')];
    let mut harness = Harness::new(MODEL);
    for key in ignored {
        assert!(!harness.press(key));
    }
    harness.keys(NI);
    for key in ignored {
        assert!(harness.press(key));
    }
    assert_eq!(harness.beeps, 3);
    harness.press(shifted(KeyName::Left));
    for key in ignored {
        assert!(harness.press(key));
    }
    assert_eq!(harness.beeps, 3);
    assert_eq!(harness.session.view().mark, Some(0..3));
    // A marking cannot be continued into phrases.
    harness.press(shift(key::RETURN));
    assert_eq!(harness.beeps, 4);
    assert_eq!(harness.candidates(), [""; 0]);
}

#[test]
fn only_a_phrase_shown_as_the_dictionary_has_it_can_be_edited() {
    let mut harness = Harness::new(&symbol_model());
    harness.session.set_services(vec!["A".to_owned()]);
    harness.type_from_start(JIN_TIAN);
    harness.press(character(key::SPACE));
    for (highlight, is_editable) in [(1, false), (2, false), (0, true)] {
        harness.press(named(KeyName::Home));
        for _ in 0..highlight {
            harness.press(named(KeyName::Right));
        }
        harness.press(character(b'='));
        assert_eq!(
            harness.candidates()[0] == "Boost",
            is_editable,
            "{highlight}"
        );
    }
    // A symbol has no reading to look up.
    harness.reset();
    harness.type_from_start(NI);
    harness.keys("<");
    harness.press(named(KeyName::Home));
    harness.press(character(key::SPACE));
    assert_eq!(harness.candidates(), ["，", "〈"]);
    harness.press(character(b'?'));
    assert_eq!(harness.candidates(), ["，", "〈"]);
    assert_eq!(harness.beeps, 0);
}

#[test]
fn a_symbol_of_the_number_pad_can_be_neither_looked_up_nor_edited() {
    let model = format!("{}_numpad_- － -1.0\n_numpad_- - -2.0\n", symbol_model());
    let mut harness = Harness::new(&model);
    harness.session.set_services(vec!["A".to_owned()]);
    // The number pad types only into a composition.
    harness.keys(NI);
    harness.press(number_pad(b'-'));
    harness.press(character(key::SPACE));
    for &code in b"?+-" {
        harness.press(character(code));
        assert_eq!(harness.candidates(), ["－", "-"], "{}", char::from(code));
    }
    assert_eq!(harness.beeps, 0);
}

#[test]
fn a_list_shows_the_hint_and_tooltip_of_what_is_below_it() {
    let mut harness = Harness::new(MODEL);
    harness.session.set_services(vec!["A".to_owned()]);
    harness.annotator = Some(Annotator::default());
    harness.set(|settings| settings.font_annotation = true);
    harness.keys(NI);
    harness.press(shift(key::RETURN));
    let view = harness.session.view();
    assert_eq!(
        (view.hint, view.tooltip, view.force_vertical),
        ("你", "annotated", false)
    );
    harness.press(character(key::ESCAPE));
    harness.press(character(key::SPACE));
    harness.press(shift(key::RETURN));
    let view = harness.session.view();
    assert_eq!((view.hint, view.tooltip), ("你", ""));
    harness.press(character(key::ESCAPE));
    harness.press(character(b'?'));
    let view = harness.session.view();
    assert_eq!((view.tooltip, view.force_vertical), ("", true));
    assert_eq!(view.selection_style, SelectionStyle::Standard);

    harness.reset();
    harness.set(|settings| settings.font_annotation = false);
    harness.type_from_start(&format!("{NI}{HAO}"));
    for (code, prompt) in [(b'+', "Boost?"), (b'-', "Exclude?")] {
        harness.press(character(key::SPACE));
        harness.press(character(code));
        assert_eq!(harness.tooltip(), prompt);
        harness.press(character(key::ESCAPE));
        harness.press(character(key::ESCAPE));
    }
    harness.press(named(KeyName::End));
    harness.press(shifted(KeyName::Left));
    harness.press(shifted(KeyName::Left));
    harness.press(character(b'?'));
    assert_eq!(harness.tooltip(), "exists");
}

#[test]
fn the_tooltip_joins_the_cursor_position_and_the_annotation() {
    let mut harness = Harness::new(&format!("{MODEL}ㄋㄧˇ-ㄏㄠˇ 👋 -0.5"));
    harness.annotator = Some(Annotator::default());
    harness.set(|settings| settings.font_annotation = true);
    harness.keys(&format!("{NI}{NI}{HAO}"));
    harness.press(named(KeyName::Left));
    assert_eq!(harness.tooltip(), "between ㄋㄧˇ and ㄏㄠˇ / annotated");
}

#[test]
fn number_input_keeps_the_highlight_while_the_list_reaches_it() {
    // "12.5" has three candidates.
    for (highlight, after) in [(2, 2), (3, 0)] {
        let mut harness = Harness::new(MODEL);
        harness.open_feature(3);
        harness.keys("12.");
        for _ in 0..highlight {
            harness.press(named(KeyName::Down));
            harness.press(named(KeyName::Up));
            harness.press(named(KeyName::Down));
        }
        assert_eq!(harness.highlight(), Some(highlight));
        harness.keys("5");
        assert_eq!(harness.highlight(), Some(after));
        assert_eq!(harness.cursor(), harness.text().len());
    }
    let mut harness = Harness::new(MODEL);
    harness.open_feature(3);
    harness.keys("12");
    let numbers = harness.candidates();
    harness.press(shift(b'@'));
    assert_eq!(harness.committed, numbers[1]);
}

#[test]
fn ctrl_backslash_leaves_a_big5_code_for_the_feature_menu() {
    let mut harness = Harness::new(MODEL);
    harness.open_feature(1);
    harness.keys("A4");
    harness.press(ctrl(b'\\'));
    assert_eq!(harness.candidates().len(), 4);
}

#[test]
fn configuring_redraws_only_when_a_reading_is_dropped() {
    let mut harness = Harness::new(MODEL);
    harness.set(|settings| settings.page_size = 5);
    assert_eq!(harness.effects, []);
    harness.keys("su");
    harness.effects.clear();
    harness.set(|settings| settings.page_size = 6);
    assert_eq!(harness.effects, []);
    harness.set(|settings| settings.layout = KeyboardLayout::HanyuPinyin);
    assert_eq!(harness.effects, [Effect::ClearUi, Effect::Redraw]);
    assert!(harness.is_blank());
}

#[test]
fn a_usage_count_that_cannot_be_saved_is_reported() {
    let directory = TemporaryDirectory::new();
    for (path, is_reported) in [
        (directory.file(), false),
        (directory.path().to_owned(), true),
    ] {
        let mut harness = usage_harness(&path);
        pick(&mut harness, SHI4, "市", 1);
        assert_eq!(
            harness.effects.contains(&Effect::UsageNotSaved),
            is_reported
        );
    }
}

#[test]
fn return_takes_the_highlighted_item_and_shift_asks_for_phrases_of_words_only() {
    for (typing_mode, keys, key, text, committed) in [
        (TypingMode::McBopomofo, NI, character(key::RETURN), "妳", ""),
        (TypingMode::McBopomofo, "`", shift(key::RETURN), "。", ""),
        (TypingMode::PlainBopomofo, NI, shift(key::RETURN), "", "妳"),
    ] {
        let mut harness = Harness::new(MODEL);
        harness.set(|settings| settings.typing_mode = typing_mode);
        harness.keys(keys);
        if typing_mode == TypingMode::McBopomofo && keys == NI {
            harness.press(named(KeyName::Down));
        }
        harness.press(named(KeyName::Right));
        harness.press(key);
        assert_eq!(
            (harness.text(), &*harness.committed),
            (text.to_owned(), committed)
        );
    }
    let mut harness = Harness::new(MODEL);
    harness.set(|settings| settings.typing_mode = TypingMode::PlainBopomofo);
    harness.keys(NI);
    harness.press(character(b'+'));
    assert_eq!(harness.candidates(), ["你", "妳"]);
}

#[test]
fn only_shift_return_takes_a_hint_and_asking_beeps_only_without_phrases() {
    for (key, text, committed) in [
        (character(key::RETURN), "", "你"),
        (shift(b'1'), "你", ""),
        (shift(key::RETURN), "你好", ""),
    ] {
        let mut harness = Harness::new(MODEL);
        harness.set(|settings| settings.offers_associated_phrases = true);
        harness.keys(NI);
        harness.press(key);
        assert_eq!(
            (harness.text(), &*harness.committed),
            (text.to_owned(), committed)
        );
    }
    for (typed, beeps) in [(NI, 0), (JIN_TIAN, 1)] {
        let mut harness = Harness::new(MODEL);
        harness.keys(typed);
        harness.press(shift(key::RETURN));
        assert_eq!(harness.beeps, beeps);
    }
}
