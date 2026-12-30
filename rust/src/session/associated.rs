//! Offering the associated phrases that continue a word.

use super::{Effect, Session, Sources};
use crate::completions::{self, Completion};
use crate::state::{AssociatedList, Below, Choice, List, Panel, State};

impl Session {
    /// Offers the first phrase that continues what was just typed or chosen.
    /// Nobody asked, so finding none is not an error.
    pub(super) fn offer_hint(&mut self, at: Sources) {
        if self.settings.offers_associated_phrases {
            self.offer_before_cursor(at, true);
        }
    }

    /// Shift+Enter asks for the phrases, so finding none is an error.
    pub(super) fn ask_for_associated(&mut self, at: Sources) {
        if !matches!(self.state, State::Inputting) || !self.offer_before_cursor(at, false) {
            self.beep();
        }
    }

    /// Returns false when nothing continues the text before the cursor.
    fn offer_before_cursor(&mut self, at: Sources, is_hint: bool) -> bool {
        let Some(found) = completions::before_cursor(&self.composition, at.dictionary) else {
            return false;
        };
        self.lay_out(at);
        self.show_list(List::Associated(AssociatedList {
            position: found.position,
            prefix: found.prefix,
            phrases: choices(found.phrases),
            is_hint,
            below: Below::Inputting,
        }));
        true
    }

    /// Offers the phrases that continue the highlighted candidate.
    pub(super) fn offer_for_candidate(&mut self, at: Sources) {
        let Some((words, word)) = self.highlighted_word() else {
            return;
        };
        let phrases = choices(completions::continuing(at.dictionary, word.word()));
        if phrases.is_empty() {
            return;
        }
        let position = self.composition.candidate_position(words.original_cursor);
        let prefix = Completion {
            reading: word.reading.clone(),
            value: word.value.clone(),
        };
        let Some(below) = self.take_panel() else {
            return;
        };
        self.show_list(List::Associated(AssociatedList {
            position,
            prefix,
            phrases,
            is_hint: false,
            below: Below::List(Box::new(below)),
        }));
    }

    /// Shows the whole list of a hint.
    pub(super) fn expand_hint(&mut self) {
        if let State::Listing(Panel {
            list: List::Associated(associated),
            ..
        }) = &mut self.state
        {
            associated.is_hint = false;
            self.effects.push(Effect::Redraw);
        }
    }

    /// Plain Bopomofo offers what can follow the word it has committed.
    pub(super) fn offer_follow_ups(&mut self, at: Sources, committed: &Choice) {
        if !self.settings.offers_associated_phrases {
            return;
        }
        let endings = choices(completions::endings(at.dictionary, committed.word()));
        if !endings.is_empty() {
            self.show_list(List::FollowUps(endings));
        }
    }
}

fn choices(completions: Vec<Completion>) -> Vec<Choice> {
    completions.into_iter().map(Choice::from).collect()
}
