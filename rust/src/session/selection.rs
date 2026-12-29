//! Selecting an item of the shown list, by key or by click.

use super::{Effect, Session, Sources};
use crate::completions::{self, Word};
use crate::composition::CursorAfterChoice;
use crate::features::{self, FEATURES, Feature};
use crate::state::{AssociatedList, Choice, Entry, List, Panel, PhraseAction, PhraseMenu, State};

impl Session {
    /// Does nothing when the shown list has no such item.
    pub(super) fn select_item(&mut self, at: Sources, index: usize) {
        let services = self.services.len();
        let is_item = matches!(&self.state, State::Listing(panel)
            if index < panel.list.length(services));
        if !is_item {
            return;
        }
        let Some(Panel { list, .. }) = self.take_panel() else {
            return;
        };
        match list {
            List::Words(mut words) => {
                let choice = words.choices.swap_remove(index);
                self.choose_word(at, &choice, words.original_cursor);
            }
            List::FollowUps(mut endings) => {
                let choice = endings.swap_remove(index);
                self.choose_word(at, &choice, 0);
            }
            List::Associated(associated) => self.complete_phrase(at, &associated, index),
            List::Services { phrase, below } => {
                self.effects.push(Effect::LookUp {
                    service: index,
                    phrase,
                });
                self.return_to(at, below);
            }
            List::PhraseMenu(menu) => self.answer_phrase_menu(at, menu, index),
            List::Features => self.open_feature(at, FEATURES[index]),
            List::Dates(mut dates) => self.commit(dates.swap_remove(index)),
            List::Number(mut entry) | List::Transliteration(mut entry) => {
                self.commit(entry.candidates.swap_remove(index));
            }
        }
    }

    fn choose_word(&mut self, at: Sources, choice: &Choice, original_cursor: usize) {
        if self.settings.is_plain_bopomofo() {
            self.commit_word(choice);
            self.offer_follow_ups(at, choice);
            return;
        }
        let cursor_after = if self.settings.moves_cursor_after_selection {
            CursorAfterChoice::WordEnd
        } else {
            CursorAfterChoice::At(original_cursor)
        };
        let (reading, value) = (&choice.reading, &choice.value);
        self.composition
            .choose(reading, value, cursor_after, at.now);
        if self.settings.orders_by_usage
            && !self
                .composition
                .record_selection(reading, value, &choice.raw_value)
        {
            self.effects.push(Effect::UsageNotSaved);
        }
        self.show_inputting(at);
        self.offer_hint(at);
    }

    /// Plain Bopomofo commits each word as it is chosen.
    pub(super) fn commit_word(&mut self, choice: &Choice) {
        self.composition.clear();
        self.commit(choice.value.clone());
    }

    fn complete_phrase(&mut self, at: Sources, associated: &AssociatedList, index: usize) {
        let phrase = &associated.phrases[index];
        let prefix = Word {
            reading: &associated.prefix_reading,
            value: &associated.prefix_value,
        };
        let phrase = Word {
            reading: &phrase.reading,
            value: &phrase.value,
        };
        let position = associated.position;
        completions::insert(&mut self.composition, at.words(), position, prefix, phrase);
        self.show_inputting(at);
    }

    fn answer_phrase_menu(&mut self, at: Sources, menu: PhraseMenu, index: usize) {
        if index != PhraseMenu::CONFIRM {
            self.enter(State::Listing(*menu.below));
            return;
        }
        let PhraseMenu {
            action,
            reading,
            phrase,
            below,
        } = menu;
        self.effects.push(match action {
            PhraseAction::Boost => Effect::AddUserPhrase { reading, phrase },
            PhraseAction::Exclude => Effect::ExcludeUserPhrase { reading, phrase },
        });
        if let List::Words(words) = below.list {
            self.composition.set_cursor(words.original_cursor);
        }
        self.show_inputting(at);
    }

    fn open_feature(&mut self, at: Sources, feature: Feature) {
        match feature {
            Feature::Big5 => self.enter(State::Big5(String::new())),
            Feature::DateAndTime => self.show_list(List::Dates(features::dates(at.now))),
            Feature::Number => self.show_list(List::Number(Entry::default())),
            Feature::Transliteration => self.show_list(List::Transliteration(Entry::default())),
        }
    }
}
