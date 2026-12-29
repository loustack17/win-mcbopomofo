//! Keys of the modes that collect typed text of their own.

use super::{Session, Sources};
use crate::input_modes::{InputMode, Outcome};
use crate::key::Key;
use crate::state::{Entry, List, Panel, State};

impl Session {
    /// Returns false when no such mode is active, or it leaves the key to the
    /// shown candidates.
    pub(super) fn press_in_entry(&mut self, at: Sources, key: Key) -> bool {
        let (mode, typed, shown, highlight) = match &self.state {
            State::Big5(code) => (InputMode::Big5, code, 0, 0),
            State::Listing(panel) => {
                let (mode, entry) = match &panel.list {
                    List::Number(entry) => (InputMode::Number, entry),
                    List::Transliteration(entry) => (InputMode::IcuTransform, entry),
                    _ => return false,
                };
                (mode, &entry.typed, entry.candidates.len(), panel.highlight)
            }
            _ => return false,
        };
        match mode.press(typed, shown, key.code) {
            Outcome::NotHandled => return false,
            Outcome::Refused => self.beep(),
            Outcome::Changed(typed) => self.show_typed(at, mode, typed, highlight),
            Outcome::Committed(text) => self.commit(text),
            Outcome::Failed => {
                self.beep();
                self.commit_shown_text();
            }
            Outcome::Left => self.discard(),
        }
        true
    }

    /// The highlight stays while the new candidates reach that far.
    fn show_typed(&mut self, at: Sources, mode: InputMode, typed: String, highlight: usize) {
        let candidates = mode.candidates(at.dictionary, &typed, || at.now);
        let highlight = if highlight < candidates.len() {
            highlight
        } else {
            0
        };
        let entry = Entry { typed, candidates };
        let list = match mode {
            InputMode::Big5 => return self.enter(State::Big5(entry.typed)),
            InputMode::Number => List::Number(entry),
            InputMode::IcuTransform => List::Transliteration(entry),
        };
        self.enter(State::Listing(Panel { list, highlight }));
    }
}
