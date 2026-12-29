// Based on Mandarin, Copyright (c) 2006 and onwards Lukhnos Liu, MIT License (see LICENSE.txt).
//! The unfinished reading being typed.

use crate::keyboard_layout::KeyboardLayout;
use crate::pinyin;
use crate::syllable::Syllable;

#[derive(Debug, Default)]
pub struct Reading {
    layout: KeyboardLayout,
    syllable: Syllable,
    /// The typed text, used by Hanyu Pinyin only.
    pinyin: String,
}

impl Reading {
    /// A reading typed in Hanyu Pinyin cannot continue on a Bopomofo layout, or
    /// the other way around, so such a change discards it.
    pub fn set_layout(&mut self, layout: KeyboardLayout) {
        if layout == self.layout {
            return;
        }
        if self.is_pinyin() || layout == KeyboardLayout::HanyuPinyin {
            self.clear();
        }
        self.layout = layout;
    }

    fn is_pinyin(&self) -> bool {
        self.layout == KeyboardLayout::HanyuPinyin
    }

    pub fn accepts(&self, key: u8) -> bool {
        if !self.is_pinyin() {
            return !self.layout.symbols(key).is_empty();
        }
        match key.to_ascii_lowercase() {
            b'a'..=b'z' => !self.pinyin.ends_with(['2', '3', '4', '5']),
            b'2'..=b'5' => !self.pinyin.is_empty(),
            _ => false,
        }
    }

    /// Returns false, changing nothing, when the key is not accepted.
    pub fn push(&mut self, key: u8) -> bool {
        if !self.accepts(key) {
            return false;
        }
        if self.is_pinyin() {
            self.pinyin.push(char::from(key.to_ascii_lowercase()));
            self.syllable = pinyin::parse(&self.pinyin);
        } else {
            let mut keys = self.layout.key_sequence(self.syllable);
            keys.push(key);
            self.syllable = self.layout.syllable(&keys);
        }
        true
    }

    pub fn backspace(&mut self) {
        if self.is_pinyin() {
            self.pinyin.pop();
            self.syllable = pinyin::parse(&self.pinyin);
        } else {
            let mut keys = self.layout.key_sequence(self.syllable);
            keys.pop();
            self.syllable = self.layout.syllable(&keys);
        }
    }

    pub fn clear(&mut self) {
        self.syllable = Syllable::default();
        self.pinyin.clear();
    }

    pub fn syllable(&self) -> Syllable {
        self.syllable
    }

