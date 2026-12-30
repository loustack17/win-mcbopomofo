//! Converts Bopomofo text, mixed with numbers and Latin words, to Taiwanese
//! Bopomofo Braille.

use crate::syllable::stands_alone;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notation {
    Unicode,
    Ascii,
}

impl Notation {
    fn number_sign(self) -> char {
        self.select(both('⠼', '#'))
    }

    fn capital_sign(self) -> char {
        self.select(both('⠠', ','))
    }

    fn select<T>(self, braille: InBothNotations<T>) -> T {
        match self {
            Self::Unicode => braille.unicode,
            Self::Ascii => braille.ascii,
        }
    }
}

#[derive(Clone, Copy)]
struct InBothNotations<T> {
    unicode: T,
    ascii: T,
}

const fn both<T>(unicode: T, ascii: T) -> InBothNotations<T> {
    InBothNotations { unicode, ascii }
}

type Cell = InBothNotations<char>;
type Cells = InBothNotations<&'static str>;

const FIRST_TONE: Cell = both('⠄', '\'');

const UNICODE_DIGITS: [char; 10] = ['⠴', '⠂', '⠆', '⠒', '⠲', '⠢', '⠖', '⠶', '⠦', '⠔'];

const UNICODE_LETTERS: [char; 26] = [
    '⠁', '⠃', '⠉', '⠙', '⠑', '⠋', '⠛', '⠓', '⠊', '⠚', '⠅', '⠇', '⠍', '⠝', '⠕', '⠏', '⠟', '⠗', '⠎',
    '⠞', '⠥', '⠧', '⠺', '⠭', '⠽', '⠵',
];

struct NumberMark {
    text: &'static str,
    braille: Cells,
}

const fn number_mark(text: &'static str, unicode: &'static str, ascii: &'static str) -> NumberMark {
    NumberMark {
        text,
        braille: both(unicode, ascii),
    }
}

const NUMBER_MARKS: [NumberMark; 3] = [
    number_mark(".", "⠨", "."),
    number_mark("%", "⠈⠴", "`%"),
    number_mark("°C", "⠘⠨⠡ ⠰⠠⠉", "~.* ;,c"),
];

/// Some consonants share a cell; the following medial tells them apart.
fn consonant(symbol: char) -> Option<Cell> {
    Some(match symbol {
        'ㄅ' => both('⠕', 'o'),
        'ㄆ' => both('⠏', 'p'),
        'ㄇ' => both('⠍', 'm'),
        'ㄈ' => both('⠟', 'q'),
        'ㄉ' => both('⠙', 'd'),
        'ㄊ' => both('⠋', 'f'),
        'ㄋ' => both('⠝', 'n'),
        'ㄌ' => both('⠉', 'c'),
        'ㄍ' | 'ㄐ' => both('⠅', 'k'),
        'ㄎ' => both('⠇', 'l'),
        'ㄏ' => both('⠗', 'r'),
        'ㄑ' | 'ㄘ' => both('⠚', 'j'),
        'ㄒ' | 'ㄙ' => both('⠑', 'e'),
        'ㄓ' => both('⠁', 'a'),
        'ㄔ' => both('⠃', 'b'),
        'ㄕ' => both('⠊', 'i'),
        'ㄖ' => both('⠛', 'g'),
        'ㄗ' => both('⠓', 'h'),
        _ => return None,
    })
}

fn medial(symbol: char) -> Option<Cell> {
    Some(match symbol {
        'ㄧ' => both('⠡', '*'),
        'ㄨ' => both('⠌', '/'),
        'ㄩ' => both('⠳', '|'),
        _ => return None,
    })
}

