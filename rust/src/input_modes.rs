//! The input modes that collect typed text of their own: a Big5 code, a number,
//! and Latin text to transliterate into other scripts.

use crate::code_page;
use crate::dictionary::Dictionary;
use crate::icu::{Timestamp, Transliterator};
use crate::numbers;

const ESCAPE: u8 = 0x1B;
const BACKSPACE: u8 = 0x08;
const DELETE: u8 = 0x7F;

const BIG5_CODE_LENGTH: usize = 4;
/// Digits and the point are refused once the number is longer than this.
const NUMBER_LENGTH_LIMIT: usize = 20;
/// Characters are refused once the text is longer than this.
const TRANSLITERATED_LENGTH_LIMIT: usize = 100;
/// The keys that select the candidates of a transliteration, in their order.
const SELECTION_KEYS: &[u8] = b"!@#$%^&*()";

const TRANSFORMS: [&str; 9] = [
    "Latin-Hiragana",
    "Latin-Katakana",
    "Latin-Hangul",
    "Latin-Thai",
    "Latin-Greek",
    "Latin-Cyrillic",
    "Latin-Arabic",
    "Latin-Hebrew",
    "Latin-Devanagari",
];

thread_local! {
    static TRANSLITERATORS: Vec<Transliterator> =
        TRANSFORMS.iter().filter_map(|id| Transliterator::open(id)).collect();
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum InputMode {
    Big5,
    Number,
    IcuTransform,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The key is left to the shown candidates.
    NotHandled,
    Refused,
    /// Holds the new typed text.
    Changed(String),
    Committed(String),
    /// The finished code stands for no character.
    Failed,
    Left,
}

impl InputMode {
    pub fn press(self, typed: &str, shown_candidates: usize, key: u8) -> Outcome {
        match key {
            ESCAPE => Outcome::Left,
            BACKSPACE | DELETE => without_last_character(typed),
            _ => match self {
                Self::Big5 => press_in_big5(typed, key),
                Self::Number => press_in_number(typed, shown_candidates, key),
                Self::IcuTransform => press_in_transform(typed, shown_candidates, key),
            },
        }
    }

    pub fn candidates(
        self,
        dictionary: &Dictionary,
        typed: &str,
        clock: impl Fn() -> Timestamp,
    ) -> Vec<String> {
        match self {
            Self::Big5 => Vec::new(),
            Self::Number => numbers::candidates_with_words(typed, dictionary, clock),
            Self::IcuTransform => transliterations(typed),
        }
    }
}

fn without_last_character(typed: &str) -> Outcome {
    let mut text = typed.to_owned();
    match text.pop() {
        Some(_) => Outcome::Changed(text),
        None => Outcome::Refused,
    }
}

fn press_in_big5(typed: &str, key: u8) -> Outcome {
    if !key.is_ascii_hexdigit() {
        return Outcome::Refused;
    }
    let code = appended(typed, key.to_ascii_lowercase());
    if code.len() != BIG5_CODE_LENGTH {
        return Outcome::Changed(code);
    }
    u16::from_str_radix(&code, 16)
        .ok()
        .and_then(code_page::big5_character)
        .map_or(Outcome::Failed, |character| {
            Outcome::Committed(character.to_string())
        })
}

fn press_in_number(typed: &str, shown_candidates: usize, key: u8) -> Outcome {
    match key {
        b'0'..=b'9' | b'.' => {
            let is_misplaced_point = key == b'.' && (typed.is_empty() || typed.contains('.'));
            if is_misplaced_point || typed.len() > NUMBER_LENGTH_LIMIT {
                Outcome::Refused
            } else {
                Outcome::Changed(appended(typed, key))
            }
        }
        _ if shown_candidates > 0 => Outcome::NotHandled,
        _ if is_printable(key) => Outcome::Refused,
        _ => Outcome::Left,
    }
}

fn press_in_transform(typed: &str, shown_candidates: usize, key: u8) -> Outcome {
    let mut active_selection_keys = SELECTION_KEYS.iter().take(shown_candidates);
    if active_selection_keys.any(|&selection_key| selection_key == key) {
        Outcome::NotHandled
    } else if is_printable(key) {
        if typed.len() > TRANSLITERATED_LENGTH_LIMIT {
            Outcome::Refused
        } else {
            Outcome::Changed(appended(typed, key))
        }
    } else if shown_candidates > 0 {
        Outcome::NotHandled
    } else {
        Outcome::Left
    }
}

fn is_printable(key: u8) -> bool {
    key == b' ' || key.is_ascii_graphic()
}

fn appended(typed: &str, key: u8) -> String {
    let mut text = typed.to_owned();
    text.push(char::from(key));
    text
}

fn transliterations(text: &str) -> Vec<String> {
    TRANSLITERATORS.with(|transliterators| {
        transliterators
            .iter()
            .filter_map(|transliterator| transliterator.transliterate(text))
            .filter(|transliteration| !transliteration.is_empty())
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(mode: InputMode, typed: &str, shown_candidates: usize, key: u8) -> Outcome {
        mode.press(typed, shown_candidates, key)
    }

    fn typed_text(outcome: Outcome) -> String {
        match outcome {
            Outcome::Changed(text) => text,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn every_mode_can_be_left_and_edited() {
        for mode in [InputMode::Big5, InputMode::Number, InputMode::IcuTransform] {
            assert_eq!(press(mode, "12", 1, ESCAPE), Outcome::Left);
            for key in [BACKSPACE, DELETE] {
                assert_eq!(typed_text(press(mode, "12", 1, key)), "1");
                assert_eq!(press(mode, "", 0, key), Outcome::Refused);
            }
        }
    }

    #[test]
    fn a_big5_code_is_converted_at_the_fourth_digit() {
        let big5 = |typed, key| press(InputMode::Big5, typed, 0, key);
        assert_eq!(typed_text(big5("a4", b'A')), "a4a");
        assert_eq!(big5("a4a", b'4'), Outcome::Committed("中".to_owned()));
        assert_eq!(big5("000", b'0'), Outcome::Failed);
        for key in [b'g', b' ', 0, 0xFF] {
            assert_eq!(big5("a4", key), Outcome::Refused, "{key}");
        }
    }

    #[test]
    fn a_number_has_digits_and_one_point_up_to_its_length_limit() {
        let number = |typed: &str, shown, key| press(InputMode::Number, typed, shown, key);
        assert_eq!(typed_text(number("1", 7, b'.')), "1.");
        assert_eq!(number("", 0, b'.'), Outcome::Refused);
        assert_eq!(number("1.5", 3, b'.'), Outcome::Refused);
        assert_eq!(typed_text(number(&"1".repeat(20), 3, b'1')).len(), 21);
        for &key in b"1." {
            assert_eq!(number(&"1".repeat(21), 3, key), Outcome::Refused);
        }
    }

    #[test]
    fn other_keys_go_to_the_shown_candidates_of_a_number() {
        let number = |shown, key| press(InputMode::Number, "", shown, key);
        assert_eq!(number(1, b'a'), Outcome::NotHandled);
        assert_eq!(number(0, b'a'), Outcome::Refused);
        for key in [0, b'\r', 0xFF] {
            assert_eq!(number(0, key), Outcome::Left, "{key}");
        }
    }

    #[test]
    fn a_selection_key_selects_only_a_shown_transliteration() {
        let transform = |shown, key| press(InputMode::IcuTransform, "a", shown, key);
        assert_eq!(transform(2, b'@'), Outcome::NotHandled);
        assert_eq!(typed_text(transform(2, b'#')), "a#");
        assert_eq!(transform(1, b'\r'), Outcome::NotHandled);
        assert_eq!(transform(0, 0xFF), Outcome::Left);
    }

    #[test]
    fn text_is_transliterated_into_each_script_up_to_its_length_limit() {
        let transform = |typed: &str, key| press(InputMode::IcuTransform, typed, 0, key);
        let candidates = InputMode::IcuTransform
            .candidates(&Dictionary::default(), "ka", || Timestamp::from_millis(0.0));
        assert_eq!(candidates.len(), TRANSFORMS.len());
        assert_eq!(candidates[..3], ["か", "カ", "카"]);
        assert_eq!(typed_text(transform(&"a".repeat(100), b'a')).len(), 101);
        assert_eq!(transform(&"a".repeat(101), b'a'), Outcome::Refused);
    }
}
