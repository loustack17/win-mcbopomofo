//! Carries out what a key asks of the shown list.

use super::commands::{Command, Motion};
use super::{Effect, Session, Sources};
use crate::key::Key;
use crate::state::{
    Below, Choice, List, Panel, PhraseAction, PhraseMenu, State, WordList, WordListKind,
};

impl Session {
    /// Returns whether the key was consumed.
    pub(super) fn press_in_list(&mut self, at: Sources, key: Key) -> bool {
        let State::Listing(panel) = &self.state else {
            return false;
        };
        match self.command_for(at, panel, key) {
            Command::ExpandHint => self.expand_hint(),
            Command::DismissHint => {
                self.show_inputting(at);
                return self.type_key(at, key);
            }
            Command::Highlight(motion) => self.move_highlight(motion),
            Command::Select(index) => self.select_item(at, index),
            Command::OfferAssociated => self.offer_for_candidate(at),
            Command::LookUp => self.show_services(),
            Command::Beep => self.beep(),
            Command::EditPhrase(action) => self.show_phrase_menu(action),
            Command::Cancel => self.cancel_list(at),
            Command::Discard => self.discard(),
            // A second backtick is Ctrl+\ without the list's own reading.
            Command::OpenFeatureMenu => {
                self.withdraw_punctuation_list(at);
                self.open_feature_menu();
            }
            Command::NarrowPunctuation(reading) => self.narrow_punctuation(at, &reading),
            Command::SelectAndType => self.select_and_type(at, key),
            Command::DismissAndType => {
                self.commit_shown_text();
                return self.type_key(at, key);
            }
            Command::Type => {
                return self.type_key(at, key);
            }
            Command::Ignore => {}
        }
        true
    }

    fn select_and_type(&mut self, at: Sources, key: Key) {
        let State::Listing(panel) = &self.state else {
            return;
        };
        self.select_item(at, panel.highlight);
        self.type_key(at, key);
    }

    fn move_highlight(&mut self, motion: Motion) {
        let services = self.services.len();
        let page_size = self.settings.page_size;
        let State::Listing(panel) = &mut self.state else {
            return;
        };
        let count = panel.list.shown_length(services);
        let Some(last) = count.checked_sub(1) else {
            return;
        };
        let (page, pages) = (panel.highlight / page_size, count.div_ceil(page_size));
        panel.highlight = match motion {
            Motion::Previous => panel.highlight.checked_sub(1).unwrap_or(last),
            Motion::Next => (panel.highlight + 1) % count,
            Motion::PreviousPage => page.checked_sub(1).unwrap_or(pages - 1) * page_size,
            Motion::NextPage => (page + 1) % pages * page_size,
            Motion::First => 0,
            Motion::Last => last,
        };
        self.effects.push(Effect::Redraw);
    }

    /// The word list and its highlighted word.
    pub(super) fn highlighted_word(&self) -> Option<(&WordList, &Choice)> {
        let State::Listing(panel) = &self.state else {
            return None;
        };
        let words = panel.list.words_of(WordListKind::Dictionary)?;
        Some((words, words.choices.get(panel.highlight)?))
    }

    fn take_highlighted_word(&mut self) -> Option<(Choice, Panel)> {
        let word = self.highlighted_word()?.1.clone();
        Some((word, self.take_panel()?))
    }

    fn show_services(&mut self) {
        let Some((phrase, below)) = self.take_highlighted_word() else {
            return;
        };
        self.show_list(List::Services {
            phrase: phrase.value,
            below: Below::List(Box::new(below)),
        });
    }

    fn show_phrase_menu(&mut self, action: PhraseAction) {
        let Some((phrase, below)) = self.take_highlighted_word() else {
            return;
        };
        self.show_list(List::PhraseMenu(PhraseMenu {
            action,
            reading: phrase.reading,
            phrase: phrase.value,
            below: Box::new(below),
        }));
    }

    fn cancel_list(&mut self, at: Sources) {
        let Some(panel) = self.take_panel() else {
            return;
        };
        match panel.list {
            List::Services { below, .. } => self.return_to(at, below),
            List::Associated(associated) => self.return_to(at, associated.below),
            List::PhraseMenu(menu) => self.return_to(at, Below::List(menu.below)),
            List::Words(words) if words.kind == WordListKind::Punctuation => {
                self.cancel_punctuation_list(at, words.original_cursor);
            }
            List::Words(words) => self.cancel_words(at, words.original_cursor),
            List::FollowUps(_)
            | List::Features
            | List::Dates(_)
            | List::Number(_)
            | List::Transliteration(_) => self.discard_composition(),
        }
    }

    pub(super) fn return_to(&mut self, at: Sources, below: Below) {
        match below {
            Below::Inputting => self.show_inputting(at),
            Below::Marking(marked) => self.enter(State::Marking(marked)),
            Below::List(panel) => self.enter(State::Listing(*panel)),
        }
    }

    /// Plain Bopomofo composes one syllable at a time, so it has nothing to
    /// return to.
    fn cancel_words(&mut self, at: Sources, original_cursor: usize) {
        if self.settings.is_plain_bopomofo() {
            self.discard_composition();
            return;
        }
        self.composition.set_cursor(original_cursor);
        self.show_remaining(at);
    }

    /// Removes what opening the list inserted.
    fn cancel_punctuation_list(&mut self, at: Sources, original_cursor: usize) {
        if self.settings.is_plain_bopomofo() {
            self.discard_composition();
            return;
        }
        self.composition.delete_candidate_reading(at.words());
        self.composition
            .set_cursor(original_cursor.saturating_sub(1));
        self.show_remaining(at);
    }

    fn narrow_punctuation(&mut self, at: Sources, reading: &str) {
        let Some(Panel {
            list: List::Words(words),
            ..
        }) = self.take_panel()
        else {
            return;
        };
        self.composition.delete_candidate_reading(at.words());
        self.composition.insert(at.words(), reading);
        if !self.settings.is_plain_bopomofo() {
            self.show_inputting(at);
            return;
        }
        let narrowed = self.word_list(at, WordListKind::Dictionary, words.original_cursor);
        self.commit_only_word_or_list(narrowed);
    }
}
