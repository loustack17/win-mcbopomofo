//! Keys while no list takes them: composing, moving, editing and committing.

use super::{Session, Sources};
use crate::composition::{CursorMove, CycleDirection, Deletion};
use crate::key::{self, Key, KeyName};
use crate::punctuation;
use crate::state::{List, State, WordListKind};

impl Session {
    /// Returns whether the key was consumed.
    pub(super) fn type_key(&mut self, at: Sources, key: Key) -> bool {
        if key.opens_feature_menu() {
            self.open_feature_menu();
            return true;
        }
        if self.type_reading(at, key) {
            return true;
        }
        if self.types_space(key) {
            self.type_space(at);
            return true;
        }
        if self.opens_candidates(key) {
            self.open_candidates(at);
            return true;
        }
        if key.plain_code() == Some(key::ESCAPE) {
            return self.press_escape(at);
        }
        if key.code == key::TAB {
            let direction = if key.shift {
                CycleDirection::Backward
            } else {
                CycleDirection::Forward
            };
            return self.press_tab(at, direction);
        }
        if let Some(movement) = key.cursor_move() {
            return self.move_cursor(at, movement, key.shift);
        }
        if let Some(deletion) = key.deletion() {
            return self.delete(at, deletion);
        }
        if key.code == b'?'
            && let State::Marking(marked) = &self.state
        {
            let marked = marked.clone();
            self.look_up_marked(&marked);
            return true;
        }
        if key.is_return() {
            return self.press_return(at, key);
        }
        if key.plain_code() == Some(b'`') && at.words().knows(punctuation::LIST) {
            self.open_punctuation_list(at);
            return true;
        }
        if let Some(consumed) = self.type_punctuation(at, key) {
            return consumed;
        }
        self.ignore_key(at)
    }

    fn types_space(&self, key: Key) -> bool {
        key.code == key::SPACE
            && self.state.shows_composed_text()
            && (key.shift || !self.settings.space_chooses_candidates)
    }

    fn type_space(&mut self, at: Sources) {
        if self.has_reading() {
            self.refuse(at);
            return;
        }
        self.composition.insert(at.words(), " ");
        if self.composition.cursor() >= self.composition.readings().len() {
            self.commit_composition(at);
        } else {
            self.show_inputting(at);
        }
    }

    fn opens_candidates(&self, key: Key) -> bool {
        let asks = key.plain_code() == Some(key::SPACE) || key.name == KeyName::Down;
        asks && self.state.shows_composed_text() && !self.has_reading()
    }

    fn open_candidates(&mut self, at: Sources) {
        let original_cursor = self.composition.cursor();
        if original_cursor == self.composition.readings().len()
            && self.settings.moves_cursor_after_selection
        {
            self.composition.step_back_to_candidates();
        }
        let words = self.word_list(at, WordListKind::Dictionary, original_cursor);
        self.show_list(List::Words(words));
    }

    fn open_punctuation_list(&mut self, at: Sources) {
        if self.has_reading() {
            self.beep();
            return;
        }
        self.composition.insert(at.words(), punctuation::LIST);
        let original_cursor = self.composition.cursor();
        self.composition.step_back_to_candidates();
        let words = self.word_list(at, WordListKind::Punctuation, original_cursor);
        self.show_list(List::Words(words));
    }

    fn press_escape(&mut self, at: Sources) -> bool {
        if !self.state.shows_composed_text() {
            return false;
        }
        if self.settings.escape_clears_all {
            self.discard_composition();
        } else if self.has_reading() {
            self.composition.reading_mut().clear();
            self.show_remaining(at);
        } else {
            self.show_inputting(at);
        }
        true
    }

    fn press_tab(&mut self, at: Sources, direction: CycleDirection) -> bool {
        if self.is_composition_empty() {
            return false;
        }
        if self.cycle_candidate(at, direction) {
            self.show_inputting(at);
        } else {
            self.beep();
        }
        true
    }

    pub(super) fn cycle_candidate(&mut self, at: Sources, direction: CycleDirection) -> bool {
        matches!(self.state, State::Inputting)
            && !self.has_reading()
            && self.composition.cycle_candidate(direction, at.now)
    }

    /// Moves the cursor, marking the readings it passes while `marks`.
    fn move_cursor(&mut self, at: Sources, movement: CursorMove, marks: bool) -> bool {
        let mark_begin = match &self.state {
            State::Inputting => self.composition.cursor(),
            State::Marking(marked) => marked.begin,
            _ => return false,
        };
        if self.has_reading() {
            self.refuse(at);
            return true;
        }
        if !self.composition.move_cursor(movement) {
            self.beep();
        }
        if marks && self.composition.cursor() != mark_begin {
            self.show_marking(at, mark_begin);
        } else {
            self.show_inputting(at);
        }
        true
    }

    fn delete(&mut self, at: Sources, deletion: Deletion) -> bool {
        if !self.state.shows_composed_text() {
            return false;
        }
        if self.has_reading() {
            self.delete_from_reading(deletion);
        } else if !self.composition.delete(at.words(), deletion) {
            self.refuse(at);
            return true;
        }
        self.show_remaining(at);
        true
    }

    fn delete_from_reading(&mut self, deletion: Deletion) {
        let has_tone_only = self.composition.reading().syllable().has_tone_only();
        match deletion {
            _ if has_tone_only => self.composition.reading_mut().clear(),
            Deletion::BeforeCursor => self.composition.reading_mut().backspace(),
            Deletion::AfterCursor => self.beep(),
        }
    }

    fn press_return(&mut self, at: Sources, key: Key) -> bool {
        if !self.state.shows_composed_text() {
            return false;
        }
        if self.has_reading() {
            self.refuse(at);
            return true;
        }
        let is_mc_bopomofo = !self.settings.is_plain_bopomofo();
        if is_mc_bopomofo && key.shift && self.settings.shift_enter_offers_phrases {
            self.ask_for_associated(at);
        } else if is_mc_bopomofo && key.ctrl {
            let Some(form) = self.settings.ctrl_enter else {
                return false;
            };
            let text = self.composition.written_as(form);
            self.commit(text);
        } else if let State::Marking(marked) = &self.state {
            let marked = marked.clone();
            self.accept_marked(at, marked);
        } else {
            self.commit_composition(at);
        }
        true
    }

    /// Consumes a key that means nothing here, unless there is nothing composed.
    fn ignore_key(&mut self, at: Sources) -> bool {
        if !self.state.shows_composed_text() {
            return false;
        }
        // A lone modifier must not end a marking.
        if !matches!(self.state, State::Marking(_)) {
            self.refuse(at);
        }
        true
    }
}
