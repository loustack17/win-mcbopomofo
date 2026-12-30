//! Associated phrases: phrases that continue a word, offered after it.

use std::ops::Range;

use crate::associated_phrases::Phrase;
use crate::composition::Composition;
use crate::dictionary::{Dictionary, Words};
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

impl Completion {
    pub fn word(&self) -> Word<'_> {
        Word {
            reading: &self.reading,
            value: &self.value,
        }
    }
}

/// The phrases that continue the text before the cursor.
#[derive(Debug, PartialEq, Eq)]
pub struct Continuation {
    pub position: usize,
    pub prefix: Completion,
    pub phrases: Vec<Completion>,
}

fn phrases(dictionary: &Dictionary, word: Word) -> Vec<Phrase> {
    dictionary.associated_phrases(word.value, &split_readings(word.reading))
}

/// For the longest end of the word before the cursor that phrases continue.
pub fn before_cursor(composition: &Composition, dictionary: &Dictionary) -> Option<Continuation> {
    let position = composition.cursor().checked_sub(1)?;
    word_head(composition, position)?
        .endings()
        .find_map(|(reading, value)| {
            let word = Word {
                reading: &reading,
                value: &value,
            };
            let phrases = continuing(dictionary, word);
            (!phrases.is_empty()).then_some(Continuation {
                position,
                prefix: Completion { reading, value },
                phrases,
            })
        })
}

/// The shown word up to one of its readings, with a character for each.
struct WordHead<'a> {
    characters: Vec<char>,
    readings: &'a [String],
}

impl WordHead<'_> {
    /// The reading and value of each of its ends, longest first.
    fn endings(&self) -> impl Iterator<Item = (String, String)> {
        (0..self.readings.len()).map(|skipped| {
            let reading = join_readings(&self.readings[skipped..]);
            let value = self.characters[skipped..].iter().collect();
            (reading, value)
        })
    }
}

/// The word shown at `position`, unless it has another number of characters
/// than of readings.
fn word_head(composition: &Composition, position: usize) -> Option<WordHead<'_>> {
    let (node, found) = composition.walk().node_at(position)?;
    if !node.has_character_per_reading() {
        return None;
    }
    let readings = &composition.readings()[found.start..=position];
    let characters = node.value.chars().take(readings.len()).collect();
    Some(WordHead {
        characters,
        readings,
    })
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
    let readings = split_readings(phrase.reading);
    if phrase.value.chars().count() != readings.len() {
        return;
    }
    let Some(typed) = force_prefix(composition, position, prefix) else {
        return;
    };
    composition.set_cursor(typed.end);
    let characters = phrase.value.chars().map(String::from);
    for (reading, character) in readings.into_iter().zip(characters).skip(typed.len()) {
        composition.insert_phrase_reading(words, reading, &character);
    }
    composition.override_word(typed.start, phrase.reading, phrase.value);
}

/// Splits the word at `position` and forces `prefix` there, returning the
/// readings it covers, or None when it cannot be forced. A prefix the word
/// showed stays split when it is not a word of the dictionary.
fn force_prefix(
    composition: &mut Composition,
    position: usize,
    prefix: Word,
) -> Option<Range<usize>> {
    let was_shown = word_head(composition, position).is_some_and(|head| {
        head.endings()
            .any(|(reading, value)| reading == prefix.reading && value == prefix.value)
    });
    split_word_at(composition, position);
    if was_shown {
        let start = position + 1 - split_readings(prefix.reading).len();
        // From its start, so that a repeated word is not taken one reading later.
        composition.override_word(start, prefix.reading, prefix.value);
        Some(start..position + 1)
    } else if composition.override_word(position, prefix.reading, prefix.value) {
        let (_, found) = composition.walk().node_at(position)?;
        Some(found.start..found.end)
    } else {
        None
    }
}

/// Forces each character of the word at `position` on its own, so that a word
/// only partly covered by a phrase keeps the rest of its characters.
fn split_word_at(composition: &mut Composition, position: usize) {
    let Some((node, found)) = composition.walk().node_at(position) else {
        return;
    };
    if !node.has_character_per_reading() {
        return;
    }
    let characters: Vec<String> = node.value.chars().map(String::from).collect();
    for (position, character) in (found.start..).zip(characters) {
        composition.override_character(position, &character);
    }
}
