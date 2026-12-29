//! Keys of the Bopomofo reading, and what happens when it is finished.

use super::{Session, Sources};
use crate::key::{self, Key};
use crate::state::WordListKind;

impl Session {
    /// Adds the key to the reading, and composes the reading once it has a tone.
    /// Returns false when the key is left to be handled otherwise.
    pub(super) fn type_reading(&mut self, at: Sources, key: Key) -> bool {
        let plain = key.plain_code();
        let added = plain.filter(|code| !code.is_ascii_uppercase());
        let added = added.is_some_and(|code| self.composition.reading_mut().push(code));
        if added && !self.composition.reading().syllable().has_tone() {
            self.show_inputting(at);
            return true;
        }
        let syllable = self.composition.reading().syllable();
        let finished = (syllable.has_tone() && !syllable.has_tone_only())
            || (!syllable.is_empty() && plain == Some(key::SPACE));
        if finished {
            self.compose_reading(at);
            return true;
        }
        // A toned reading followed by another symbol is not finished yet.
        if added {
            self.show_inputting(at);
        }
        added
    }

    fn compose_reading(&mut self, at: Sources) {
        let apply_memory = !self.settings.is_plain_bopomofo();
        if !self.composition.compose_reading(at.words(), apply_memory) {
            self.beep();
            self.show_remaining(at);
        } else if self.settings.is_plain_bopomofo() {
            self.choose_at_once(at);
        } else {
            self.show_inputting(at);
            self.offer_hint(at);
        }
    }

    /// Plain Bopomofo asks for the word right away, unless there is only one.
    fn choose_at_once(&mut self, at: Sources) {
        let cursor = self.composition.cursor();
        let words = self.word_list(at, WordListKind::Dictionary, cursor);
        if let Some(only) = self.commit_only_word_or_list(words) {
            self.offer_follow_ups(at, &only);
        }
    }
}
