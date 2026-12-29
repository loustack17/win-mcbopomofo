// Based on Mandarin, Copyright (c) 2006 and onwards Lukhnos Liu, MIT License (see LICENSE.txt).
//! Hanyu Pinyin, including the looser spellings used in Taiwan.

use crate::syllable::{Slot, Syllable, is_palatal, stands_alone};

/// Spellings and the symbols they stand for. The first match wins, so a longer
/// spelling comes before its prefixes.
type Spellings = &'static [(&'static str, &'static str)];

#[rustfmt::skip]
const Y_SYLLABLES: Spellings = &[
    ("yuan", "ㄩㄢ"), ("ying", "ㄧㄥ"), ("yung", "ㄩㄥ"), ("yong", "ㄩㄥ"),
    ("yue", "ㄩㄝ"), ("yun", "ㄩㄣ"), ("you", "ㄧㄡ"), ("yu", "ㄩ"),
];

#[rustfmt::skip]
const INITIALS: Spellings = &[
    ("b", "ㄅ"), ("p", "ㄆ"), ("m", "ㄇ"), ("f", "ㄈ"), ("d", "ㄉ"), ("t", "ㄊ"), ("n", "ㄋ"),
    ("l", "ㄌ"), ("g", "ㄍ"), ("k", "ㄎ"), ("h", "ㄏ"), ("j", "ㄐ"), ("q", "ㄑ"), ("x", "ㄒ"),
    ("w", "ㄨ"),
];

#[rustfmt::skip]
const STANDALONE_INITIALS: Spellings = &[
    ("zh", "ㄓ"), ("ch", "ㄔ"), ("sh", "ㄕ"), ("r", "ㄖ"), ("z", "ㄗ"), ("c", "ㄘ"), ("s", "ㄙ"),
];

#[rustfmt::skip]
const CONTRACTED_FINALS: Spellings = &[
    ("veng", "ㄩㄥ"), ("iong", "ㄩㄥ"), ("ing", "ㄧㄥ"), ("ien", "ㄧㄣ"), ("iou", "ㄧㄡ"),
    ("uen", "ㄨㄣ"), ("ven", "ㄩㄣ"), ("uei", "ㄨㄟ"), ("ung", "ㄨㄥ"), ("ong", "ㄨㄥ"),
    ("un", "ㄨㄣ"), ("iu", "ㄧㄡ"), ("in", "ㄧㄣ"), ("vn", "ㄩㄣ"), ("ui", "ㄨㄟ"),
    ("ue", "ㄩㄝ"),
];

#[rustfmt::skip]
const VOWELS: Spellings = &[
    ("ang", "ㄤ"), ("eng", "ㄥ"), ("err", "ㄦ"), ("ai", "ㄞ"), ("ei", "ㄟ"), ("ao", "ㄠ"),
    ("ou", "ㄡ"), ("an", "ㄢ"), ("en", "ㄣ"), ("er", "ㄦ"), ("a", "ㄚ"), ("o", "ㄛ"),
    ("e", "ㄜ"),
];

const TONES: Spellings = &[("2", "ˊ"), ("3", "ˇ"), ("4", "ˋ"), ("5", "˙")];

/// The syllable read so far and the text still to read. The stages run in a
/// fixed order, and text that one of them leaves behind stops the later ones.
struct Parser<'a> {
    syllable: Syllable,
    unread: &'a str,
}

