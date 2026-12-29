//! Keys while no list takes them: composing, moving, editing and committing.

use super::{Session, Sources};
use crate::composition::CursorMove;
use crate::key::{self, Key, KeyName};
use crate::punctuation;
use crate::state::{List, Marked, State, WordListKind};

/// What the keys act on.
#[derive(Clone, Debug)]
pub(super) enum Scene {
    /// No composed text is on screen.
    Blank,
    Inputting,
    Marking(Marked),
    /// A list over the composed text.
    Listed,
}

impl Scene {
    fn shows_text(&self) -> bool {
        !matches!(self, Self::Blank)
    }
}

impl Session {
    pub(super) fn scene(&self) -> Scene {
        match &self.state {
            State::Inputting => Scene::Inputting,
            State::Marking(marked) => Scene::Marking(marked.clone()),
            state if state.shows_composed_text() => Scene::Listed,
            _ => Scene::Blank,
        }
    }

    /// Returns whether the key was consumed.
    pub(super) fn type_key(&mut self, at: Sources, key: Key, scene: Scene) -> bool {
        if key.opens_feature_menu() {
            self.open_feature_menu();
            return true;
        }
        if self.type_reading(at, key) {
            return true;
        }
        if self.types_space(key, &scene) {
            self.type_space(at);
            return true;
        }
        if self.opens_candidates(key, &scene) {
            self.open_candidates(at);
            return true;
        }
        if key.plain_code() == Some(key::ESCAPE) {
            return self.press_escape(at, &scene);
        }
        if key.code == key::TAB {
            return self.press_tab(at, key.shift, &scene);
        }
        if let Some(movement) = key.cursor_move() {
            return self.move_cursor(at, movement, key.shift, &scene);
        }
        if key.deletion().is_some() {
            return self.delete(at, key, &scene);
        }
        if key.code == b'?'
            && let Scene::Marking(marked) = &scene
        {
            self.look_up_marked(marked);
            return true;
        }
        if key.is_return() {
            return self.press_return(at, key, scene);
        }
        if key.plain_code() == Some(b'`') && at.words().knows(punctuation::LIST) {
            self.open_punctuation_list(at);
            return true;
        }
        if let Some(consumed) = self.type_punctuation(at, key, &scene) {
            return consumed;
        }
        self.ignore_key(at, &scene)
    }

    fn types_space(&self, key: Key, scene: &Scene) -> bool {
        key.code == key::SPACE
            && scene.shows_text()
            && (key.shift || !self.settings.space_chooses_candidates)
    }

    fn type_space(&mut self, at: Sources) {
        if self.has_reading() {
            self.beep();
            self.show_inputting(at);
            return;
        }
        self.composition.insert(at.words(), " ");
        if self.composition.cursor() >= self.composition.readings().len() {
            self.commit_composition(at);
        } else {
            self.show_inputting(at);
        }
    }

    fn opens_candidates(&self, key: Key, scene: &Scene) -> bool {
        let asks = key.plain_code() == Some(key::SPACE) || key.name == KeyName::Down;
        asks && scene.shows_text() && !self.has_reading()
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

    fn press_escape(&mut self, at: Sources, scene: &Scene) -> bool {
        if !scene.shows_text() {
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

    fn press_tab(&mut self, at: Sources, backwards: bool, scene: &Scene) -> bool {
        if self.is_composition_empty() {
            return false;
        }
        if self.cycle_candidate(at, backwards, scene) {
            self.show_inputting(at);
        } else {
            self.beep();
        }
        true
    }

    pub(super) fn cycle_candidate(&mut self, at: Sources, backwards: bool, scene: &Scene) -> bool {
        let ordered_by_usage = self.settings.orders_candidates_by_usage();
        matches!(scene, Scene::Inputting)
            && !self.has_reading()
            && self
                .composition
                .cycle_candidate(backwards, ordered_by_usage, at.now)
    }

    /// Moves the cursor, marking the readings it passes while `marks`.
    fn move_cursor(
        &mut self,
        at: Sources,
        movement: CursorMove,
        marks: bool,
        scene: &Scene,
    ) -> bool {
        let mark_begin = match scene {
            Scene::Inputting => self.composition.cursor(),
            Scene::Marking(marked) => marked.begin,
            Scene::Blank | Scene::Listed => return false,
        };
        if self.has_reading() {
            self.beep();
            self.show_inputting(at);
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

    fn delete(&mut self, at: Sources, key: Key, scene: &Scene) -> bool {
        if !scene.shows_text() {
            return false;
        }
        let syllable = self.composition.reading().syllable();
        if syllable.has_tone_only() {
            self.composition.reading_mut().clear();
        } else if syllable.is_empty() {
            let deleted = key
                .deletion()
                .is_some_and(|deletion| self.composition.delete(at.words(), deletion));
            if !deleted {
                self.beep();
                self.show_inputting(at);
                return true;
            }
        } else if key.code == key::BACKSPACE {
            self.composition.reading_mut().backspace();
        } else {
            self.beep();
        }
        if self.is_composition_empty() {
            self.discard();
        } else {
            self.show_inputting(at);
        }
        true
    }

    fn press_return(&mut self, at: Sources, key: Key, scene: Scene) -> bool {
        if !scene.shows_text() {
            return false;
        }
        if self.has_reading() {
            self.beep();
            self.show_inputting(at);
            return true;
        }
        let is_mc_bopomofo = !self.settings.is_plain_bopomofo();
        if is_mc_bopomofo && key.shift && self.settings.shift_enter_offers_phrases {
            self.ask_for_associated(at, &scene);
        } else if is_mc_bopomofo && key.ctrl {
            let Some(form) = self.settings.ctrl_enter else {
                return false;
            };
            let text = self.composition.written_as(form);
            self.commit(text);
            self.composition.clear();
        } else if let Scene::Marking(marked) = scene {
            self.accept_marked(at, marked);
        } else {
            self.commit_composition(at);
        }
        true
    }

    /// Consumes a key that means nothing here, unless there is nothing composed.
    fn ignore_key(&mut self, at: Sources, scene: &Scene) -> bool {
        if !scene.shows_text() {
            return false;
        }
        // A lone modifier must not end a marking.
        if !matches!(scene, Scene::Marking(_)) {
            self.beep();
            self.show_inputting(at);
        }
        true
    }
}