fn vowel(symbol: char) -> Option<Cell> {
    Some(match symbol {
        'ㄚ' => both('⠜', '>'),
        'ㄛ' => both('⠣', '<'),
        'ㄜ' => both('⠮', '!'),
        'ㄝ' => both('⠢', '5'),
        'ㄞ' => both('⠺', 'w'),
        'ㄟ' => both('⠴', '0'),
        'ㄠ' => both('⠩', '%'),
        'ㄡ' => both('⠷', '('),
        'ㄢ' => both('⠧', 'v'),
        'ㄣ' => both('⠥', 'u'),
        'ㄤ' => both('⠭', 'x'),
        'ㄥ' => both('⠵', 'z'),
        'ㄦ' => both('⠱', ':'),
        _ => return None,
    })
}

fn medial_vowel_cell(medial: char, vowel: char) -> Option<Cell> {
    Some(match (medial, vowel) {
        ('ㄧ', 'ㄚ') => both('⠾', ')'),
        ('ㄧ', 'ㄛ') => both('⠴', '0'),
        ('ㄧ', 'ㄝ') => both('⠬', '+'),
        ('ㄧ', 'ㄞ') => both('⠢', '5'),
        ('ㄧ', 'ㄠ') => both('⠪', '{'),
        ('ㄧ', 'ㄡ') => both('⠎', 's'),
        ('ㄧ', 'ㄢ') => both('⠞', 't'),
        ('ㄧ', 'ㄣ') => both('⠹', '?'),
        ('ㄧ', 'ㄤ') => both('⠨', '.'),
        ('ㄧ', 'ㄥ') => both('⠽', 'y'),
        ('ㄨ', 'ㄚ') => both('⠔', '9'),
        ('ㄨ', 'ㄛ') => both('⠒', '3'),
        ('ㄨ', 'ㄞ') => both('⠶', '7'),
        ('ㄨ', 'ㄟ') => both('⠫', '$'),
        ('ㄨ', 'ㄢ') => both('⠻', '}'),
        ('ㄨ', 'ㄣ') => both('⠿', '='),
        ('ㄨ', 'ㄤ') => both('⠸', '_'),
        ('ㄨ', 'ㄥ') => both('⠯', '&'),
        ('ㄩ', 'ㄝ') => both('⠦', '8'),
        ('ㄩ', 'ㄢ') => both('⠘', '~'),
        ('ㄩ', 'ㄣ') => both('⠲', '4'),
        ('ㄩ', 'ㄥ') => both('⠖', '6'),
        _ => return None,
    })
}

fn tone(symbol: char) -> Option<Cell> {
    Some(match symbol {
        'ˊ' => both('⠂', '1'),
        'ˇ' => both('⠈', '`'),
        'ˋ' => both('⠐', '"'),
        '˙' => both('⠁', 'a'),
        _ => return None,
    })
}

fn half_width_mark(mark: char) -> Option<Cells> {
    Some(match mark {
        '.' => both("⠲", "."),
        ',' => both("⠂", ","),
        ';' => both("⠒", ";"),
        '\'' => both("⠄", "'"),
        '?' => both("⠦", "?"),
        '!' => both("⠖", "!"),
        ':' => both("⠒", ":"),
        '-' => both("⠤", "-"),
        '*' => both("⠔", "*"),
        '‘' => both("⠠⠦", "8"),
        '’' => both("⠴⠄", "0"),
        '“' => both("⠦", "8"),
        '”' => both("⠴", "0"),
        '(' => both("⠶", "("),
        ')' => both("⠶", ")"),
        '[' => both("⠠⠶", "["),
        ']' => both("⠶⠄", "]"),
        _ => return None,
    })
}

