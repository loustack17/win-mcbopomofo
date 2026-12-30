//! Keys that type something without a Bopomofo reading: punctuation, digits and
//! letters.

use super::{Session, Sources};
use crate::composition::CycleDirection;
use crate::key::Key;
use crate::punctuation;
use crate::state::WordListKind;

impl Session {
    /// Returns whether the key was consumed, or None when it types nothing.
    pub(super) fn type_punctuation(&mut self, at: Sources, key: Key) -> Option<bool> {
        if key.from_number_pad {
            return self.type_number_pad_key(at, key);
        }
        if key.ctrl && key.code != 0 {
            return Some(self.type_ctrl_punctuation(at, key));
        }
        let character = key.character()?;
        if let Some(consumed) = self.type_layout_punctuation(at, character) {
            return Some(consumed);
        }
        match key.plain_code()? {
            b'0'..=b'9' if !self.has_reading() => self.type_digit(at, character),
            b'A'..=b'Z' => self.type_uppercase_letter(at, character),
            _ => return None,
        }
        Some(true)
    }

    fn type_number_pad_key(&mut self, at: Sources, key: Key) -> Option<bool> {
        let shows_text = self.state.shows_composed_text();
        let character = key.character().filter(|_| shows_text)?;
        let reading = punctuation::number_pad(character);
        self.composition.insert(at.words(), &reading);
        self.show_inputting(at);
        Some(true)
    }

    /// The application gets the combinations that type nothing.
    fn type_ctrl_punctuation(&mut self, at: Sources, key: Key) -> bool {
        key.character()
            .is_some_and(|character| self.type_symbol(at, &punctuation::with_ctrl(character)))
    }

    /// The punctuation that the layout has on the key, if any.
    fn type_layout_punctuation(&mut self, at: Sources, character: char) -> Option<bool> {
        if self.settings.half_width_punctuation
            && let Some(consumed) = self.type_half_width(at, character)
        {
            return Some(consumed);
        }
        let readings = punctuation::full_width(self.settings.layout, character);
        let typed = readings.iter().any(|reading| self.type_symbol(at, reading));
        typed.then_some(true)
    }

    fn type_half_width(&mut self, at: Sources, character: char) -> Option<bool> {
        for reading in punctuation::half_width(self.settings.layout, character) {
            if self.passes_through(at, &reading, character) {
                return Some(false);
            }
            if self.type_symbol(at, &reading) {
                return Some(true);
            }
        }
        None
    }

    /// Whether the application can type the character itself, which it can when
    /// nothing is composed and the input method would commit the same one.
    fn passes_through(&self, at: Sources, reading: &str, character: char) -> bool {
        let has_no_say = !self.settings.is_plain_bopomofo()
            && !self.settings.repeated_punctuation_cycles
            && self.is_composition_empty();
        has_no_say
            && at
                .words()
                .best(reading)
                .is_some_and(|best| best.value.chars().eq([character]))
    }

    /// Returns false, doing nothing, when the dictionary has no such symbol.
    fn type_symbol(&mut self, at: Sources, reading: &str) -> bool {
        if !at.words().knows(reading) {
            return false;
        }
        if self.settings.repeated_punctuation_cycles
            && self.composition.has_alternatives_before_cursor(reading)
        {
            self.cycle_typed_symbol(at);
        } else if self.has_reading() {
            self.refuse(at);
        } else {
            self.compose_symbol(at, reading);
        }
        true
    }

    fn cycle_typed_symbol(&mut self, at: Sources) {
        let cursor = self.composition.cursor();
        self.composition.step_back_to_candidates();
        if !self.cycle_candidate(at, CycleDirection::Forward) {
            self.beep();
        }
        self.composition.set_cursor(cursor);
        self.show_inputting(at);
    }

    fn compose_symbol(&mut self, at: Sources, reading: &str) {
        self.composition.insert(at.words(), reading);
        let cursor = self.composition.cursor();
        if self.settings.is_plain_bopomofo() {
            let words = self.word_list(at, WordListKind::Dictionary, cursor);
            self.commit_only_word_or_list(words);
        } else if !self.settings.repeated_punctuation_cycles
            && cursor == self.composition.readings().len()
        {
            self.commit_composition(at);
        } else {
            self.show_inputting(at);
            self.offer_hint(at);
        }
    }

    fn type_digit(&mut self, at: Sources, digit: char) {
        if self.composition.cursor() == self.composition.readings().len() {
            let mut text = self.composed(at).text;
            text.push(digit);
            self.commit(text);
        } else {
            self.composition.insert(at.words(), &digit.to_string());
            self.show_inputting(at);
        }
    }

    fn type_uppercase_letter(&mut self, at: Sources, letter: char) {
        let reading = punctuation::letter(letter);
        if self.settings.composes_uppercase_letters {
            self.type_symbol(at, &reading);
        } else if !self.state.shows_composed_text() {
            self.commit(letter.to_string());
        } else {
            let value = letter.to_string();
            self.composition
                .insert_with_value(at.words(), &reading, &value);
            self.commit_composition(at);
        }
    }
}
