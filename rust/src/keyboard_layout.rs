// Based on Mandarin, Copyright (c) 2006 and onwards Lukhnos Liu, MIT License (see LICENSE.txt).
//! Bopomofo keyboard layouts, and how the keys typed on them form a syllable.

use crate::syllable::{Slot, Syllable, is_palatal, stands_alone};

/// Each key with the symbols it can stand for, the preferred one first.
type KeyTable = &'static [(u8, &'static str)];

#[rustfmt::skip]
const STANDARD: KeyTable = &[
    (b'1', "ㄅ"), (b'q', "ㄆ"), (b'a', "ㄇ"), (b'z', "ㄈ"), (b'2', "ㄉ"), (b'w', "ㄊ"),
    (b's', "ㄋ"), (b'x', "ㄌ"), (b'e', "ㄍ"), (b'd', "ㄎ"), (b'c', "ㄏ"), (b'r', "ㄐ"),
    (b'f', "ㄑ"), (b'v', "ㄒ"), (b'5', "ㄓ"), (b't', "ㄔ"), (b'g', "ㄕ"), (b'b', "ㄖ"),
    (b'y', "ㄗ"), (b'h', "ㄘ"), (b'n', "ㄙ"), (b'u', "ㄧ"), (b'j', "ㄨ"), (b'm', "ㄩ"),
    (b'8', "ㄚ"), (b'i', "ㄛ"), (b'k', "ㄜ"), (b',', "ㄝ"), (b'9', "ㄞ"), (b'o', "ㄟ"),
    (b'l', "ㄠ"), (b'.', "ㄡ"), (b'0', "ㄢ"), (b'p', "ㄣ"), (b';', "ㄤ"), (b'/', "ㄥ"),
    (b'-', "ㄦ"), (b'6', "ˊ"), (b'3', "ˇ"), (b'4', "ˋ"), (b'7', "˙"),
];

#[rustfmt::skip]
const ETEN: KeyTable = &[
    (b'b', "ㄅ"), (b'p', "ㄆ"), (b'm', "ㄇ"), (b'f', "ㄈ"), (b'd', "ㄉ"), (b't', "ㄊ"),
    (b'n', "ㄋ"), (b'l', "ㄌ"), (b'v', "ㄍ"), (b'k', "ㄎ"), (b'h', "ㄏ"), (b'g', "ㄐ"),
    (b'7', "ㄑ"), (b'c', "ㄒ"), (b',', "ㄓ"), (b'.', "ㄔ"), (b'/', "ㄕ"), (b'j', "ㄖ"),
    (b';', "ㄗ"), (b'\'', "ㄘ"), (b's', "ㄙ"), (b'e', "ㄧ"), (b'x', "ㄨ"), (b'u', "ㄩ"),
    (b'a', "ㄚ"), (b'o', "ㄛ"), (b'r', "ㄜ"), (b'w', "ㄝ"), (b'i', "ㄞ"), (b'q', "ㄟ"),
    (b'z', "ㄠ"), (b'y', "ㄡ"), (b'8', "ㄢ"), (b'9', "ㄣ"), (b'0', "ㄤ"), (b'-', "ㄥ"),
    (b'=', "ㄦ"), (b'2', "ˊ"), (b'3', "ˇ"), (b'4', "ˋ"), (b'1', "˙"),
];

#[rustfmt::skip]
const HSU: KeyTable = &[
    (b'b', "ㄅ"), (b'p', "ㄆ"), (b'm', "ㄇㄢ"), (b'f', "ㄈˇ"), (b'd', "ㄉˊ"), (b't', "ㄊ"),
    (b'n', "ㄋㄣ"), (b'l', "ㄌㄥㄦ"), (b'g', "ㄍㄜ"), (b'k', "ㄎㄤ"), (b'h', "ㄏㄛ"),
    (b'j', "ㄐㄓˋ"), (b'v', "ㄑㄔ"), (b'c', "ㄒㄕ"), (b'r', "ㄖ"), (b'z', "ㄗ"),
    (b'a', "ㄘㄟ"), (b's', "ㄙ˙"), (b'e', "ㄧㄝ"), (b'x', "ㄨ"), (b'u', "ㄩ"), (b'y', "ㄚ"),
    (b'i', "ㄞ"), (b'w', "ㄠ"), (b'o', "ㄡ"),
];

#[rustfmt::skip]
const ETEN26: KeyTable = &[
    (b'b', "ㄅ"), (b'p', "ㄆㄡ"), (b'm', "ㄇㄢ"), (b'f', "ㄈˊ"), (b'd', "ㄉ˙"), (b't', "ㄊㄤ"),
    (b'n', "ㄋㄣ"), (b'l', "ㄌㄥ"), (b'v', "ㄍㄑ"), (b'k', "ㄎˋ"), (b'h', "ㄏㄦ"),
    (b'g', "ㄓㄐ"), (b'c', "ㄕㄒ"), (b'y', "ㄔ"), (b'j', "ㄖˇ"), (b'q', "ㄗㄟ"),
    (b'w', "ㄘㄝ"), (b's', "ㄙ"), (b'e', "ㄧ"), (b'x', "ㄨ"), (b'u', "ㄩ"), (b'a', "ㄚ"),
    (b'o', "ㄛ"), (b'r', "ㄜ"), (b'i', "ㄞ"), (b'z', "ㄠ"),
];

