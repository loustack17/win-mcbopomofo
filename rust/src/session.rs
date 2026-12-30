//! One input session: the composition, the settings and what is on screen. A
//! key press, a click or a change of settings moves it to another state and
//! returns what has to happen outside of it.

mod associated;
mod commands;
mod entry;
mod marking;
mod panel;
mod punctuation_keys;
mod reading_keys;
mod selection;
mod typing;
mod view;

use std::path::PathBuf;

use crate::annotation::{AnnotationUse, Annotator};
use crate::composed_text::{Composed, FontAnnotation};
use crate::composition::Composition;
use crate::dictionary::{Dictionary, Words};
use crate::icu::Timestamp;
use crate::key::Key;
use crate::messages::{self, Messages};
use crate::settings::SessionSettings;
use crate::state::{Choice, List, Panel, State, WordList, WordListKind};

pub use view::{SelectionStyle, View};

/// What a session reads but does not own.
#[derive(Clone, Copy, Debug)]
pub struct Sources<'a> {
    pub dictionary: &'a Dictionary,
    pub annotator: Option<&'a Annotator>,
    pub now: Timestamp,
}

impl<'a> Sources<'a> {
    fn words(self) -> Words<'a> {
        Words {
            dictionary: self.dictionary,
            now: self.now,
        }
    }
}

/// Something to do outside of the session, in the order returned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Forget what is shown, before anything that follows.
    ClearUi,
    /// What is shown has changed.
    Redraw,
    Commit(String),
    Beep,
    AddUserPhrase {
        reading: String,
        phrase: String,
    },
    ExcludeUserPhrase {
        reading: String,
        phrase: String,
    },
    /// `service` counts through the names given to the session.
    LookUp {
        service: usize,
        phrase: String,
    },
    UsageNotSaved,
}

/// The composed text as last laid out.
#[derive(Debug, Default)]
struct Preedit {
    text: String,
    /// In bytes.
    cursor: usize,
    tooltip: String,
}

#[derive(Debug, Default)]
pub struct Session {
    composition: Composition,
    settings: SessionSettings,
    messages: Messages,
    services: Vec<String>,
    state: State,
    /// Laid out on entering a state, so that it is the text that was shown even
    /// after a change of settings.
    preedit: Preedit,
    effects: Vec<Effect>,
}

impl Session {
    pub fn set_messages(&mut self, messages: Messages) {
        self.messages = messages;
    }

    /// The names of the dictionaries a phrase can be looked up in.
    pub fn set_services(&mut self, services: Vec<String>) {
        self.services = services;
    }

    pub fn set_usage_path(&mut self, path: Option<PathBuf>) {
        self.composition.set_usage_path(path);
    }

    /// Returns whether the key was consumed.
    pub fn press(&mut self, at: Sources, key: Key) -> (bool, Vec<Effect>) {
        let consumed = match &self.state {
            State::Big5(_) if !key.opens_feature_menu() => {
                self.press_in_entry(at, key);
                true
            }
            State::Listing(_) => self.press_in_entry(at, key) || self.press_in_list(at, key),
            _ => self.type_key(at, key),
        };
        (consumed, self.take_effects())
    }

    /// Selects an item of the shown list, as a click does.
    pub fn select(&mut self, at: Sources, index: usize) -> Vec<Effect> {
        self.select_item(at, index);
        self.take_effects()
    }

    /// Commits what is composed, as when the focus is lost.
    pub fn reset(&mut self, at: Sources) -> Vec<Effect> {
        self.withdraw_punctuation_list(at);
        self.commit_shown_text();
        self.take_effects()
    }

    pub fn configure(&mut self, at: Sources, settings: SessionSettings) -> Vec<Effect> {
        let had_reading = self.has_reading();
        self.composition.reading_mut().set_layout(settings.layout);
        self.composition
            .set_selects_after_cursor(settings.selects_after_cursor);
        self.composition
            .set_orders_by_usage(settings.orders_candidates_by_usage());
        self.settings = settings;
        if had_reading && !self.has_reading() {
            self.show_remaining(at);
        }
        self.take_effects()
    }

    fn has_reading(&self) -> bool {
        !self.composition.reading().syllable().is_empty()
    }

    fn is_composition_empty(&self) -> bool {
        !self.has_reading() && self.composition.readings().is_empty()
    }