    pub fn display_text(&self) -> String {
        if self.is_pinyin() {
            self.pinyin.clone()
        } else {
            self.syllable.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::syllable::tests::dictionary_syllables;

    fn typed(layout: KeyboardLayout, keys: &str) -> Reading {
        let mut reading = Reading::default();
        reading.set_layout(layout);
        for key in keys.bytes() {
            reading.push(key);
        }
        reading
    }

    /// A key that stands for two symbols gives only one of them on its own.
    const HSU_UNTYPEABLE: &str = "ˇ→ㄈ ˊ→ㄉ ˋ→ㄓ ˙→ㄙ ㄇ→ㄢ ㄋ→ㄣ ㄌ→ㄦ ㄍ→ㄜ ㄎ→ㄤ ㄏ→ㄛ ㄐ→ㄓ ㄑ→ㄔ ㄒ→ㄕ ㄝˋ→ㄧˋ ㄝ→ㄧ \
        ㄟˋ→ㄘˋ ㄟ→ㄘ ㄥ→ㄦ";
    const ETEN26_UNTYPEABLE: &str = "ˇ→ㄖ ˊ→ㄈ ˋ→ㄎ ˙→ㄉ ㄆ→ㄡ ㄇ→ㄢ ㄊ→ㄤ ㄋ→ㄣ ㄌ→ㄥ ㄏ→ㄦ ㄐ→ㄓ ㄑ→ㄍ ㄒ→ㄕ ㄝˋ→ㄘˋ \
        ㄝ→ㄘ ㄟˋ→ㄗˋ ㄟ→ㄗ";

    #[test]
    fn types_every_dictionary_syllable_on_each_bopomofo_layout() {
        for (layout, untypeable) in [
            (KeyboardLayout::Standard, ""),
            (KeyboardLayout::ETen, ""),
            (KeyboardLayout::Hsu, HSU_UNTYPEABLE),
            (KeyboardLayout::ETen26, ETEN26_UNTYPEABLE),
            (KeyboardLayout::Ibm, ""),
        ] {
            let mistyped: BTreeSet<String> = dictionary_syllables()
                .iter()
                .filter_map(|expected| {
                    let keys = layout.key_sequence(Syllable::parse(expected));
                    let keys = String::from_utf8(keys).expect("keys are ASCII");
                    let actual = typed(layout, &keys).display_text();
                    (actual != *expected).then(|| format!("{expected}→{actual}"))
                })
                .collect();
            let known = untypeable.split_whitespace().map(String::from).collect();
            assert_eq!(mistyped, known, "{layout:?}");
        }
    }

    #[test]
    fn composes_on_each_layout() {
        for (layout, keys, expected) in [
            (KeyboardLayout::Standard, "w96", "ㄊㄞˊ"),
            (KeyboardLayout::ETen, "x8", "ㄨㄢ"),
            (KeyboardLayout::ETen26, "qmk", "ㄗㄢˋ"),
            (KeyboardLayout::Hsu, "faf", "ㄈㄟˇ"),
            (KeyboardLayout::Ibm, "9sgm", "ㄍㄨㄛˊ"),
        ] {
            assert_eq!(typed(layout, keys).display_text(), expected, "{keys}");
        }
    }

    #[test]
    fn accepts_pinyin_letters_until_a_tone_and_tones_after_letters() {
        for (text, key, expected) in [
            ("", b'a', true),
            ("", b'A', true),
            ("", b'2', false),
            ("a", b'1', false),
            ("a", b'2', true),
            ("a", b'5', true),
            ("a", b'6', false),
            ("a", b'-', false),
            ("a2", b'b', false),
            ("a2", b'3', true),
        ] {
            let reading = typed(KeyboardLayout::HanyuPinyin, text);
            assert_eq!(reading.accepts(key), expected, "{text} {}", key as char);
        }
    }

    #[test]
    fn reports_the_tone_of_the_syllable() {
        for (keys, has_tone, has_tone_only) in [
            ("s", false, false),
            ("8", false, false),
            ("su3", true, false),
            ("3", true, true),
        ] {
            let syllable = typed(KeyboardLayout::Standard, keys).syllable();
            assert_eq!(syllable.has_tone(), has_tone, "{keys}");
            assert_eq!(syllable.has_tone_only(), has_tone_only, "{keys}");
        }
    }

    #[test]
    fn edits_a_standard_reading() {
        let mut reading = typed(KeyboardLayout::Standard, "w96");
        reading.backspace();
        assert_eq!(reading.display_text(), "ㄊㄞ");
        for (key, expected) in [(b'y', "ㄗㄞ"), (b'4', "ㄗㄞˋ"), (b'3', "ㄗㄞˇ")] {
            reading.push(key);
            assert_eq!(reading.display_text(), expected);
        }
    }

    #[test]
    fn discards_the_reading_only_when_entering_or_leaving_pinyin() {
        let mut reading = typed(KeyboardLayout::Standard, "su");
        reading.set_layout(KeyboardLayout::ETen);
        assert_eq!(reading.display_text(), "ㄋㄧ");
        reading.set_layout(KeyboardLayout::HanyuPinyin);
        assert_eq!(reading.display_text(), "");
        reading.push(b'N');
        reading.set_layout(KeyboardLayout::HanyuPinyin);
        assert_eq!(reading.display_text(), "n");
        reading.set_layout(KeyboardLayout::Standard);
        assert!(reading.syllable().is_empty());
        reading.push(b's');
        assert_eq!(reading.display_text(), "ㄋ");
    }
}
