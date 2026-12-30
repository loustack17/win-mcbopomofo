//! What a key asks of the shown list.

use super::{Session, Sources};
use crate::key::{self, Key, KeyName};
use crate::punctuation;
use crate::settings::SelectionAction;
use crate::state::{Choice, List, Panel, PhraseAction, WordList, WordListKind};

#[derive(Debug)]
pub(super) enum Command {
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
pub(super) enum Motion {
    Previous,
    Next,
    PreviousPage,
    NextPage,
    First,
    Last,
}

impl Session {
    pub(super) fn command_for(&self, at: Sources, panel: &Panel, key: Key) -> Command {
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
        let words = panel.list.words_of(WordListKind::Dictionary);
        words.filter(|_| !self.settings.is_plain_bopomofo())
    }

    fn highlight_by_letter(&self, panel: &Panel, key: Key) -> Option<Command> {
        panel.list.words_of(WordListKind::Dictionary)?;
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
            let keys = self.settings.selection_keys.as_str().bytes();
            keys.take(self.settings.page_size)
                .position(|selection_key| selection_key == code)?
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
        match key.code {
            b'?' => self.command_for_look_up(panel),
            b'+' | b'=' => self.command_for_edit(panel, PhraseAction::Boost),
            b'-' | b'_' => self.command_for_edit(panel, PhraseAction::Exclude),
            _ => None,
        }
    }

    fn command_for_look_up(&self, panel: &Panel) -> Option<Command> {
        let words = self.editable_words(panel)?;
        Some(match spelled_word(words, panel.highlight) {
            None => Command::Ignore,
            Some(_) if self.services.is_empty() => Command::Beep,
            Some(_) => Command::LookUp,
        })
    }

    fn command_for_edit(&self, panel: &Panel, action: PhraseAction) -> Option<Command> {
        let words = self.editable_words(panel)?;
        // Only a phrase the dictionary shows unchanged can be edited.
        let is_editable = spelled_word(words, panel.highlight)
            .is_some_and(|word| word.reading.contains('-') && word.value == word.raw_value);
        Some(if is_editable {
            Command::EditPhrase(action)
        } else {
            Command::Ignore
        })
    }

    fn command_for_other(&self, at: Sources, panel: &Panel, key: Key) -> Command {
        match &panel.list {
            List::Associated(_) if !key.shift => Command::Type,
            List::FollowUps(_) if !key.shift => Command::DismissAndType,
            list if list.words_of(WordListKind::Dictionary).is_some()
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
    panel.list.words_of(WordListKind::Punctuation)?;
    let character = key.character()?;
    if character == '`' {
        return Some(Command::OpenFeatureMenu);
    }
    let reading = punctuation::in_list(character);
    at.words()
        .knows(&reading)
        .then_some(Command::NarrowPunctuation(reading))
}

/// The word at the index, unless it is a symbol, which can be neither looked
/// up nor kept as a phrase.
fn spelled_word(words: &WordList, index: usize) -> Option<&Choice> {
    let word = words.choices.get(index);
    word.filter(|word| !punctuation::is_symbol_reading(&word.reading))
}

/// The digit of a Shift+digit key, as the US layout types it.
fn shifted_digit_slot(key: Key) -> Option<usize> {
    const DIGITS: &[u8] = b"123456789";
    let symbols = &key::SHIFTED_DIGITS[..DIGITS.len()];
    let position = |keys: &[u8]| keys.iter().position(|&code| code == key.code);
    key.shift
        .then(|| position(DIGITS).or_else(|| position(symbols)))?
}
