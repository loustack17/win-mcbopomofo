//! Associated phrases: phrases that continue a word, offered after it.

use crate::associated_phrases::Phrase;
use crate::composition::{Composition, Words};
use crate::dictionary::Dictionary;
use crate::reading_grid::{join_readings, split_readings};

/// A word and the readings it is typed with, joined.
#[derive(Clone, Copy, Debug)]
pub struct Word<'a> {
    pub reading: &'a str,
    pub value: &'a str,
}

/// A phrase, or the rest of one.
#[derive(Debug, PartialEq, Eq)]
pub struct Completion {
    pub reading: String,
    pub value: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PrefixSearch {
    /// No word ends at the cursor with a reading for each character.
    NoWord,
    NothingContinues,
    /// The longest end of the word before the cursor that phrases continue,
    /// and the position of the reading before the cursor.
    Found {
        position: usize,
        reading: String,
        value: String,
    },
}

fn phrases(dictionary: &Dictionary, word: Word) -> Vec<Phrase> {
    dictionary.associated_phrases(word.value, &split_readings(word.reading))
}

pub fn prefix_before_cursor(composition: &Composition, dictionary: &Dictionary) -> PrefixSearch {
    let cursor = composition.cursor();
    let Some(position) = cursor.checked_sub(1) else {
        return PrefixSearch::NoWord;
    };
    let Some((node, found)) = composition.walk().node_at(position) else {
        return PrefixSearch::NoWord;
    };
    let characters: Vec<char> = node.value.chars().collect();
    if characters.len() != node.length {
        return PrefixSearch::NoWord;
    }
    let start = found.end - node.length;
    let readings = &composition.readings()[start..cursor];
    (0..readings.len())
        .find_map(|skipped| {
            let reading = join_readings(&readings[skipped..]);
            let value: String = characters[skipped..readings.len()].iter().collect();
            let word = Word {
                reading: &reading,
                value: &value,
            };
            (!phrases(dictionary, word).is_empty()).then_some(PrefixSearch::Found {
                position,
                reading,
                value,
            })
        })
        .unwrap_or(PrefixSearch::NothingContinues)
}

/// The phrases that begin with `prefix`, including it.
pub fn continuing(dictionary: &Dictionary, prefix: Word) -> Vec<Completion> {
    phrases(dictionary, prefix)
        .into_iter()
        .map(|phrase| Completion {
            reading: join_readings(&phrase.readings),
            value: phrase.value,
        })
        .collect()
}

/// What follows `prefix` in the phrases that begin with it. Plain Bopomofo has
/// committed the prefix by the time it offers them.
pub fn endings(dictionary: &Dictionary, prefix: Word) -> Vec<Completion> {
    let prefix_length = split_readings(prefix.reading).len();
    phrases(dictionary, prefix)
        .into_iter()
        .filter(|phrase| phrase.readings.len() > prefix_length)
        .filter_map(|phrase| {
            Some(Completion {
                reading: join_readings(&phrase.readings[prefix_length..]),
                value: phrase.value.strip_prefix(prefix.value)?.to_owned(),
            })
        })
        .collect()
}

/// Completes `prefix`, found at `position`, into `phrase`. The words around it
/// are kept as they are shown.
pub fn insert(
    composition: &mut Composition,
    words: Words,
    position: usize,
    prefix: Word,
    phrase: Word,
) {
    let end = composition.readings().len();
    let position = if position == end {
        position.saturating_sub(1)
    } else {
        position
    };
    split_word_at(composition, position);
    if !composition.override_word(position, prefix.reading, prefix.value) {
        return;
    }
    let Some((node, found)) = composition.walk().node_at(position) else {
        return;
    };
    let typed_length = node.length;
    let mut cursor = found.end;
    composition.set_cursor(cursor);
    let readings = split_readings(phrase.reading);
    if typed_length >= readings.len() {
        return;
    }
    let characters = phrase.value.chars().map(String::from);
    for (reading, character) in readings
        .into_iter()
        .zip(characters.map(Some).chain(std::iter::repeat(None)))
        .skip(typed_length)
    {
        composition.insert(words, reading);
        cursor += 1;
        if let Some(character) = character {
            composition.override_word(cursor, "", &character);
        }
        composition.set_cursor(cursor);
    }
    composition.override_word(position, "", phrase.value);
}

/// Forces each character of the word at `position` on its own, so that a word
/// only partly covered by a phrase keeps the rest of its characters.
fn split_word_at(composition: &mut Composition, position: usize) {
    let Some((node, found)) = composition.walk().node_at(position) else {
        return;
    };
    let characters: Vec<String> = node.value.chars().map(String::from).collect();
    if characters.len() != node.length {
        return;
    }
    let start = found.end - node.length;
    for (position, character) in (start..).zip(characters) {
        composition.override_word(position, "", &character);
    }
}