#[rustfmt::skip]
const IBM: KeyTable = &[
    (b'1', "ㄅ"), (b'2', "ㄆ"), (b'3', "ㄇ"), (b'4', "ㄈ"), (b'5', "ㄉ"), (b'6', "ㄊ"),
    (b'7', "ㄋ"), (b'8', "ㄌ"), (b'9', "ㄍ"), (b'0', "ㄎ"), (b'-', "ㄏ"), (b'q', "ㄐ"),
    (b'w', "ㄑ"), (b'e', "ㄒ"), (b'r', "ㄓ"), (b't', "ㄔ"), (b'y', "ㄕ"), (b'u', "ㄖ"),
    (b'i', "ㄗ"), (b'o', "ㄘ"), (b'p', "ㄙ"), (b'a', "ㄧ"), (b's', "ㄨ"), (b'd', "ㄩ"),
    (b'f', "ㄚ"), (b'g', "ㄛ"), (b'h', "ㄜ"), (b'j', "ㄝ"), (b'k', "ㄞ"), (b'l', "ㄟ"),
    (b';', "ㄠ"), (b'z', "ㄡ"), (b'x', "ㄢ"), (b'c', "ㄣ"), (b'v', "ㄤ"), (b'b', "ㄥ"),
    (b'n', "ㄦ"), (b'm', "ˊ"), (b',', "ˇ"), (b'.', "ˋ"), (b'/', "˙"),
];

/// The symbols of a key that can stand for more than one.
#[derive(Clone, Copy)]
struct Ambiguity {
    head: char,
    follow: char,
    /// The third symbol, or `follow` for a key with two.
    ending: char,
}

impl Ambiguity {
    /// ㄝ is meant after ㄧ or ㄩ, and the other symbol elsewhere.
    fn around_e(self, after_i_or_yu: bool) -> Option<char> {
        let (e, other) = match (self.head, self.follow) {
            ('ㄝ', other) | (other, 'ㄝ') => ('ㄝ', other),
            _ => return None,
        };
        Some(if after_i_or_yu { e } else { other })
    }

    /// Returns the palatal and the other symbol when only one is a palatal.
    fn palatal_and_other(self) -> Option<(char, char)> {
        match (is_palatal(self.head), is_palatal(self.follow)) {
            (true, false) => Some((self.head, self.follow)),
            (false, true) => Some((self.follow, self.head)),
            _ => None,
        }
    }

    /// For the only key of a syllable.
    fn alone(self) -> char {
        let is = |symbol, slot| Slot::of(symbol) == Some(slot);
        if is(self.head, Slot::Vowel) || is(self.follow, Slot::Tone) || stands_alone(self.head) {
            self.head
        } else if is(self.follow, Slot::Vowel) || is(self.ending, Slot::Tone) {
            self.follow
        } else {
            self.ending
        }
    }

    /// For a key among others. `closing` means that this is the last key or that
    /// a tone key comes next.
    fn among_others(self, syllable: Syllable, closing: bool) -> char {
        let head_slot_is_free =
            Slot::of(self.head).is_some_and(|slot| syllable.get(slot).is_none());
        let starts_standalone = stands_alone(self.head) && syllable.is_empty();
        if (head_slot_is_free && !closing) || (closing && starts_standalone) {
            self.head
        } else if syllable.last_slot() < Slot::of(self.follow) {
            self.follow
        } else if syllable.has_only(Slot::Vowel) && Slot::of(self.follow) == Some(Slot::Vowel) {
            // A vowel typed before its consonant.
            self.head
        } else {
            self.ending
        }
    }
}

/// The order matches `McbKeyboardLayout`.
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyboardLayout {
    #[default]
    Standard,
    ETen,
    Hsu,
    ETen26,
    Ibm,
    HanyuPinyin,
}

impl KeyboardLayout {
    fn table(self) -> KeyTable {
        match self {
            Self::Standard => STANDARD,
            Self::ETen => ETEN,
            Self::Hsu => HSU,
            Self::ETen26 => ETEN26,
            Self::Ibm => IBM,
            Self::HanyuPinyin => &[],
        }
    }

