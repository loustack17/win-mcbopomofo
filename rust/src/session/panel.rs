//! Keys while a list is on screen.

use super::typing::Scene;
use super::{Effect, Session, Sources};
use crate::key::{self, Key, KeyName};
use crate::punctuation;
use crate::settings::SelectionAction;
use crate::state::{
    Below, Choice, List, Panel, PhraseAction, PhraseMenu, State, WordList, WordListKind,
};

/// What a key asks of the shown list.
#[derive(Debug)]
enum Command {
    ExpandHint,
    DismissHint,
    Highlight(Motion),
    Select(usize),
    OfferAssociated,
    LookUp,
    Beep,
    EditPhrase(PhraseAction),
    Cancel,
    Discard,
    OpenFeatureMenu,
    NarrowPunctuation(String),
    /// Plain Bopomofo takes the highlighted word and types the key after it.
    SelectAndType,
    DismissAndType,
    Type,
    Ignore,
}

#[derive(Clone, Copy, Debug)]
enum Motion {
    Previous,
    Next,
    PreviousPage,
    NextPage,
    First,
    Last,
}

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
                return self.type_key(at, key, Scene::Inputting);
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
                return self.type_key(at, key, Scene::Blank);
            }
            Command::Type => {
                let scene = self.scene();
                return self.type_key(at, key, scene);
            }
            Command::Ignore => {}
        }
        true
    }

    fn command_for(&self, at: Sources, panel: &Panel, key: Key) -> Command {
        if let List::Associated(associated) = &panel.list
            && associated.is_hint
        {
            return command_for_hint(key);
        }
        if panel.list.shown_length(self.services.len()) == 0 {
            return if key.is_cancel() {
                Command::Discard
            } else {
                Command::Ignore
            };
        }
        self.highlight_by_letter(panel, key)
            .or_else(|| self.selection_by_key(panel, key))
            .or_else(|| self.command_for_return(panel, key))
            .or_else(|| key.is_cancel().then_some(Command::Cancel))
            .or_else(|| command_for_punctuation_list(at, panel, key))
            .or_else(|| (key.code == key::SPACE).then_some(Command::Highlight(Motion::NextPage)))
            .or_else(|| self.navigation(panel, key).map(Command::Highlight))
            .or_else(|| self.command_for_word(panel, key))
            .unwrap_or_else(|| self.command_for_other(at, panel, key))
    }

    /// The word list of `McBopomofo`, which has commands of its own.
    fn editable_words<'a>(&self, panel: &'a Panel) -> Option<&'a WordList> {
        match &panel.list {
            List::Words(words)
                if words.kind == WordListKind::Dictionary && !self.settings.is_plain_bopomofo() =>
            {
                Some(words)
            }
            _ => None,
        }
    }

    fn highlight_by_letter(&self, panel: &Panel, key: Key) -> Option<Command> {
        let is_word_list =
            matches!(&panel.list, List::Words(words) if words.kind == WordListKind::Dictionary);
        if !is_word_list {
            return None;
        }
        let motion = match (
            self.settings.selection_action,
            key.code.to_ascii_lowercase(),
        ) {
            (SelectionAction::Jk, b'j') | (SelectionAction::Hl, b'h') => Motion::Previous,
            (SelectionAction::Jk, b'k') | (SelectionAction::Hl, b'l') => Motion::Next,
            _ => return None,
        };
        Some(Command::Highlight(motion))
    }

    /// The selection keys count from the first item of the highlighted page.
    fn selection_by_key(&self, panel: &Panel, key: Key) -> Option<Command> {
        let slot = if panel.list.is_selected_with_shift() {
            shifted_digit_slot(key)?
        } else {
            let code = key.code.to_ascii_lowercase();
            let keys = self.settings.selection_keys.iter();
            keys.take(self.settings.page_size)
                .position(|&selection_key| selection_key == code)?
        };
        let page_start = panel.highlight - panel.highlight % self.settings.page_size;
        Some(Command::Select(page_start + slot))
    }

    fn command_for_return(&self, panel: &Panel, key: Key) -> Option<Command> {
        if !key.is_return() {
            None
        } else if key.shift && self.editable_words(panel).is_some() {
            Some(Command::OfferAssociated)
        } else {
            Some(Command::Select(panel.highlight))
        }
    }

    fn navigation(&self, panel: &Panel, key: Key) -> Option<Motion> {
        let is_vertical = self.settings.vertical_window || panel.list.is_forced_vertical();
        Some(match (key.name, is_vertical) {
            (KeyName::Home, _) => Motion::First,
            (KeyName::End, _) => Motion::Last,
            (KeyName::PageUp, _) | (KeyName::Left, true) | (KeyName::Up, false) => {
                Motion::PreviousPage
            }
            (KeyName::PageDown, _) | (KeyName::Right, true) | (KeyName::Down, false) => {
                Motion::NextPage
            }
            (KeyName::Up, true) | (KeyName::Left, false) => Motion::Previous,
            (KeyName::Down, true) | (KeyName::Right, false) => Motion::Next,
            (KeyName::Other, _) => return None,
        })
    }

    /// `?` looks the highlighted word up; `+` and `-` boost or exclude it.
    fn command_for_word(&self, panel: &Panel, key: Key) -> Option<Command> {
        let action = match key.code {
            b'?' => None,
            b'+' | b'=' => Some(PhraseAction::Boost),
            b'-' | b'_' => Some(PhraseAction::Exclude),
            _ => return None,
        };
        let word = self.editable_words(panel)?.choices.get(panel.highlight);
        let word = word.filter(|word| !punctuation::is_symbol_reading(&word.reading));
        Some(match (action, word) {
            (None, Some(_)) if self.services.is_empty() => Command::Beep,
            (None, Some(_)) => Command::LookUp,
            // Only a phrase the dictionary shows unchanged can be edited.
            (Some(action), Some(word))
                if word.reading.contains('-') && word.value == word.raw_value =>
            {
                Command::EditPhrase(action)
            }
            _ => Command::Ignore,
        })
    }

    fn command_for_other(&self, at: Sources, panel: &Panel, key: Key) -> Command {
        match &panel.list {
            List::Associated(_) if !key.shift => Command::Type,
            List::FollowUps(_) if !key.shift => Command::DismissAndType,
            List::Words(words)
                if words.kind == WordListKind::Dictionary
                    && self.settings.is_plain_bopomofo()
                    && self.starts_new_input(at, key) =>
            {
                Command::SelectAndType
            }
            _ => Command::Ignore,
        }
    }

    fn starts_new_input(&self, at: Sources, key: Key) -> bool {
        if self.composition.reading().accepts(key.code) {
            return true;
        }
        key.character().is_some_and(|character| {
            let punctuation = punctuation::full_width(self.settings.layout, character);
            punctuation.iter().any(|reading| at.words().knows(reading))
                || (character.is_ascii_uppercase()
                    && at.words().knows(&punctuation::letter(character)))
        })
    }

    fn select_and_type(&mut self, at: Sources, key: Key) {
        let State::Listing(panel) = &self.state else {
            return;
        };
        self.select_item(at, panel.highlight);
        self.composition.clear();
        self.type_key(at, key, Scene::Blank);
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

    fn take_highlighted_word(&mut self) -> Option<(Choice, Panel)> {
        let State::Listing(panel) = &self.state else {
            return None;
        };
        let List::Words(words) = &panel.list else {
            return None;
        };
        let word = words.choices.get(panel.highlight)?.clone();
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
            | List::Transliteration(_) => self.cancel_words(at, 0),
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
        if self.is_composition_empty() {
            self.discard();
        } else {
            self.show_inputting(at);
        }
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

/// Any other key than these dismisses the hint and is typed.
fn command_for_hint(key: Key) -> Command {
    if key.code == key::TAB {
        Command::ExpandHint
    } else if key.is_shift_return() {
        Command::Select(0)
    } else {
        Command::DismissHint
    }
}

fn command_for_punctuation_list(at: Sources, panel: &Panel, key: Key) -> Option<Command> {
    match &panel.list {
        List::Words(words) if words.kind == WordListKind::Punctuation => {}
        _ => return None,
    }
    let character = key.character()?;
    if character == '`' {
        return Some(Command::OpenFeatureMenu);
    }
    let reading = punctuation::in_list(character);
    at.words()
        .knows(&reading)
        .then_some(Command::NarrowPunctuation(reading))
}

/// The digit of a Shift+digit key, as the US layout types it.
fn shifted_digit_slot(key: Key) -> Option<usize> {
    const SYMBOLS: &[u8] = b"!@#$%^&*(";
    const DIGITS: &[u8] = b"123456789";
    let position = |keys: &[u8]| keys.iter().position(|&code| code == key.code);
    key.shift
        .then(|| position(DIGITS).or_else(|| position(SYMBOLS)))?
}