impl Parser<'_> {
    fn consume(&mut self, spelling: &str) -> bool {
        let rest = self.unread.strip_prefix(spelling);
        if let Some(rest) = rest {
            self.unread = rest;
        }
        rest.is_some()
    }

    fn consume_any(&mut self, spellings: Spellings) -> Option<(&'static str, &'static str)> {
        spellings
            .iter()
            .copied()
            .find(|(spelling, _)| self.consume(spelling))
    }

    fn insert(&mut self, symbols: &str) {
        for symbol in symbols.chars() {
            self.syllable.insert(symbol);
        }
    }

    fn read(&mut self, spellings: Spellings) -> bool {
        let found = self.consume_any(spellings);
        if let Some((_, symbols)) = found {
            self.insert(symbols);
        }
        found.is_some()
    }

    fn has_palatal(&self) -> bool {
        self.syllable.get(Slot::Consonant).is_some_and(is_palatal)
    }

    fn read_initial(&mut self) {
        if !self.read(INITIALS)
            && self.consume("y")
            && self.syllable.get(Slot::Medial).is_none()
            && self.syllable.get(Slot::Vowel).is_none()
        {
            self.insert("ㄧ");
        }
    }

    fn read_contracted_final(&mut self) {
        let Some((spelling, symbols)) = self.consume_any(CONTRACTED_FINALS) else {
            return;
        };
        let symbols = match spelling {
            "ung" | "ong" if self.syllable.get(Slot::Consonant) == Some('ㄈ') => "ㄥ",
            "un" if self.has_palatal() => "ㄩㄣ",
            _ => symbols,
        };
        self.insert(symbols);
    }

    fn read_medial(&mut self, after_standalone_initial: bool) {
        if self.consume("i") {
            if after_standalone_initial {
                self.syllable.remove(Slot::Medial);
            } else {
                self.insert("ㄧ");
            }
        } else if self.consume("u") {
            self.insert(if self.has_palatal() { "ㄩ" } else { "ㄨ" });
        } else if self.consume("v") {
            self.insert("ㄩ");
        }
    }

    fn read_vowel(&mut self) {
        let Some((spelling, symbols)) = self.consume_any(VOWELS) else {
            return;
        };
        let after_medial = self.syllable.get(Slot::Medial).is_some();
        self.insert(if spelling == "e" && after_medial {
            "ㄝ"
        } else {
            symbols
        });
    }
}

/// Expects lowercase text.
pub fn parse(text: &str) -> Syllable {
    let mut parser = Parser {
        syllable: Syllable::default(),
        unread: text,
    };
    parser.read(Y_SYLLABLES);
    parser.read_initial();
    let after_standalone_initial = parser.read(STANDALONE_INITIALS);
    parser.read_contracted_final();
    parser.read_medial(after_standalone_initial);
    parser.read_vowel();
    parser.read(TONES);
    parser.syllable
}

/// Spells the syllable without its tone.
pub fn spell(syllable: &Syllable) -> String {
    let consonant = syllable.get(Slot::Consonant);
    let medial = syllable.get(Slot::Medial);
    let vowel = syllable.get(Slot::Vowel);
    let initial = match consonant {
        Some(consonant) => initial_spelling(consonant),
        None => match medial {
            Some('ㄨ') => "w",
            Some(_) => "y",
            None => "",
        },
    };
    let [glide, rhyme] = final_spelling(consonant, medial, vowel);
    [initial, glide, rhyme].concat()
}

fn initial_spelling(consonant: char) -> &'static str {
    INITIALS
        .iter()
        .chain(STANDALONE_INITIALS)
        .find(|(_, symbols)| symbols.starts_with(consonant))
        .map_or("", |(spelling, _)| spelling)
}

/// The spellings of the medial and the vowel, which contract in some pairs.
fn final_spelling(
    consonant: Option<char>,
    medial: Option<char>,
    vowel: Option<char>,
) -> [&'static str; 2] {
    let has_consonant = consonant.is_some();
    match (medial, vowel) {
        (None, None) if consonant.is_some_and(|c| is_palatal(c) || stands_alone(c)) => ["i", ""],
        (Some('ㄨ' | 'ㄩ'), Some('ㄥ')) => {
            let rhyme = if consonant.is_some_and(is_palatal) {
                "iong"
            } else if !has_consonant && medial == Some('ㄨ') {
                "eng"
            } else {
                "ong"
            };
            ["", rhyme]
        }
        (Some('ㄧ'), Some('ㄥ')) => ["", "ing"],
        (Some('ㄧ'), Some('ㄡ')) if has_consonant => ["", "iu"],
        (Some('ㄨ'), Some('ㄟ')) if has_consonant => ["", "ui"],
        (Some(medial), Some('ㄣ')) => {
            let rhyme = match medial {
                'ㄧ' if !has_consonant => "in",
                'ㄨ' if !has_consonant => "en",
                _ => "n",
            };
            [medial_spelling(consonant, medial, vowel), rhyme]
        }
        _ => [
            medial.map_or("", |medial| medial_spelling(consonant, medial, vowel)),
            vowel.map_or("", vowel_spelling),
        ],
    }
}