    /// What the punctuation list shows as composed was not chosen, so it must
    /// not be committed.
    fn withdraw_punctuation_list(&mut self, at: Sources) {
        let is_shown = matches!(&self.state, State::Listing(panel)
            if panel.list.words_of(WordListKind::Punctuation).is_some());
        if !is_shown {
            return;
        }
        self.composition.delete_candidate_reading(at.words());
        self.lay_out(at);
        self.state = State::Inputting;
    }

    fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    fn beep(&mut self) {
        self.effects.push(Effect::Beep);
    }

    fn enter(&mut self, state: State) {
        self.state = state;
        self.effects.push(Effect::Redraw);
    }

    fn show_list(&mut self, list: List) {
        self.enter(State::Listing(Panel::new(list)));
    }

    /// Takes the shown list, to be replaced by the caller.
    fn take_panel(&mut self) -> Option<Panel> {
        match std::mem::take(&mut self.state) {
            State::Listing(panel) => Some(panel),
            other => {
                self.state = other;
                None
            }
        }
    }

    fn refuse(&mut self, at: Sources) {
        self.beep();
        self.show_inputting(at);
    }

    fn commit(&mut self, text: String) {
        self.composition.clear();
        self.effects.push(Effect::Commit(text));
        self.enter(State::Empty);
    }

    /// Commits the composed text as it is, and starts over.
    fn commit_composition(&mut self, at: Sources) {
        let text = self.composed(at).text;
        self.commit(text);
    }

    /// Leaves the current state without committing anything.
    fn discard(&mut self) {
        self.effects.push(Effect::ClearUi);
        self.enter(State::Empty);
    }

    /// Leaves the current state, committing the composed text it shows.
    fn commit_shown_text(&mut self) {
        self.composition.clear();
        self.effects.push(Effect::ClearUi);
        if self.state.shows_composed_text() && !self.preedit.text.is_empty() {
            let text = self.preedit.text.clone();
            self.effects.push(Effect::Commit(text));
        }
        self.enter(State::Empty);
    }

    fn open_feature_menu(&mut self) {
        self.commit_shown_text();
        self.show_list(List::Features);
    }

    fn annotation<'a>(&self, at: Sources<'a>) -> FontAnnotation<'a> {
        if self.settings.font_annotation {
            FontAnnotation::On(at.annotator)
        } else {
            FontAnnotation::Off
        }
    }

    fn composed(&self, at: Sources) -> Composed {
        self.composition.composed(self.annotation(at))
    }

    fn lay_out(&mut self, at: Sources) {
        let composed = self.composed(at);
        let tooltip = self.composing_tooltip(&composed);
        self.preedit = Preedit {
            text: composed.text,
            cursor: composed.cursor,
            tooltip,
        };
    }

    fn composing_tooltip(&self, composed: &Composed) -> String {
        let mut tooltip =
            composed
                .between_readings
                .as_ref()
                .map_or_else(String::new, |(before, after)| {
                    messages::fill(&self.messages.cursor_between_syllables, &[before, after])
                });
        if let Some(used) = composed.annotation {
            if !tooltip.is_empty() {
                tooltip.push_str(" / ");
            }
            tooltip.push_str(if used == AnnotationUse::Pua {
                &self.messages.font_annotation_advanced
            } else {
                &self.messages.font_annotation
            });
        }
        tooltip
    }

    fn show_inputting(&mut self, at: Sources) {
        self.lay_out(at);
        self.enter(State::Inputting);
    }

    /// What is left after a reading was removed.
    fn show_remaining(&mut self, at: Sources) {
        if self.is_composition_empty() {
            self.discard();
        } else {
            self.show_inputting(at);
        }
    }

    fn discard_composition(&mut self) {
        self.composition.clear();
        self.discard();
    }

    /// Plain Bopomofo commits the only word there is, which is returned, and
    /// otherwise asks which one.
    fn commit_only_word_or_list(&mut self, mut words: WordList) -> Option<Choice> {
        if words.choices.len() == 1
            && let Some(only) = words.choices.pop()
        {
            self.commit(only.value.clone());
            return Some(only);
        }
        self.show_list(List::Words(words));
        None
    }

    /// The candidates at the cursor, over the composed text as it is now.
    fn word_list(&mut self, at: Sources, kind: WordListKind, original_cursor: usize) -> WordList {
        self.lay_out(at);
        let candidates = self.composition.candidates();
        WordList {
            kind,
            choices: candidates.into_iter().map(Choice::from).collect(),
            original_cursor,
        }
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
