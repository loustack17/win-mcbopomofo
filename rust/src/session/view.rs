//! What the UI shows of a session.

use std::borrow::Cow;
use std::ops::Range;

use super::Session;
use crate::features::FEATURES;
use crate::state::{Below, List, Panel, PhraseAction, PhraseMenu, State};

/// How the items of a list are selected, as the window has to show it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub enum SelectionStyle {
    #[default]
    Standard,
    ShiftDigits,
    ShiftReturn,
}

#[derive(Debug, Default)]
pub struct View<'a> {
    pub text: Cow<'a, str>,
    /// In bytes.
    pub cursor: usize,
    pub tooltip: &'a str,
    pub hint: &'a str,
    /// In bytes.
    pub mark: Option<Range<usize>>,
    pub candidates: Vec<&'a str>,
    pub highlight: Option<usize>,
    pub selection_style: SelectionStyle,
    pub force_vertical: bool,
}

impl Session {
    pub fn view(&self) -> View<'_> {
        match &self.state {
            State::Empty => View::default(),
            State::Inputting => View {
                tooltip: &self.preedit.tooltip,
                ..self.composed_view()
            },
            State::Marking(marked) => View {
                tooltip: &self.preedit.tooltip,
                mark: Some(marked.bytes.clone()),
                ..self.composed_view()
            },
            State::Big5(code) => labelled_view("[Big5碼] ", code),
            State::Listing(panel) => self.list_view(panel),
        }
    }

    fn composed_view(&self) -> View<'_> {
        View {
            text: Cow::Borrowed(&self.preedit.text),
            cursor: self.preedit.cursor,
            ..View::default()
        }
    }

    fn list_view<'a>(&'a self, panel: &'a Panel) -> View<'a> {
        let around = match &panel.list {
            List::Words(_) => self.composed_view(),
            List::Associated(associated) => View {
                tooltip: self.tooltip_below(&associated.below),
                hint: &associated.prefix_value,
                ..self.composed_view()
            },
            List::Services { below, .. } => View {
                tooltip: self.tooltip_below(below),
                ..self.composed_view()
            },
            List::PhraseMenu(menu) => View {
                tooltip: match menu.action {
                    PhraseAction::Boost => &self.messages.boost_prompt,
                    PhraseAction::Exclude => &self.messages.exclude_prompt,
                },
                ..self.composed_view()
            },
            List::Number(entry) => labelled_view("[數字] ", &entry.typed),
            List::Transliteration(entry) => labelled_view("[文字轉換] ", &entry.typed),
            List::FollowUps(_) | List::Features | List::Dates(_) => View::default(),
        };
        let candidates = self.shown_items(&panel.list);
        View {
            highlight: (!candidates.is_empty()).then_some(panel.highlight),
            candidates,
            selection_style: selection_style(&panel.list),
            force_vertical: panel.list.is_forced_vertical(),
            ..around
        }
    }

    fn tooltip_below(&self, below: &Below) -> &str {
        match below {
            Below::Inputting | Below::Marking(_) => &self.preedit.tooltip,
            Below::List(_) => "",
        }
    }

    fn shown_items<'a>(&'a self, list: &'a List) -> Vec<&'a str> {
        let shown = list.shown_length(self.services.len());
        match list {
            List::Words(words) => words.choices.iter().map(|choice| &*choice.value).collect(),
            List::Associated(associated) => {
                let phrases = associated.phrases.iter().take(shown);
                phrases.map(|choice| &*choice.value).collect()
            }
            List::FollowUps(endings) => endings.iter().map(|choice| &*choice.value).collect(),
            List::Services { .. } => self.services.iter().map(String::as_str).collect(),
            List::PhraseMenu(menu) => self.menu_items(menu),
            List::Features => FEATURES.iter().map(|feature| feature.name()).collect(),
            List::Dates(dates) => dates.iter().map(String::as_str).collect(),
            List::Number(entry) | List::Transliteration(entry) => {
                entry.candidates.iter().map(String::as_str).collect()
            }
        }
    }

    fn menu_items(&self, menu: &PhraseMenu) -> Vec<&str> {
        let confirm = match menu.action {
            PhraseAction::Boost => &self.messages.boost,
            PhraseAction::Exclude => &self.messages.exclude,
        };
        vec![confirm, &self.messages.cancel]
    }
}

/// The text of an input mode, with the cursor at its end.
fn labelled_view<'a>(label: &str, typed: &str) -> View<'a> {
    let text = format!("{label}{typed}");
    View {
        cursor: text.len(),
        text: Cow::Owned(text),
        ..View::default()
    }
}

fn selection_style(list: &List) -> SelectionStyle {
    match list {
        List::Associated(associated) if associated.is_hint => SelectionStyle::ShiftReturn,
        _ if list.is_selected_with_shift() => SelectionStyle::ShiftDigits,
        _ => SelectionStyle::Standard,
    }
}