fn full_width_mark(mark: char) -> Option<Cells> {
    Some(match mark {
        '。' => both("⠤", "-"),
        '·' => both("⠤", "."),
        '，' => both("⠆", "2"),
        '；' => both("⠰", ";"),
        '、' => both("⠠", ","),
        '？' => both("⠕", "?"),
        '！' => both("⠇", "l"),
        '：' => both("⠒⠒", "33"),
        '╴' => both("⠰⠰", "|"),
        '—' => both("⠐⠂", "---"),
        '﹏' => both("⠠⠤", "~"),
        '…' => both("⠐⠐⠐", "'''"),
        '※' => both("⠈⠼", "`#"),
        '◎' => both("⠪⠕", "{o"),
        '「' => both("⠰⠤", ";-"),
        '」' => both("⠤⠆", "-2"),
        '『' => both("⠰⠤⠰⠤", "88"),
        '』' => both("⠤⠆⠤⠆", "00"),
        '（' => both("⠪", "{"),
        '）' => both("⠕", "o"),
        '〔' => both("⠯", "``("),
        '〕' => both("⠽", "``)"),
        '｛' => both("⠦", ".("),
        '｝' => both("⠴", ".)"),
        _ => return None,
    })
}

const LONGEST_SYLLABLE: usize = 4;

#[derive(Clone, Copy, Default)]
struct Syllable {
    consonant: Option<Cell>,
    consonant_stands_alone: bool,
    medial: Option<char>,
    has_vowel: bool,
    rhyme: Option<Cell>,
    tone: Option<Cell>,
}

impl Syllable {
    /// Returns the syllable and the unread text. Blanks around the symbols count
    /// towards the longest syllable and are consumed with it.
    fn parse(text: &str) -> Option<(Self, &str)> {
        let mut syllable = Self::default();
        let mut consumed_length = 0;
        let mut followed_by_blank = false;
        for (index, symbol) in text.char_indices().take(LONGEST_SYLLABLE) {
            if matches!(symbol, ' ' | '\t' | '\r' | '\n') {
                followed_by_blank = syllable.has_sound();
            } else if followed_by_blank || !syllable.add(symbol) {
                break;
            }
            consumed_length = index + symbol.len_utf8();
        }
        syllable
            .has_sound()
            .then(|| (syllable, &text[consumed_length..]))
    }

    fn has_sound(self) -> bool {
        self.consonant.is_some() || self.rhyme.is_some()
    }

    fn add(&mut self, symbol: char) -> bool {
        if let Some(cell) = consonant(symbol) {
            self.add_consonant(symbol, cell)
        } else if let Some(cell) = medial(symbol) {
            self.add_medial(symbol, cell)
        } else if let Some(cell) = vowel(symbol) {
            self.add_vowel(symbol, cell)
        } else {
            tone(symbol).is_some_and(|cell| self.add_tone(cell))
        }
    }

    fn add_consonant(&mut self, symbol: char, cell: Cell) -> bool {
        if self.has_sound() {
            return false;
        }
        self.consonant = Some(cell);
        self.consonant_stands_alone = stands_alone(symbol);
        true
    }

    fn add_medial(&mut self, symbol: char, cell: Cell) -> bool {
        if self.rhyme.is_some() {
            return false;
        }
        self.medial = Some(symbol);
        self.rhyme = Some(cell);
        true
    }

    fn add_vowel(&mut self, symbol: char, cell: Cell) -> bool {
        let rhyme = match self.medial {
            Some(medial) => medial_vowel_cell(medial, symbol),
            None => Some(cell),
        };
        if self.has_vowel || rhyme.is_none() {
            return false;
        }
        self.rhyme = rhyme;
        self.has_vowel = true;
        true
    }

    fn add_tone(&mut self, cell: Cell) -> bool {
        if !self.has_sound() || self.tone.is_some() {
            return false;
        }
        self.tone = Some(cell);
        true
    }

    fn push_cells(self, notation: Notation, braille: &mut String) {
        // Braille writes the unwritten vowel of ㄓ to ㄙ as ㄦ.
        let implied_vowel = self.consonant_stands_alone.then(|| vowel('ㄦ')).flatten();
        let cells = [
            self.consonant,
            self.rhyme.or(implied_vowel),
            Some(self.tone.unwrap_or(FIRST_TONE)),
        ];
        braille.extend(
            cells
                .into_iter()
                .flatten()
                .map(|cell| notation.select(cell)),
        );
    }
}

