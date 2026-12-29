//! Keys that type something without a Bopomofo reading: punctuation, digits and
//! letters.

use super::typing::Scene;
use super::{Session, Sources};
use crate::key::Key;
use crate::punctuation;
use crate::state::WordListKind;

impl Session {
    /// Returns whether the key was consumed, or None when it types nothing.
    pub(super) fn type_punctuation(
        &mut self,
        at: Sources,
        key: Key,
        scene: &Scene,
    ) -> Option<bool> {
        if key.from_number_pad {
            let character = key.character().filter(|_| !matches!(scene, Scene::Blank))?;
            self.type_from_number_pad(at, character);
            return Some(true);
        }
        if key.ctrl && key.code != 0 {
            // The application gets the combinations that type nothing.
            return Some(key.character().is_some_and(|character| {
                self.type_symbol(at, &punctuation::with_ctrl(character), scene)
            }));
        }
        let character = key.character()?;
        if self.settings.half_width_punctuation {
            for reading in punctuation::half_width(self.settings.layout, character) {
                if self.passes_through(at, &reading, character) {
                    return Some(false);
                }
                if self.type_symbol(at, &reading, scene) {
                    return Some(true);
                }
            }
        }
        for reading in punctuation::full_width(self.settings.layout, character) {
            if self.type_symbol(at, &reading, scene) {
                return Some(true);
            }
        }
        match key.plain_code()? {
            b'0'..=b'9' if !self.has_reading() => {
                self.type_digit(at, character);
                Some(true)
            }
            b'A'..=b'Z' => {
                self.type_uppercase_letter(at, character, scene);
                Some(true)
            }
            _ => None,
        }
    }

    /// Whether the application can type the character itself, which it can when
    /// nothing is composed and the input method would commit the same one.
    fn passes_through(&self, at: Sources, reading: &str, character: char) -> bool {
        let has_no_say = !self.settings.is_plain_bopomofo()
            && !self.settings.repeated_punctuation_cycles
            && self.is_composition_empty();
        if !has_no_say {
            return false;
        }
        let unigrams = at.words().unigrams(reading);
        let best = unigrams.iter().reduce(|best, unigram| {
            if unigram.score > best.score {
                unigram
            } else {
                best
            }
        });
        best.is_some_and(|best| best.value.chars().eq([character]))
    }

    /// Returns false, doing nothing, when the dictionary has no such symbol.
    fn type_symbol(&mut self, at: Sources, reading: &str, scene: &Scene) -> bool {
        if !at.words().knows(reading) {
            return false;
        }
        if self.settings.repeated_punctuation_cycles
            && self.composition.has_alternatives_before_cursor(reading)
        {
            self.cycle_typed_symbol(at, scene);
        } else if self.has_reading() {
            self.beep();
            self.show_inputting(at);
        } else {
            self.compose_symbol(at, reading);
        }
        true
    }

    fn cycle_typed_symbol(&mut self, at: Sources, scene: &Scene) {
        let cursor = self.composition.cursor();
        self.composition.step_back_to_candidates();
        if !self.cycle_candidate(at, false, scene) {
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
            self.composition.clear();
            self.commit(text);
        } else {
            self.composition.insert(at.words(), &digit.to_string());
            self.show_inputting(at);
        }
    }

    fn type_uppercase_letter(&mut self, at: Sources, letter: char, scene: &Scene) {
        let reading = punctuation::letter(letter);
        if self.settings.composes_uppercase_letters {
            self.type_symbol(at, &reading, scene);
        } else if matches!(scene, Scene::Blank) {
            self.commit(letter.to_string());
            self.composition.clear();
        } else {
            let value = letter.to_string();
            self.composition
                .insert_with_value(at.words(), &reading, &value);
            self.commit_composition(at);
        }
    }

    fn type_from_number_pad(&mut self, at: Sources, character: char) {
        let reading = punctuation::number_pad(character);
        self.composition.insert(at.words(), &reading);
        self.show_inputting(at);
    }
}