    /// As the settings file and the punctuation readings spell it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::ETen => "ETen",
            Self::Hsu => "Hsu",
            Self::ETen26 => "ETen26",
            Self::Ibm => "IBM",
            Self::HanyuPinyin => "HanyuPinyin",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let layouts = [
            Self::Standard,
            Self::ETen,
            Self::Hsu,
            Self::ETen26,
            Self::Ibm,
            Self::HanyuPinyin,
        ];
        layouts.into_iter().find(|layout| layout.name() == name)
    }

    /// Empty for a key that the layout does not use.
    pub fn symbols(self, key: u8) -> &'static str {
        self.table()
            .iter()
            .find(|(mapped, _)| *mapped == key)
            .map_or("", |(_, symbols)| symbols)
    }

    fn key(self, symbol: char) -> Option<u8> {
        self.table()
            .iter()
            .find(|(_, symbols)| symbols.contains(symbol))
            .map(|(key, _)| *key)
    }

    pub fn key_sequence(self, syllable: Syllable) -> Vec<u8> {
        syllable
            .symbols()
            .filter_map(|symbol| self.key(symbol))
            .collect()
    }

    pub fn syllable(self, keys: &[u8]) -> Syllable {
        let mut syllable = Syllable::default();
        for (index, &key) in keys.iter().enumerate() {
            let mut symbols = self.symbols(key).chars();
            let Some(head) = symbols.next() else {
                continue;
            };
            let symbol = match symbols.next() {
                None => Some(head),
                Some(follow) => {
                    let ambiguity = Ambiguity {
                        head,
                        follow,
                        ending: symbols.next().unwrap_or(follow),
                    };
                    self.disambiguate(ambiguity, syllable, &keys[..index], &keys[index + 1..])
                }
            };
            if let Some(symbol) = symbol {
                syllable.insert(symbol);
            }
        }
        if self == Self::Hsu {
            correct_hsu(&mut syllable);
        }
        syllable
    }

    /// The order of the rules matters. Returns `None` when the key adds nothing.
    fn disambiguate(
        self,
        ambiguity: Ambiguity,
        syllable: Syllable,
        before: &[u8],
        after: &[u8],
    ) -> Option<char> {
        if let Some(symbol) = ambiguity.around_e(self.types_i_or_yu(before)) {
            return Some(symbol);
        }
        if let Some((palatal, other)) = ambiguity.palatal_and_other() {
            if syllable.is_empty() {
                return Some(if self.types_i_or_yu(after) {
                    palatal
                } else {
                    other
                });
            }
            return (ambiguity.ending != ambiguity.follow).then_some(ambiguity.ending);
        }
        if before.is_empty() && after.is_empty() {
            return Some(ambiguity.alone());
        }
        Some(ambiguity.among_others(syllable, self.is_closing(after)))
    }

    fn types_i_or_yu(self, keys: &[u8]) -> bool {
        keys.iter()
            .any(|&key| self.symbols(key).contains(['ㄧ', 'ㄩ']))
    }

    fn is_closing(self, after: &[u8]) -> bool {
        after.first().is_none_or(|&key| {
            self.symbols(key)
                .chars()
                .any(|symbol| Slot::of(symbol) == Some(Slot::Tone))
        })
    }
}

/// Hsu types ㄦ with the key of ㄥ, and ㄐ before ㄧ or ㄩ with the key of ㄍ.
fn correct_hsu(syllable: &mut Syllable) {
    let consonant = syllable.get(Slot::Consonant);
    let medial = syllable.get(Slot::Medial);
    if syllable.get(Slot::Vowel) == Some('ㄥ') && consonant.is_none() && medial.is_none() {
        syllable.insert('ㄦ');
    } else if consonant == Some('ㄍ') && matches!(medial, Some('ㄧ' | 'ㄩ')) {
        syllable.insert('ㄐ');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(layout: KeyboardLayout, keys: &str) -> String {
        layout.syllable(keys.as_bytes()).to_string()
    }

    #[test]
    fn corrects_hsu_syllables() {
        assert_eq!(typed(KeyboardLayout::Hsu, "l"), "ㄦ");
        assert_eq!(typed(KeyboardLayout::Hsu, "ge"), "ㄐㄧ");
    }

    #[test]
    fn accepts_a_vowel_typed_before_its_consonant() {
        assert_eq!(typed(KeyboardLayout::Hsu, "yg"), "ㄍㄚ");
        assert_eq!(typed(KeyboardLayout::Hsu, "byg"), "ㄅㄜ");
        assert_eq!(typed(KeyboardLayout::ETen26, "aq"), "ㄗㄚ");
    }

    #[test]
    fn resolves_ambiguous_keys_by_their_neighbours() {
        for (keys, expected) in [
            ("m", "ㄢ"),
            ("j", "ㄓ"),
            ("ma", "ㄇㄟ"),
            ("ee", "ㄧㄝ"),
            ("ve", "ㄑㄧ"),
            ("vy", "ㄔㄚ"),
            ("am", "ㄘㄢ"),
        ] {
            assert_eq!(typed(KeyboardLayout::Hsu, keys), expected, "{keys}");
        }
    }
}
