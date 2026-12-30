//! What the input method is doing, and the lists and menus it shows.

use std::ops::Range;

use crate::completions::{Completion, Word};
use crate::features::FEATURES;
use crate::reading_grid::Candidate;

/// The longest word that a horizontal candidate window shows.
const HORIZONTAL_WORD_LENGTH: usize = 8;

#[derive(Debug, Default)]
pub enum State {
    #[default]
    Empty,
    Inputting,
    Marking(Marked),
    /// A Big5 code being typed.
    Big5(String),
    Listing(Panel),
}

impl State {
    /// Whether the composed text is on screen, and so is committed when the
    /// state is left.
    pub fn shows_composed_text(&self) -> bool {
        match self {
            Self::Inputting | Self::Marking(_) => true,
            Self::Listing(panel) => matches!(
                panel.list,
                List::Words(_)
                    | List::Associated(_)
                    | List::Services { .. }
                    | List::PhraseMenu { .. }
            ),
            Self::Empty | Self::Big5(_) => false,
        }
    }
}

/// A part of the composed text marked to be added as a phrase.
#[derive(Clone, Debug)]
pub struct Marked {
    /// The reading at which the marking started.
    pub begin: usize,
    /// In bytes of the composed text.
    pub bytes: Range<usize>,
    pub phrase: String,
    /// Joined, as a phrase is stored.
    pub reading: String,
    pub can_be_added: bool,
}

/// A list on screen and its highlighted item.
#[derive(Debug)]
pub struct Panel {
    pub list: List,
    pub highlight: usize,
}

impl Panel {
    pub fn new(list: List) -> Self {
        Self { list, highlight: 0 }
    }
}

#[derive(Debug)]
pub enum List {
    /// The words for the readings at the cursor, or the punctuation list.
    Words(WordList),
    Associated(AssociatedList),
    /// The phrases that Plain Bopomofo offers after committing a word.
    FollowUps(Vec<Choice>),
    /// The dictionaries in which a phrase can be looked up.
    Services {
        phrase: String,
        below: Below,
    },
    PhraseMenu(PhraseMenu),
    Features,
    Dates(Vec<String>),
    Number(Entry),
    Transliteration(Entry),
}

impl List {
    pub fn words_of(&self, kind: WordListKind) -> Option<&WordList> {
        match self {
            Self::Words(words) if words.kind == kind => Some(words),
            _ => None,
        }
    }

    /// The number of its items. `services` is the number of dictionaries.
    pub fn length(&self, services: usize) -> usize {
        match self {
            Self::Words(words) => words.choices.len(),
            Self::Associated(associated) => associated.phrases.len(),
            Self::FollowUps(endings) => endings.len(),
            Self::Services { .. } => services,
            Self::PhraseMenu(_) => PhraseMenu::ITEMS,
            Self::Features => FEATURES.len(),
            Self::Dates(dates) => dates.len(),
            Self::Number(entry) | Self::Transliteration(entry) => entry.candidates.len(),
        }
    }

    /// The number of items on screen: a hint shows only its first.
    pub fn shown_length(&self, services: usize) -> usize {
        match self {
            Self::Associated(associated) if associated.is_hint => self.length(services).min(1),
            _ => self.length(services),
        }
    }

    /// Whether the window has to show the list vertically.
    pub fn is_forced_vertical(&self) -> bool {
        match self {
            Self::Words(words) => words
                .choices
                .iter()
                .any(|choice| choice.value.chars().count() > HORIZONTAL_WORD_LENGTH),
            Self::Services { .. }
            | Self::Features
            | Self::Dates(_)
            | Self::Number(_)
            | Self::Transliteration(_) => true,
            Self::Associated(_) | Self::FollowUps(_) | Self::PhraseMenu(_) => false,
        }
    }

    /// Whether the digits are typed into the list, so that Shift selects.
    pub fn is_selected_with_shift(&self) -> bool {
        matches!(
            self,
            Self::FollowUps(_) | Self::Number(_) | Self::Transliteration(_)
        )
    }
}

#[derive(Clone, Debug)]
pub struct Choice {
    pub reading: String,
    pub value: String,
    pub raw_value: String,
}

impl Choice {
    pub fn word(&self) -> Word<'_> {
        Word {
            reading: &self.reading,
            value: &self.value,
        }
    }
}

/// Phrases show their value as the dictionary has it.
impl From<Completion> for Choice {
    fn from(completion: Completion) -> Self {
        Self {
            raw_value: completion.value.clone(),
            reading: completion.reading,
            value: completion.value,
        }
    }
}

impl From<Candidate<'_>> for Choice {
    fn from(candidate: Candidate) -> Self {
        Self {
            reading: candidate.reading.to_owned(),
            value: candidate.value.to_owned(),
            raw_value: candidate.raw_value.to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordListKind {
    Dictionary,
    Punctuation,
}

#[derive(Debug)]
pub struct WordList {
    pub kind: WordListKind,
    pub choices: Vec<Choice>,
    /// Where the cursor was before the list was opened.
    pub original_cursor: usize,
}

#[derive(Debug)]
pub struct AssociatedList {
    /// The reading before which the prefix ends.
    pub position: usize,
    /// The word before the position, which the phrases continue.
    pub prefix: Completion,
    pub phrases: Vec<Choice>,
    /// Offered unasked, showing the first phrase only.
    pub is_hint: bool,
    pub below: Below,
}

/// What a list was opened over, to return to.
#[derive(Debug)]
pub enum Below {
    Inputting,
    Marking(Marked),
    List(Box<Panel>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhraseAction {
    Boost,
    Exclude,
}

/// Asks to confirm a change to the user's phrases.
#[derive(Debug)]
pub struct PhraseMenu {
    pub action: PhraseAction,
    pub reading: String,
    pub phrase: String,
    pub below: Box<Panel>,
}

impl PhraseMenu {
    /// The action and Cancel.
    pub const ITEMS: usize = 2;
    pub const CONFIRM: usize = 0;
}

/// Text typed in a mode of its own, and what it stands for.
#[derive(Debug, Default)]
pub struct Entry {
    pub typed: String,
    pub candidates: Vec<String>,
}