fn medial_spelling(consonant: Option<char>, medial: char, vowel: Option<char>) -> &'static str {
    // Without a consonant, the initial y or w already stands for ㄧ or ㄨ.
    let absorbed = consonant.is_none() && vowel.is_some();
    match medial {
        'ㄧ' | 'ㄨ' if absorbed => "",
        'ㄧ' => "i",
        'ㄩ' if matches!(consonant, Some('ㄋ' | 'ㄌ')) && vowel != Some('ㄝ') => "ü",
        _ => "u",
    }
}

fn vowel_spelling(vowel: char) -> &'static str {
    match vowel {
        'ㄚ' => "a",
        'ㄛ' => "o",
        'ㄜ' | 'ㄝ' => "e",
        'ㄞ' => "ai",
        'ㄟ' => "ei",
        'ㄠ' => "ao",
        'ㄡ' => "ou",
        'ㄢ' => "an",
        'ㄣ' => "en",
        'ㄤ' => "ang",
        'ㄥ' => "eng",
        'ㄦ' => "er",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::syllable::tests::dictionary_syllables;

    /// Spellings that read back as another syllable.
    const AMBIGUOUS: &str = "ㄐ→ㄐㄧ ㄑ→ㄑㄧ ㄒ→ㄒㄧ ㄝˋ→ㄜˋ ㄝ→ㄜ ㄧㄜˋ→ㄧㄝˋ";

    #[test]
    fn reads_back_every_spelled_dictionary_syllable() {
        let misread: BTreeSet<String> = dictionary_syllables()
            .iter()
            .filter_map(|expected| {
                let syllable = Syllable::parse(expected);
                let tone = match syllable.get(Slot::Tone) {
                    Some('ˊ') => "2",
                    Some('ˇ') => "3",
                    Some('ˋ') => "4",
                    Some('˙') => "5",
                    _ => "",
                };
                // ü is typed as v.
                let typed = (spell(&syllable) + tone).replace('ü', "v");
                let actual = parse(&typed).to_string();
                (actual != *expected).then(|| format!("{expected}→{actual}"))
            })
            .collect();
        let known = AMBIGUOUS.split_whitespace().map(String::from).collect();
        assert_eq!(misread, known);
    }

    #[test]
    fn parses_pinyin() {
        for (pinyin, expected) in [
            ("ni3", "ㄋㄧˇ"),
            ("yuan2", "ㄩㄢˊ"),
            ("fong", "ㄈㄥ"),
            ("wzhi", "ㄓ"),
            ("jun4", "ㄐㄩㄣˋ"),
            ("shi4", "ㄕˋ"),
            ("xie5", "ㄒㄧㄝ˙"),
            ("nia2x", "ㄋㄧㄚˊ"),
            ("nix3", "ㄋㄧ"),
        ] {
            assert_eq!(parse(pinyin).to_string(), expected, "{pinyin}");
        }
    }

    #[test]
    fn spells_syllables_without_tones() {
        for (syllable, expected) in [
            ("ㄋㄧˇ", "ni"),
            ("ㄓˋ", "zhi"),
            ("ㄧㄣ", "yin"),
            ("ㄨㄥ", "weng"),
            ("ㄒㄩㄥ", "xiong"),
            ("ㄌㄧㄡ", "liu"),
            ("ㄋㄩ", "nü"),
            ("ㄩㄢ", "yuan"),
            ("ㄧㄡ", "you"),
            ("ㄨㄟ", "wei"),
            ("ㄉㄨㄟ", "dui"),
            ("ㄉㄨㄣ", "dun"),
        ] {
            assert_eq!(spell(&Syllable::parse(syllable)), expected, "{syllable}");
        }
    }
}
