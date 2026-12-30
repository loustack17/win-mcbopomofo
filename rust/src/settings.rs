//! What the user chose about typing and about the candidate window.

use crate::composed_text::OutputForm;
use crate::keyboard_layout::KeyboardLayout;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum TypingMode {
    #[default]
    McBopomofo,
    /// Every syllable is chosen on its own and committed at once.
    PlainBopomofo,
}

/// The keys that move the highlight in addition to the arrow keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum SelectionAction {
    #[default]
    None,
    Jk,
    Hl,
}

/// The keys that select the candidates of a page, one of the offered sets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum SelectionKeys {
    #[default]
    Digits,
    HomeRow,
    BottomRow,
}

impl SelectionKeys {
    /// In the order of the candidates they select.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Digits => "123456789",
            Self::HomeRow => "asdfghjkl",
            Self::BottomRow => "asdfzxcvb",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a switch of its own in the settings"
)]
pub struct SessionSettings {
    pub typing_mode: TypingMode,
    pub layout: KeyboardLayout,
    pub selects_after_cursor: bool,
    pub moves_cursor_after_selection: bool,
    pub composes_uppercase_letters: bool,
    pub escape_clears_all: bool,
    pub shift_enter_offers_phrases: bool,
    /// What Ctrl+Enter commits, when it does anything.
    pub ctrl_enter: Option<OutputForm>,
    pub offers_associated_phrases: bool,
    pub half_width_punctuation: bool,
    pub repeated_punctuation_cycles: bool,
    pub space_chooses_candidates: bool,
    pub orders_by_usage: bool,
    pub font_annotation: bool,
    pub selection_keys: SelectionKeys,
    pub page_size: usize,
    pub selection_action: SelectionAction,
    pub vertical_window: bool,
}

impl Default for SessionSettings {
    fn default() -> Self {
        Self {
            typing_mode: TypingMode::McBopomofo,
            layout: KeyboardLayout::Standard,
            selects_after_cursor: false,
            moves_cursor_after_selection: false,
            composes_uppercase_letters: false,
            escape_clears_all: false,
            shift_enter_offers_phrases: true,
            ctrl_enter: None,
            offers_associated_phrases: false,
            half_width_punctuation: false,
            repeated_punctuation_cycles: false,
            space_chooses_candidates: true,
            orders_by_usage: false,
            font_annotation: false,
            selection_keys: SelectionKeys::Digits,
            page_size: 9,
            selection_action: SelectionAction::None,
            vertical_window: false,
        }
    }
}

impl SessionSettings {
    pub fn is_plain_bopomofo(&self) -> bool {
        self.typing_mode == TypingMode::PlainBopomofo
    }

    pub fn orders_candidates_by_usage(&self) -> bool {
        self.orders_by_usage && !self.is_plain_bopomofo()
    }
}

/// Everything the settings file holds. The default is what a user without the
/// file gets.
#[derive(Clone, Debug, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a switch of its own in the settings"
)]
pub struct Settings {
    pub session: SessionSettings,
    pub candidate_font_size: i32,
    pub beep_on_error: bool,
    pub shift_toggles_open_close: bool,
    pub server_logging: bool,
    pub chinese_conversion: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            session: SessionSettings {
                orders_by_usage: true,
                ..SessionSettings::default()
            },
            candidate_font_size: 16,
            beep_on_error: true,
            shift_toggles_open_close: true,
            server_logging: false,
            chinese_conversion: false,
        }
    }
}