/// What the output so far ends with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Preceding {
    Nothing,
    Bopomofo,
    Number,
    Word,
}

struct Encoder {
    notation: Notation,
    preceding: Preceding,
    braille: String,
}

pub fn encode(text: &str, notation: Notation) -> String {
    // Text made only of spaces is not collapsed.
    if text.bytes().all(|byte| byte == b' ') {
        return text.to_owned();
    }

    let mut encoder = Encoder {
        notation,
        preceding: Preceding::Nothing,
        braille: String::new(),
    };
    let mut unread = text;
    while let Some(character) = unread.chars().next() {
        unread = encoder.encode_next(character, unread);
    }
    encoder.braille
}

impl Encoder {
    fn encode_next<'a>(&mut self, character: char, unread: &'a str) -> &'a str {
        let after_character = &unread[character.len_utf8()..];
        if character == ' ' {
            self.end_word();
            return after_character;
        }
        if let Some(still_unread) = self.continue_number_or_word(character, unread) {
            return still_unread;
        }
        if matches!(self.preceding, Preceding::Number | Preceding::Word) {
            self.braille.push(' ');
            self.preceding = Preceding::Nothing;
        }
        if let Some((syllable, after_syllable)) = Syllable::parse(unread) {
            syllable.push_cells(self.notation, &mut self.braille);
            self.preceding = Preceding::Bopomofo;
            return after_syllable;
        }
        self.begin_with(character);
        after_character
    }

    fn end_word(&mut self) {
        if !self.braille.is_empty() && !self.braille.ends_with(' ') {
            self.braille.push(' ');
        }
        self.preceding = Preceding::Nothing;
    }

    fn continue_number_or_word<'a>(&mut self, character: char, unread: &'a str) -> Option<&'a str> {
        match self.preceding {
            Preceding::Number => self.continue_number(unread),
            Preceding::Word => (self.push_letter(character)
                || self.push_half_width_mark(character))
            .then(|| &unread[character.len_utf8()..]),
            Preceding::Nothing | Preceding::Bopomofo => None,
        }
    }

    fn continue_number<'a>(&mut self, unread: &'a str) -> Option<&'a str> {
        let first_digit = unread.chars().next().and_then(|c| self.digit_cell(c));
        if let Some(cell) = first_digit {
            self.braille.push(cell);
            return Some(&unread[1..]);
        }
        NUMBER_MARKS.iter().find_map(|mark| {
            let after_mark = unread.strip_prefix(mark.text)?;
            self.braille.push_str(self.notation.select(mark.braille));
            Some(after_mark)
        })
    }

    fn begin_with(&mut self, character: char) {
        if let Some(mark) = full_width_mark(character) {
            self.braille.push_str(self.notation.select(mark));
            self.preceding = Preceding::Bopomofo;
            return;
        }
        // Unlike everything else, a half-width mark gets a space when nothing
        // precedes it, and none after Bopomofo.
        let is_half_width_mark = half_width_mark(character).is_some();
        if is_half_width_mark == (self.preceding == Preceding::Nothing) {
            self.braille.push(' ');
        }
        self.preceding = if self.push_half_width_mark(character) {
            Preceding::Word
        } else if let Some(cell) = self.digit_cell(character) {
            self.braille.extend([self.notation.number_sign(), cell]);
            Preceding::Number
        } else if self.push_letter(character) {
            Preceding::Word
        } else {
            self.braille.push(character);
            Preceding::Nothing
        };
    }

    fn digit_cell(&self, digit: char) -> Option<char> {
        let index = usize::try_from(digit.to_digit(10)?).ok()?;
        Some(self.notation.select(both(UNICODE_DIGITS[index], digit)))
    }

    fn push_letter(&mut self, letter: char) -> bool {
        if !letter.is_ascii_alphabetic() {
            return false;
        }
        if letter.is_ascii_uppercase() {
            self.braille.push(self.notation.capital_sign());
        }
        let letter = letter.to_ascii_lowercase();
        let alphabet_index = usize::from(letter as u8 - b'a');
        let cell = both(UNICODE_LETTERS[alphabet_index], letter);
        self.braille.push(self.notation.select(cell));
        true
    }

    fn push_half_width_mark(&mut self, mark: char) -> bool {
        let Some(cells) = half_width_mark(mark) else {
            return false;
        };
        self.braille.push_str(self.notation.select(cells));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::Notation::{Ascii, Unicode};
    use super::*;

    #[test]
    fn converts_syllables_numbers_and_words() {
        for (text, braille) in [
            ("ㄘ", "⠚⠱⠄"),
            ("ㄙ", "⠑⠱⠄"),
            ("ㄓ", "⠁⠱⠄"),
            ("ㄔ", "⠃⠱⠄"),
            ("ㄕ", "⠊⠱⠄"),
            ("ㄞ", "⠺⠄"),
            ("ㄨㄢ", "⠻⠄"),
            ("ㄧㄤ", "⠨⠄"),
            ("ㄋㄧˇ", "⠝⠡⠈"),
            ("ㄏㄢˇ", "⠗⠧⠈"),
            ("ㄉㄠˋ", "⠙⠩⠐"),
            ("ㄓㄨㄥ", "⠁⠯⠄"),
            ("ㄒㄧㄢˊ", "⠑⠞⠂"),
            ("ㄊㄞˊㄨㄢㄖㄣˊ", "⠋⠺⠂⠻⠄⠛⠥⠂"),
            ("ㄏㄨㄤˊㄈㄟㄏㄨㄥˊ，", "⠗⠸⠂⠟⠴⠄⠗⠯⠂⠆"),
            ("ㄒㄧㄠˇㄇㄞˋㄓㄨˋㄧㄣ", "⠑⠪⠈⠍⠺⠐⠁⠌⠐⠹⠄"),
            (
                "『『ㄊㄞˊㄨㄢㄖㄣˊㄒㄩㄧㄠˋㄏㄣˇㄉㄨㄛㄉㄜ˙ㄒㄧㄠㄆㄛㄎㄨㄞˋ』』",
                "⠰⠤⠰⠤⠰⠤⠰⠤⠋⠺⠂⠻⠄⠛⠥⠂⠑⠳⠄⠪⠐⠗⠥⠈⠙⠒⠄⠙⠮⠁⠑⠪⠄⠏⠣⠄⠇⠶⠐⠤⠆⠤⠆⠤⠆⠤⠆",
            ),
            ("ㄧㄣ 2.5", "⠹⠄ ⠼⠆⠨⠢"),
            ("ㄧㄣ 25%", "⠹⠄ ⠼⠆⠢⠈⠴"),
            ("ㄧㄣ 25°C", "⠹⠄ ⠼⠆⠢⠘⠨⠡ ⠰⠠⠉"),
            ("※ 1234", "⠈⠼ ⠼⠂⠆⠒⠲"),
            ("ABCD 1234", "⠠⠁⠠⠃⠠⠉⠠⠙ ⠼⠂⠆⠒⠲"),
            ("1234 ABCD", "⠼⠂⠆⠒⠲ ⠠⠁⠠⠃⠠⠉⠠⠙"),
            ("name", "⠝⠁⠍⠑"),
            ("AbC", "⠠⠁⠃⠠⠉"),
            ("abc.", "⠁⠃⠉⠲"),
        ] {
            assert_eq!(encode(text, Unicode), braille);
        }
    }

    #[test]
    fn every_symbol_matches_the_original_converter() {
        for (text, unicode, ascii) in [
            (
                "ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐㄑㄒㄓㄔㄕㄖㄗㄘㄙ",
                "⠕⠄⠏⠄⠍⠄⠟⠄⠙⠄⠋⠄⠝⠄⠉⠄⠅⠄⠇⠄⠗⠄⠅⠄⠚⠄⠑⠄⠁⠱⠄⠃⠱⠄⠊⠱⠄⠛⠱⠄⠓⠱⠄⠚⠱⠄⠑⠱⠄",
                "o'p'm'q'd'f'n'c'k'l'r'k'j'e'a:'b:'i:'g:'h:'j:'e:'",
            ),
            ("ㄧㄨㄩ", "⠡⠄⠌⠄⠳⠄", "*'/'|'"),
            (
                "ㄚㄛㄜㄝㄞㄟㄠㄡㄢㄣㄤㄥㄦ",
                "⠜⠄⠣⠄⠮⠄⠢⠄⠺⠄⠴⠄⠩⠄⠷⠄⠧⠄⠥⠄⠭⠄⠵⠄⠱⠄",
                ">'<'!'5'w'0'%'('v'u'x'z':'",
            ),
            (
                "ㄧㄚㄧㄛㄧㄝㄧㄞㄧㄠㄧㄡㄧㄢㄧㄣㄧㄤㄧㄥ",
                "⠾⠄⠴⠄⠬⠄⠢⠄⠪⠄⠎⠄⠞⠄⠹⠄⠨⠄⠽⠄",
                ")'0'+'5'{'s't'?'.'y'",
            ),
            (
                "ㄨㄚㄨㄛㄨㄞㄨㄟㄨㄢㄨㄣㄨㄤㄨㄥ",
                "⠔⠄⠒⠄⠶⠄⠫⠄⠻⠄⠿⠄⠸⠄⠯⠄",
                "9'3'7'$'}'='_'&'",
            ),
            ("ㄩㄝㄩㄢㄩㄣㄩㄥ", "⠦⠄⠘⠄⠲⠄⠖⠄", "8'~'4'6'"),
            (
                "ㄇㄚㄇㄚˊㄇㄚˇㄇㄚˋㄇㄚ˙",
                "⠍⠜⠄⠍⠜⠂⠍⠜⠈⠍⠜⠐⠍⠜⠁",
                "m>'m>1m>`m>\"m>a",
            ),
            ("0123456789", "⠼⠴⠂⠆⠒⠲⠢⠖⠶⠦⠔", "#0123456789"),
            ("1.5%2°C", "⠼⠂⠨⠢⠈⠴⠆⠘⠨⠡ ⠰⠠⠉", "#1.5`%2~.* ;,c"),
            (
                "abcdefghijklmnopqrstuvwxyz",
                "⠁⠃⠉⠙⠑⠋⠛⠓⠊⠚⠅⠇⠍⠝⠕⠏⠟⠗⠎⠞⠥⠧⠺⠭⠽⠵",
                "abcdefghijklmnopqrstuvwxyz",
            ),
            (
                "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
                "⠠⠁⠠⠃⠠⠉⠠⠙⠠⠑⠠⠋⠠⠛⠠⠓⠠⠊⠠⠚⠠⠅⠠⠇⠠⠍⠠⠝⠠⠕⠠⠏⠠⠟⠠⠗⠠⠎⠠⠞⠠⠥⠠⠧⠠⠺⠠⠭⠠⠽⠠⠵",
                ",a,b,c,d,e,f,g,h,i,j,k,l,m,n,o,p,q,r,s,t,u,v,w,x,y,z",
            ),
            (
                ".,;'?!:-*‘’“”()[]",
                " ⠲⠂⠒⠄⠦⠖⠒⠤⠔⠠⠦⠴⠄⠦⠴⠶⠶⠠⠶⠶⠄",
                " .,;'?!:-*8080()[]",
            ),
            (
                "a.,;'?!:-*‘’“”()[]",
                "⠁⠲⠂⠒⠄⠦⠖⠒⠤⠔⠠⠦⠴⠄⠦⠴⠶⠶⠠⠶⠶⠄",
                "a.,;'?!:-*8080()[]",
            ),
            (
                "。·，；、？！：╴—﹏…※◎「」『』（）〔〕｛｝",
                "⠤⠤⠆⠰⠠⠕⠇⠒⠒⠰⠰⠐⠂⠠⠤⠐⠐⠐⠈⠼⠪⠕⠰⠤⠤⠆⠰⠤⠰⠤⠤⠆⠤⠆⠪⠕⠯⠽⠦⠴",
                "-.2;,?l33|---~'''`#{o;--28800{o``(``).(.)",
            ),
        ] {
            assert_eq!(encode(text, Unicode), unicode, "{text}");
            assert_eq!(encode(text, Ascii), ascii, "{text}");
        }
    }

    #[test]
    fn different_kinds_of_text_are_separated() {
        for (text, braille) in [
            ("ㄊㄞˊabc", "⠋⠺⠂ ⠁⠃⠉"),
            ("ㄊㄞˊAbc", "⠋⠺⠂ ⠠⠁⠃⠉"),
            ("Abcㄊㄞˊ", "⠠⠁⠃⠉ ⠋⠺⠂"),
            ("ㄊㄞˊ1234", "⠋⠺⠂ ⠼⠂⠆⠒⠲"),
            ("ㄉㄧˋ1", "⠙⠡⠐ ⠼⠂"),
            ("ㄊㄞˊ   ㄨㄢ", "⠋⠺⠂ ⠻⠄"),
            (" ㄅㄚ ", "⠕⠜⠄"),
            ("123+456=579", "⠼⠂⠆⠒ +⠼⠲⠢⠖ =⠼⠢⠶⠔"),
            ("123 abc ㄊㄞˊ", "⠼⠂⠆⠒ ⠁⠃⠉ ⠋⠺⠂"),
            ("1a2b3", "⠼⠂ ⠁ ⠼⠆ ⠃ ⠼⠒"),
        ] {
            assert_eq!(encode(text, Unicode), braille);
        }
    }

    #[test]
    fn ascii_notation_uses_ascii_cells() {
        for (text, braille) in [("ㄊㄞˊ", "fw1"), ("Ab3", ",ab #3"), ("AbC", ",ab,c")] {
            assert_eq!(encode(text, Ascii), braille);
        }
    }

    #[test]
    fn pure_spaces_are_kept() {
        for notation in [Unicode, Ascii] {
            for text in ["", " ", "   "] {
                assert_eq!(encode(text, notation), text);
            }
        }
    }

    #[test]
    fn unsupported_text_is_kept() {
        assert_eq!(encode("ㄊㄞˊ中文😀", Unicode), "⠋⠺⠂ 中文😀");
    }

    #[test]
    fn a_syllable_takes_surrounding_blanks_within_its_length() {
        for (text, expected_unread) in [
            ("\nㄅ", ""),
            ("ㄅ\tㄆ", "ㄆ"),
            ("ㄅ    ㄆ", " ㄆ"),
            ("ㄒㄧㄢˊ ", " "),
        ] {
            let (_, unread) = Syllable::parse(text).unwrap();
            assert_eq!(unread, expected_unread, "{text:?}");
        }
    }

    #[test]
    fn invalid_syllables_are_rejected() {
        for text in [
            "", "  ", "ABC", "ㄓB", "ㄓㄨ1", "ㄅㄆ", "ㄧㄅ", "ㄧㄧ", "ㄚㄚ", "ㄚㄧ", "ㄧㄜ",
            "ㄧㄦ", "ㄨㄝ", "ㄩㄚ", "ㄚˊˇ", "ˊ",
        ] {
            let whole = Syllable::parse(text).is_some_and(|(_, unread)| unread.is_empty());
            assert!(!whole, "{text}");
        }
    }
}
