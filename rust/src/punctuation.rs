//! The readings under which the dictionary keeps what is not typed as Bopomofo:
//! punctuation, symbols and letters.

use crate::keyboard_layout::KeyboardLayout;

pub const LIST: &str = "_punctuation_list";

const FULL_WIDTH: &str = "_punctuation_";
const HALF_WIDTH: &str = "_half_punctuation_";
const WITH_CTRL: &str = "_ctrl_punctuation_";
const LETTER: &str = "_letter_";
const NUMBER_PAD: &str = "_numpad_";
const NUMBER: &str = "_number_";

/// The entry of the punctuation list that `key` narrows it down to.
pub fn in_list(key: char) -> String {
    format!("{LIST}_{key}")
}

pub fn with_ctrl(key: char) -> String {
    format!("{WITH_CTRL}{key}")
}

/// The readings to try, the one for the layout first.
pub fn half_width(layout: KeyboardLayout, key: char) -> [String; 2] {
    for_layout_then_any(HALF_WIDTH, layout, key)
}

/// The readings to try, the one for the layout first.
pub fn full_width(layout: KeyboardLayout, key: char) -> [String; 2] {
    for_layout_then_any(FULL_WIDTH, layout, key)
}

pub fn letter(key: char) -> String {
    format!("{LETTER}{key}")
}

pub fn number_pad(key: char) -> String {
    format!("{NUMBER_PAD}{key}")
}

/// The words the dictionary has for a number.
pub fn number(typed: &str) -> String {
    format!("{NUMBER}{typed}")
}

/// Whether a reading stands for no syllable. The dictionary marks these
/// private readings with an underscore.
pub fn is_symbol_reading(reading: &str) -> bool {
    reading.starts_with('_')
}

fn for_layout_then_any(prefix: &str, layout: KeyboardLayout, key: char) -> [String; 2] {
    let layout = match layout {
        KeyboardLayout::Standard => "Standard",
        KeyboardLayout::ETen => "ETen",
        KeyboardLayout::Hsu => "Hsu",
        KeyboardLayout::ETen26 => "ETen26",
        KeyboardLayout::Ibm => "IBM",
        KeyboardLayout::HanyuPinyin => "HanyuPinyin",
    };
    [format!("{prefix}{layout}_{key}"), format!("{prefix}{key}")]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_readings_of_syllables_are_not_symbols() {
        for reading in [
            LIST,
            "_punctuation_-",
            "_half_punctuation_,",
            "_ctrl_punctuation_.",
            "_letter_A",
            "_numpad_-",
            "_number_12",
            "_kana_-",
        ] {
            assert!(is_symbol_reading(reading), "{reading}");
        }
        for reading in ["ㄋㄧˇ", "ㄋㄧˇ-ㄏㄠˇ", ""] {
            assert!(!is_symbol_reading(reading), "{reading}");
        }
    }
}
