//! Offering the associated phrases that continue a word.

use super::typing::Scene;
use super::{Session, Sources};
use crate::completions::{self, Completion, PrefixSearch, Word};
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
    pub(super) fn ask_for_associated(&mut self, at: Sources, scene: &Scene) {
        if !matches!(scene, Scene::Inputting) || !self.offer_before_cursor(at, false) {
            self.beep();
        }
    }

    /// Returns false when nothing continues the text before the cursor.
    fn offer_before_cursor(&mut self, at: Sources, is_hint: bool) -> bool {
        match completions::prefix_before_cursor(&self.composition, at.dictionary) {
            PrefixSearch::NoWord | PrefixSearch::NothingContinues => false,
            PrefixSearch::Found {
                position,
                reading,
                value,
            } => {
                let prefix = Word {
                    reading: &reading,
                    value: &value,
                };
                let phrases = choices(completions::continuing(at.dictionary, prefix));
                self.lay_out(at);
                self.show_list(List::Associated(AssociatedList {
                    position,
                    prefix_reading: reading,
                    prefix_value: value,
                    phrases,
                    is_hint,
                    below: Below::Inputting,
                }));
                true
            }
        }
    }

    /// Offers the phrases that continue the highlighted candidate.
    pub(super) fn offer_for_candidate(&mut self, at: Sources) {
        let State::Listing(panel) = &self.state else {
            return;
        };
        let List::Words(words) = &panel.list else {
            return;
        };
        let Some(word) = words.choices.get(panel.highlight) else {
            return;
        };
        let prefix = Word {
            reading: &word.reading,
            value: &word.value,
        };
        let phrases = choices(completions::continuing(at.dictionary, prefix));
        if phrases.is_empty() {
            return;
        }
        let position = self.composition.candidate_position(words.original_cursor);
        let (reading, value) = (word.reading.clone(), word.value.clone());
        let Some(below) = self.take_panel() else {
            return;
        };
        self.show_list(List::Associated(AssociatedList {
            position,
            prefix_reading: reading,
            prefix_value: value,
            phrases,
            is_hint: false,
            below: Below::List(Box::new(below)),
        }));
    }

    /// Shows the whole list of a hint.
    pub(super) fn expand_hint(&mut self) {
        let Some(Panel { list, .. }) = self.take_panel() else {
            return;
        };
        let list = match list {
            List::Associated(associated) => List::Associated(AssociatedList {
                is_hint: false,
                ..associated
            }),
            other => other,
        };
        self.show_list(list);
    }

    /// Plain Bopomofo offers what can follow the word it has committed.
    pub(super) fn offer_follow_ups(&mut self, at: Sources, committed: &Choice) {
        if !self.settings.offers_associated_phrases {
            return;
        }
        let prefix = Word {
            reading: &committed.reading,
            value: &committed.value,
        };
        let endings = choices(completions::endings(at.dictionary, prefix));
        if !endings.is_empty() {
            self.show_list(List::FollowUps(endings));
        }
    }
}

/// Phrases show their value as the dictionary has it.
fn choices(completions: Vec<Completion>) -> Vec<Choice> {
    completions
        .into_iter()
        .map(|completion| Choice {
            raw_value: completion.value.clone(),
            reading: completion.reading,
            value: completion.value,
        })
        .collect()
}
