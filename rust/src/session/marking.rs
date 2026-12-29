//! Marking readings to add them as a phrase, or to look them up.

use super::{Effect, Preedit, Session, Sources};
use crate::composed_text::MarkingStatus;
use crate::messages;
use crate::reading_grid::join_readings;
use crate::state::{Below, List, Marked, State};

impl Session {
    /// Marks the readings between `begin` and the cursor.
    pub(super) fn show_marking(&mut self, at: Sources, begin: usize) {
        let annotation = self.annotation(at);
        let marking = self.composition.marking(at.words(), begin, annotation);
        self.preedit = Preedit {
            text: marking.text,
            cursor: marking.cursor,
            tooltip: self.marking_status_message(marking.status),
        };
        let start = marking.head.len();
        self.enter(State::Marking(Marked {
            begin,
            bytes: start..start + marking.marked.len(),
            phrase: marking.marked,
            reading: join_readings(&marking.readings),
            can_be_added: marking.status == MarkingStatus::Addable,
        }));
    }

    fn marking_status_message(&self, status: MarkingStatus) -> String {
        let messages = &self.messages;
        match status {
            MarkingStatus::UnavailableWithFontAnnotation => messages.marking_unavailable.clone(),
            MarkingStatus::TooShort { minimum } => {
                messages::fill(&messages.syllables_required, &[&minimum.to_string()])
            }
            MarkingStatus::TooLong { maximum } => {
                messages::fill(&messages.syllables_maximum, &[&maximum.to_string()])
            }
            MarkingStatus::AlreadyExists => messages.phrase_already_exists.clone(),
            MarkingStatus::Addable => messages.press_enter_to_add.clone(),
        }
    }

    pub(super) fn accept_marked(&mut self, at: Sources, marked: Marked) {
        if !marked.can_be_added {
            self.beep();
            self.show_marking(at, marked.begin);
            return;
        }
        self.effects.push(Effect::AddUserPhrase {
            reading: marked.reading,
            phrase: marked.phrase,
        });
        // A marking made backwards from the end returns there.
        let end = self.composition.readings().len();
        if marked.begin == end {
            self.composition.set_cursor(end);
        }
        self.show_inputting(at);
    }

    pub(super) fn look_up_marked(&mut self, marked: &Marked) {
        if self.services.is_empty() {
            self.beep();
            return;
        }
        self.show_list(List::Services {
            phrase: marked.phrase.clone(),
            below: Below::Marking(marked.clone()),
        });
    }
}
