//! The text being composed: the unfinished reading, the readings before and
//! after it, and the words they are read as.

use std::cmp::Reverse;
use std::path::PathBuf;

use crate::candidate_usage::CandidateUsage;
use crate::composed_text::{self, Composed, FontAnnotation, Marking, OutputForm};
use crate::dictionary::{Dictionary, Unigram};
use crate::icu::Timestamp;
use crate::reading::Reading;
use crate::reading_grid::{Candidate, OverrideKind, ReadingGrid, split_readings};
use crate::user_override::UserOverrideModel;
use crate::walk::{Walk, WalkedNode};

const REMEMBERED_CHOICES: usize = 500;
const MEMORY_HALF_LIFE_SECONDS: f64 = 5400.0;
/// Choosing a word with a score this low is not remembered.
const UNREMEMBERED_SCORE: f64 = -8.0;
/// Below every score in the dictionary, for a character that only a phrase reads
/// that way.
const PHRASE_ONLY_SCORE: f64 = -100.0;

/// The dictionary as it reads at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Words<'a> {
    pub dictionary: &'a Dictionary,
    pub now: Timestamp,
}

impl Words<'_> {
    fn unigrams(self, reading: &str) -> Vec<Unigram> {
        self.dictionary.unigrams(reading, || self.now)
    }

    fn knows(self, reading: &str) -> bool {
        self.dictionary.has_unigrams(reading, || self.now)
    }
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum CursorMove {
    Left,
    Right,
    Home,
    End,
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum Deletion {
    BeforeCursor,
    AfterCursor,
}

#[derive(Clone, Copy, Debug)]
pub enum CursorAfterChoice {
    WordEnd,
    At(usize),
}

/// The walk is current after every method that changes the readings or selects
/// words.
#[derive(Debug)]
pub struct Composition {
    reading: Reading,
    grid: ReadingGrid,
    walk: Walk,
    memory: UserOverrideModel,
    usage: CandidateUsage,
    /// Candidates are those of the reading after the cursor, not before it.
    selects_after_cursor: bool,
}

impl Default for Composition {
    fn default() -> Self {
        Self {
            reading: Reading::default(),
            grid: ReadingGrid::default(),
            walk: Walk::default(),
            memory: UserOverrideModel::new(REMEMBERED_CHOICES, MEMORY_HALF_LIFE_SECONDS),
            usage: CandidateUsage::default(),
            selects_after_cursor: false,
        }
    }
}

impl Composition {
    pub fn reading(&self) -> &Reading {
        &self.reading
    }

    pub fn reading_mut(&mut self) -> &mut Reading {
        &mut self.reading
    }

    pub fn readings(&self) -> &[String] {
        self.grid.readings()
    }

    pub fn walk(&self) -> &Walk {
        &self.walk
    }

    pub fn cursor(&self) -> usize {
        self.grid.cursor()
    }

    /// A cursor beyond the end moves to the end.
    pub fn set_cursor(&mut self, cursor: usize) {
        self.grid.set_cursor(cursor);
    }

    pub fn set_selects_after_cursor(&mut self, selects_after_cursor: bool) {
        self.selects_after_cursor = selects_after_cursor;
    }

    pub fn set_usage_path(&mut self, path: Option<PathBuf>) {
        self.usage = path.map_or_else(CandidateUsage::default, CandidateUsage::open);
    }

    pub fn clear(&mut self) {
        self.reading.clear();
        self.grid.clear();
        self.walk = Walk::default();
    }

    /// Turns the unfinished reading into a word, preferring what was chosen in
    /// the same context before. Returns false, dropping the reading, when the
    /// dictionary has no word for it.
    pub fn compose_reading(&mut self, words: Words, apply_memory: bool) -> bool {
        let syllable = self.reading.syllable().to_string();
        self.reading.clear();
        if !words.knows(&syllable) {
            return false;
        }
        self.insert(words, &syllable);
        if apply_memory {
            self.apply_remembered_choice(words.now);
        }
        true
    }

    fn apply_remembered_choice(&mut self, now: Timestamp) {
        let position = self.candidate_position(self.cursor());
        let suggestion = self.memory.suggest(&self.walk, position, now.seconds());
        if let Some(suggestion) = suggestion
            && self
                .grid
                .override_candidate(position, "", suggestion.value, suggestion.kind)
        {
            self.walk = self.grid.walk();
        }
    }

    /// Does nothing when the dictionary has no word for the reading.
    pub fn insert(&mut self, words: Words, reading: &str) {
        self.insert_reading(reading, |reading| words.unigrams(reading));
    }

    /// Inserts a reading of a phrase and selects the character it stands for
    /// there. The dictionary may have no word for the reading alone, but the
    /// grid needs one for when the phrase is split or partly deleted.
    pub fn insert_phrase_reading(&mut self, words: Words, reading: &str, character: &str) {
        let inserted = self.insert_reading(reading, |queried| {
            let unigrams = words.unigrams(queried);
            if unigrams.is_empty() && queried == reading {
                vec![phrase_only_unigram(character)]
            } else {
                unigrams
            }
        });
        if inserted && let Some(position) = self.cursor().checked_sub(1) {
            self.override_character(position, character);
        }
    }

    fn insert_reading(
        &mut self,
        reading: &str,
        unigrams_of: impl FnMut(&str) -> Vec<Unigram>,
    ) -> bool {
        let inserted = self.grid.insert_reading(reading, unigrams_of);
        if inserted {
            self.walk = self.grid.walk();
        }
        inserted
    }

    /// Inserts a reading and selects `value` for the reading before the cursor.
    pub fn insert_with_value(&mut self, words: Words, reading: &str, value: &str) {
        self.insert(words, reading);
        if let Some(position) = self.cursor().checked_sub(1) {
            self.override_word(position, "", value);
        }
    }

    /// Forces a word covering `position`. An empty `reading` matches any.
    pub fn override_word(&mut self, position: usize, reading: &str, value: &str) -> bool {
        let overridden =
            self.grid
                .override_candidate(position, reading, value, OverrideKind::WithHighScore);
        if overridden {
            self.walk = self.grid.walk();
        }
        overridden
    }

    /// Forces `character` for the reading at `position` on its own, even when
    /// the dictionary reads it that way only inside a word.
    pub fn override_character(&mut self, position: usize, character: &str) {
        self.grid
            .add_unigram(position, phrase_only_unigram(character));
        self.override_word(position, "", character);
    }

    pub fn delete(&mut self, words: Words, deletion: Deletion) -> bool {
        let unigrams_of = |reading: &str| words.unigrams(reading);
        let deleted = match deletion {
            Deletion::BeforeCursor => self.grid.delete_before_cursor(unigrams_of),
            Deletion::AfterCursor => self.grid.delete_after_cursor(unigrams_of),
        };
        if deleted {
            self.walk = self.grid.walk();
        }
        deleted
    }

    /// Deletes the reading whose candidates are offered.
    pub fn delete_candidate_reading(&mut self, words: Words) {
        self.set_cursor(self.candidate_position(self.cursor()));
        self.delete(words, Deletion::AfterCursor);
    }

    /// Moves the cursor so that the reading before it is the one whose
    /// candidates are offered.
    pub fn step_back_to_candidates(&mut self) {
        if self.selects_after_cursor {
            self.set_cursor(self.cursor().saturating_sub(1));
        }
    }

    pub fn move_cursor(&mut self, movement: CursorMove) -> bool {
        let (cursor, end) = (self.cursor(), self.readings().len());
        let target = match movement {
            CursorMove::Left => cursor.checked_sub(1),
            CursorMove::Right => (cursor < end).then(|| cursor + 1),
            CursorMove::Home => Some(0),
            CursorMove::End => Some(end),
        };
        if let Some(target) = target {
            self.set_cursor(target);
        }
        target.is_some()
    }

    /// The reading whose candidates are offered when the cursor is at `cursor`.
    pub fn candidate_position(&self, cursor: usize) -> usize {
        let end = self.readings().len();
        if cursor > end {
            end.saturating_sub(1)
        } else if cursor == end || !self.selects_after_cursor {
            cursor.saturating_sub(1)
        } else {
            cursor
        }
    }

    pub fn composed(&self, annotation: FontAnnotation) -> Composed {
        let mut composed =
            composed_text::compose(&self.walk, self.readings(), self.cursor(), annotation);
        composed.insert_at_cursor(&self.reading.display_text());
        composed
    }

    /// Marks the readings between `begin` and the cursor.
    pub fn marking(&self, words: Words, begin: usize, annotation: FontAnnotation) -> Marking {
        let (readings, cursor) = (self.readings(), self.cursor());
        composed_text::mark(&self.walk, readings, begin, cursor, annotation, words)
    }

    pub fn written_as(&self, form: OutputForm) -> String {
        composed_text::written_as(&self.walk, self.readings(), form)
    }

    /// The words of longer readings come first. Among readings of one length,
    /// ordering by usage puts the words chosen more often first.
    pub fn candidates(&self, ordered_by_usage: bool) -> Vec<Candidate<'_>> {
        let position = self.candidate_position(self.cursor());
        let mut candidates = self.grid.candidates_at(position);
        if ordered_by_usage {
            candidates.sort_by_cached_key(|candidate| {
                let length = split_readings(candidate.reading).len();
                let value = usage_value(candidate.value, candidate.raw_value);
                let weight = self.usage.weight(candidate.reading, value);
                (Reverse(length), Reverse(weight))
            });
        }
        candidates
    }

    /// Selects a candidate the user picked and remembers it in its context.
    pub fn choose(
        &mut self,
        reading: &str,
        value: &str,
        cursor_after: CursorAfterChoice,
        now: Timestamp,
    ) {
        let position = self.candidate_position(self.cursor());
        let kind = OverrideKind::WithHighScore;
        if !self.grid.override_candidate(position, reading, value, kind) {
            return;
        }
        let before = std::mem::replace(&mut self.walk, self.grid.walk());
        let Some((node, found)) = self.walk.node_at(position) else {
            return;
        };
        if node.score > UNREMEMBERED_SCORE {
            self.memory
                .observe(&before, &self.walk, position, now.seconds());
        }
        self.grid.set_cursor(match cursor_after {
            CursorAfterChoice::WordEnd => found.end,
            CursorAfterChoice::At(cursor) => cursor,
        });
    }

    /// Returns false when the count could not be saved.
    pub fn record_selection(&mut self, reading: &str, value: &str, raw_value: &str) -> bool {
        self.usage
            .record(reading, usage_value(value, raw_value))
            .is_ok()
    }

    /// Selects the candidate next to the shown word. Returns false when there
    /// is nothing to select.
    pub fn cycle_candidate(
        &mut self,
        backwards: bool,
        ordered_by_usage: bool,
        now: Timestamp,
    ) -> bool {
        let Some((node, _)) = self.walk.node_at(self.candidate_position(self.cursor())) else {
            return false;
        };
        let candidates = self.candidates(ordered_by_usage);
        let Some(next) = next_in_cycle(&candidates, node, backwards) else {
            return false;
        };
        let (reading, value) = (next.reading.to_owned(), next.value.to_owned());
        self.choose(&reading, &value, CursorAfterChoice::At(self.cursor()), now);
        true
    }

    /// Whether the word before the cursor was typed as `reading` and could be
    /// another one.
    pub fn has_alternatives_before_cursor(&self, reading: &str) -> bool {
        let position = self.cursor().saturating_sub(1);
        let typed_as_reading = self
            .walk
            .node_at(position)
            .is_some_and(|(node, _)| node.reading == reading);
        typed_as_reading && self.grid.candidates_at(position).len() > 1
    }
}

fn phrase_only_unigram(character: &str) -> Unigram {
    Unigram {
        value: character.to_owned(),
        score: PHRASE_ONLY_SCORE,
        raw_value: String::new(),
    }
}

/// Dynamic candidates such as date macros keep the same raw value while their
/// shown value changes. Rewritten user phrases have no raw value.
fn usage_value<'a>(value: &'a str, raw_value: &'a str) -> &'a str {
    if raw_value.is_empty() {
        value
    } else {
        raw_value
    }
}

/// A word the user never selected starts from the first candidate, which may be
/// a longer phrase than the walk preferred.
fn next_in_cycle<'a, 'c>(
    candidates: &'a [Candidate<'c>],
    shown: &WalkedNode,
    backwards: bool,
) -> Option<&'a Candidate<'c>> {
    let count = candidates.len();
    let index = candidates
        .iter()
        .position(|c| c.reading == shown.reading && c.value == shown.value);
    let next = match index {
        Some(index) if shown.is_overridden || index == 0 => {
            let step = if backwards { count - 1 } else { 1 };
            (index + step) % count
        }
        _ => 0,
    };
    candidates.get(next)
}

#[cfg(test)]
#[path = "composition_tests.rs"]
mod tests;
