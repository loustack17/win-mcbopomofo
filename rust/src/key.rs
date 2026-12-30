//! A key press as the input method sees it.

use crate::composition::{CursorMove, Deletion};

pub const BACKSPACE: u8 = 0x08;
pub const TAB: u8 = b'\t';
pub const RETURN: u8 = b'\r';
pub const ESCAPE: u8 = 0x1B;
pub const SPACE: u8 = b' ';
pub const DELETE: u8 = 0x7F;
/// Shift+1 to Shift+0 on the US layout.
pub const SHIFTED_DIGITS: &[u8] = b"!@#$%^&*()";

/// The keys that have no character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the keys")]
pub enum KeyName {
    #[default]
    Other,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Key {
    /// Zero for a key without a character. A shifted letter or symbol is its own
    /// character, without `shift`.
    pub code: u8,
    pub name: KeyName,
    pub shift: bool,
    pub ctrl: bool,
    pub from_number_pad: bool,
}

impl Key {
    /// The character of a key pressed on the main keyboard without modifiers.
    pub fn plain_code(self) -> Option<u8> {
        let is_plain = !(self.shift || self.ctrl || self.from_number_pad);
        (is_plain && self.code != 0).then_some(self.code)
    }

    /// The typed character, if it can be part of a punctuation reading.
    pub fn character(self) -> Option<char> {
        let is_printable = self.code.is_ascii_graphic() || self.code == SPACE;
        is_printable.then(|| char::from(self.code))
    }

    pub fn is_return(self) -> bool {
        self.code == RETURN
    }

    pub fn is_shift_return(self) -> bool {
        self.is_return() && self.shift
    }

    /// Leaves a list or a menu.
    pub fn is_cancel(self) -> bool {
        matches!(self.code, ESCAPE | BACKSPACE)
    }

    pub fn opens_feature_menu(self) -> bool {
        self.code == b'\\' && self.ctrl
    }

    pub fn cursor_move(self) -> Option<CursorMove> {
        match self.name {
            KeyName::Left => Some(CursorMove::Left),
            KeyName::Right => Some(CursorMove::Right),
            KeyName::Home => Some(CursorMove::Home),
            KeyName::End => Some(CursorMove::End),
            _ => None,
        }
    }

    pub fn deletion(self) -> Option<Deletion> {
        match self.code {
            BACKSPACE => Some(Deletion::BeforeCursor),
            DELETE => Some(Deletion::AfterCursor),
            _ => None,
        }
    }
}
