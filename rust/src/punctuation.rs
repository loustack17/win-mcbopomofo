//! The readings under which the dictionary keeps what is not typed as Bopomofo:
//! punctuation, symbols and letters.

use crate::keyboard_layout::KeyboardLayout;

pub const LIST: &str = "_punctuation_list";

/// The entry of the punctuation list that `key` narrows it down to.
pub fn in_list(key: char) -> String {
    format!("{LIST}_{key}")
}

pub fn with_ctrl(key: char) -> String {
    format!("_ctrl_punctuation_{key}")
}

/// The readings to try, the one for the layout first.
pub fn half_width(layout: KeyboardLayout, key: char) -> [String; 2] {
    for_layout_then_any("_half_punctuation_", layout, key)
}

/// The readings to try, the one for the layout first.
pub fn full_width(layout: KeyboardLayout, key: char) -> [String; 2] {
    for_layout_then_any("_punctuation_", layout, key)
}

pub fn letter(key: char) -> String {
    format!("_letter_{key}")
}

pub fn number_pad(key: char) -> String {
    format!("_numpad_{key}")
}

/// Whether a reading stands for no syllable, so that its word cannot be looked
/// up or kept as a phrase.
pub fn is_symbol_reading(reading: &str) -> bool {
    [
        "_half_punctuation_",
        "_ctrl_punctuation_",
        "_letter_",
        "_number_",
        "_punctuation_",
    ]
    .iter()
    .any(|prefix| reading.starts_with(prefix))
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
