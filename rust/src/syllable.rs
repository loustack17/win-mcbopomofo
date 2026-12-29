// Based on Mandarin, Copyright (c) 2006 and onwards Lukhnos Liu, MIT License (see LICENSE.txt).
//! A Bopomofo syllable.

use std::fmt::{self, Write};

/// The parts of a syllable, in the order they are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    Consonant,
    Medial,
    Vowel,
    Tone,
}

impl Slot {
    pub fn of(symbol: char) -> Option<Self> {
        match symbol {
            'ㄅ'..='ㄙ' => Some(Self::Consonant),
            'ㄧ'..='ㄩ' => Some(Self::Medial),
            'ㄚ'..='ㄦ' => Some(Self::Vowel),
            'ˊ' | 'ˇ' | 'ˋ' | '˙' => Some(Self::Tone),
            _ => None,
        }
    }
}

/// The first tone is not written, so it leaves the tone slot empty.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Syllable {
    symbols: [Option<char>; 4],
}

impl Syllable {
    /// Reads up to the first character that is not a Bopomofo symbol.
    pub fn parse(text: &str) -> Self {
        let mut syllable = Self::default();
        for symbol in text.chars() {
            if !syllable.insert(symbol) {
                break;
            }
        }
        syllable
    }

    /// Replaces the symbol in the same slot. Returns false for other characters.
    pub fn insert(&mut self, symbol: char) -> bool {
        let slot = Slot::of(symbol);
        if let Some(slot) = slot {
            self.symbols[slot as usize] = Some(symbol);
        }
        slot.is_some()
    }

    pub fn remove(&mut self, slot: Slot) {
        self.symbols[slot as usize] = None;
    }

    pub fn get(&self, slot: Slot) -> Option<char> {
        self.symbols[slot as usize]
    }

    pub fn symbols(&self) -> impl Iterator<Item = char> {
        self.symbols.into_iter().flatten()
    }

    pub fn last_slot(&self) -> Option<Slot> {
        self.symbols().last().and_then(Slot::of)
    }

    pub fn is_empty(&self) -> bool {
        self.symbols().next().is_none()
    }

    pub fn has_tone(&self) -> bool {
        self.get(Slot::Tone).is_some()
    }

    pub fn has_tone_only(&self) -> bool {
        self.has_only(Slot::Tone)
    }

    pub fn has_only(&self, slot: Slot) -> bool {
        self.get(slot).is_some() && self.symbols().count() == 1
    }
}

impl fmt::Display for Syllable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.symbols()
            .try_for_each(|symbol| formatter.write_char(symbol))
    }
}

/// ㄐ, ㄑ and ㄒ, which only combine with ㄧ and ㄩ.
pub fn is_palatal(consonant: char) -> bool {
    matches!(consonant, 'ㄐ'..='ㄒ')
}

/// ㄓ to ㄙ, which form a syllable without a medial or a vowel.
pub fn stands_alone(consonant: char) -> bool {
    matches!(consonant, 'ㄓ'..='ㄙ')
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The single syllables the dictionary can be asked to type.
    pub fn dictionary_syllables() -> std::collections::BTreeSet<String> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/data-plain-bpmf.txt");
        std::fs::read_to_string(path)
            .expect("the dictionary data is readable")
            .lines()
            .filter(|line| !line.starts_with(['#', '_']))
            .filter_map(|line| line.split(' ').next())
            .filter(|reading| !reading.contains('-'))
            .map(String::from)
            .collect()
    }

    #[test]
    fn reads_composed_text() {
        for (text, expected) in [
            ("ㄅ", "ㄅ"),
            ("ㄅㄧ", "ㄅㄧ"),
            ("ㄅㄧˇ", "ㄅㄧˇ"),
            ("ㄅㄧˇㄆ", "ㄆㄧˇ"),
            ("e", ""),
            ("é", ""),
            ("ㄅéㄆ", "ㄅ"),
            ("ㄅeㄆ", "ㄅ"),
        ] {
            assert_eq!(Syllable::parse(text).to_string(), expected, "{text}");
        }
    }

    #[test]
    fn writes_symbols_in_slot_order() {
        assert_eq!(Syllable::parse("ㄧㄒ").to_string(), "ㄒㄧ");
        assert_eq!(Syllable::parse("ˋㄤㄗ").to_string(), "ㄗㄤˋ");
    }
}
