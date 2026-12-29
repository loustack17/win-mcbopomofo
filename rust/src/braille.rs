//! Converts Bopomofo text, mixed with numbers and Latin words, to Taiwanese
//! Bopomofo Braille.

/// One Braille notation: Unicode cells such as `⠓`, or the ASCII notation used
/// by some assistive tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notation {
    Unicode,
    Ascii,
}

impl Notation {
    /// Precedes a number.
    fn number_sign(self) -> char {
        self.pick(('⠼', '#'))
    }

    /// Precedes an uppercase letter.
    fn capital_sign(self) -> char {
        self.pick(('⠠', ','))
    }

    fn pick<T>(self, (unicode, ascii): (T, T)) -> T {
        match self {
            Self::Unicode => unicode,
            Self::Ascii => ascii,
        }
    }
}

/// One Braille cell in both notations.
type Cell = (char, char);
/// The cells of a punctuation mark in both notations.
type Cells = (&'static str, &'static str);

const FIRST_TONE: Cell = ('⠄', '\'');

const DIGITS: [char; 10] = ['⠴', '⠂', '⠆', '⠒', '⠲', '⠢', '⠖', '⠶', '⠦', '⠔'];

const LETTERS: [char; 26] = [
    '⠁', '⠃', '⠉', '⠙', '⠑', '⠋', '⠛', '⠓', '⠊', '⠚', '⠅', '⠇', '⠍', '⠝', '⠕', '⠏', '⠟', '⠗', '⠎',
    '⠞', '⠥', '⠧', '⠺', '⠭', '⠽', '⠵',
];

/// Marks that continue a number.
const NUMBER_MARKS: [(&str, Cells); 3] = [
    (".", ("⠨", ".")),
    ("%", ("⠈⠴", "`%")),
    ("°C", ("⠘⠨⠡ ⠰⠠⠉", "~.* ;,c")),
];

/// Some consonants share a cell; the following medial tells them apart.
fn consonant(symbol: char) -> Option<Cell> {
    Some(match symbol {
        'ㄅ' => ('⠕', 'o'),
        'ㄆ' => ('⠏', 'p'),
        'ㄇ' => ('⠍', 'm'),
        'ㄈ' => ('⠟', 'q'),
        'ㄉ' => ('⠙', 'd'),
        'ㄊ' => ('⠋', 'f'),
        'ㄋ' => ('⠝', 'n'),
        'ㄌ' => ('⠉', 'c'),
        'ㄍ' | 'ㄐ' => ('⠅', 'k'),
        'ㄎ' => ('⠇', 'l'),
        'ㄏ' => ('⠗', 'r'),
        'ㄑ' | 'ㄘ' => ('⠚', 'j'),
        'ㄒ' | 'ㄙ' => ('⠑', 'e'),
        'ㄓ' => ('⠁', 'a'),
        'ㄔ' => ('⠃', 'b'),
        'ㄕ' => ('⠊', 'i'),
        'ㄖ' => ('⠛', 'g'),
        'ㄗ' => ('⠓', 'h'),
        _ => return None,
    })
}

fn medial(symbol: char) -> Option<Cell> {
    Some(match symbol {
        'ㄧ' => ('⠡', '*'),
        'ㄨ' => ('⠌', '/'),
        'ㄩ' => ('⠳', '|'),
        _ => return None,
    })
}

fn vowel(symbol: char) -> Option<Cell> {
    Some(match symbol {
        'ㄚ' => ('⠜', '>'),
        'ㄛ' => ('⠣', '<'),
        'ㄜ' => ('⠮', '!'),
        'ㄝ' => ('⠢', '5'),
        'ㄞ' => ('⠺', 'w'),
        'ㄟ' => ('⠴', '0'),
        'ㄠ' => ('⠩', '%'),
        'ㄡ' => ('⠷', '('),
        'ㄢ' => ('⠧', 'v'),
        'ㄣ' => ('⠥', 'u'),
        'ㄤ' => ('⠭', 'x'),
        'ㄥ' => ('⠵', 'z'),
        'ㄦ' => ('⠱', ':'),
        _ => return None,
    })
}

/// A medial and the vowel following it share one cell.
fn combination(medial: char, vowel: char) -> Option<Cell> {
    Some(match (medial, vowel) {
        ('ㄧ', 'ㄚ') => ('⠾', ')'),
        ('ㄧ', 'ㄛ') => ('⠴', '0'),
        ('ㄧ', 'ㄝ') => ('⠬', '+'),
        ('ㄧ', 'ㄞ') => ('⠢', '5'),
        ('ㄧ', 'ㄠ') => ('⠪', '{'),
        ('ㄧ', 'ㄡ') => ('⠎', 's'),
        ('ㄧ', 'ㄢ') => ('⠞', 't'),
        ('ㄧ', 'ㄣ') => ('⠹', '?'),
        ('ㄧ', 'ㄤ') => ('⠨', '.'),
        ('ㄧ', 'ㄥ') => ('⠽', 'y'),
        ('ㄨ', 'ㄚ') => ('⠔', '9'),
        ('ㄨ', 'ㄛ') => ('⠒', '3'),
        ('ㄨ', 'ㄞ') => ('⠶', '7'),
        ('ㄨ', 'ㄟ') => ('⠫', '$'),
        ('ㄨ', 'ㄢ') => ('⠻', '}'),
        ('ㄨ', 'ㄣ') => ('⠿', '='),
        ('ㄨ', 'ㄤ') => ('⠸', '_'),
        ('ㄨ', 'ㄥ') => ('⠯', '&'),
        ('ㄩ', 'ㄝ') => ('⠦', '8'),
        ('ㄩ', 'ㄢ') => ('⠘', '~'),
        ('ㄩ', 'ㄣ') => ('⠲', '4'),
        ('ㄩ', 'ㄥ') => ('⠖', '6'),
        _ => return None,
    })
}

fn tone(symbol: char) -> Option<Cell> {
    Some(match symbol {
        'ˊ' => ('⠂', '1'),
        'ˇ' => ('⠈', '`'),
        'ˋ' => ('⠐', '"'),
        '˙' => ('⠁', 'a'),
        _ => return None,
    })
}

fn half_width_mark(mark: char) -> Option<Cells> {
    Some(match mark {
        '.' => ("⠲", "."),
        ',' => ("⠂", ","),
        ';' => ("⠒", ";"),
        '\'' => ("⠄", "'"),
        '?' => ("⠦", "?"),
        '!' => ("⠖", "!"),
        ':' => ("⠒", ":"),
        '-' => ("⠤", "-"),
        '*' => ("⠔", "*"),
        '‘' => ("⠠⠦", "8"),
        '’' => ("⠴⠄", "0"),
        '“' => ("⠦", "8"),
        '”' => ("⠴", "0"),
        '(' => ("⠶", "("),
        ')' => ("⠶", ")"),
        '[' => ("⠠⠶", "["),
        ']' => ("⠶⠄", "]"),
        _ => return None,
    })
}

fn full_width_mark(mark: char) -> Option<Cells> {
    Some(match mark {
        '。' => ("⠤", "-"),
        '·' => ("⠤", "."),
        '，' => ("⠆", "2"),
        '；' => ("⠰", ";"),
        '、' => ("⠠", ","),
        '？' => ("⠕", "?"),
        '！' => ("⠇", "l"),
        '：' => ("⠒⠒", "33"),
        '╴' => ("⠰⠰", "|"),
        '—' => ("⠐⠂", "---"),
        '﹏' => ("⠠⠤", "~"),
        '…' => ("⠐⠐⠐", "'''"),
        '※' => ("⠈⠼", "`#"),
        '◎' => ("⠪⠕", "{o"),
        '「' => ("⠰⠤", ";-"),
        '」' => ("⠤⠆", "-2"),
        '『' => ("⠰⠤⠰⠤", "88"),
        '』' => ("⠤⠆⠤⠆", "00"),
        '（' => ("⠪", "{"),
        '）' => ("⠕", "o"),
        '〔' => ("⠯", "``("),
        '〕' => ("⠽", "``)"),
        '｛' => ("⠦", ".("),
        '｝' => ("⠴", ".)"),
        _ => return None,
    })
}

/// The longest syllable looks like `ㄒㄧㄢˊ`.
const SYLLABLE_LENGTH: usize = 4;

#[derive(Clone, Copy, Default)]
struct Syllable {
    consonant: Option<Cell>,
    /// Whether the consonant forms a syllable without a vowel.
    syllabic: bool,
    medial: Option<char>,
    has_vowel: bool,
    /// The cell for the medial, the vowel, or both.
    rhyme: Option<Cell>,
    tone: Option<Cell>,
}

impl Syllable {
    /// Reads the longest syllable within the first `SYLLABLE_LENGTH` characters
    /// and returns it with the remaining text. Blanks around the symbols count
    /// towards that length and are consumed with the syllable.
    fn parse(text: &str) -> Option<(Self, &str)> {
        let mut syllable = Self::default();
        let mut end = 0;
        let mut closed = false;
        for (index, c) in text.char_indices().take(SYLLABLE_LENGTH) {
            if matches!(c, ' ' | '\t' | '\r' | '\n') {
                closed = syllable.has_sound();
            } else if closed || syllable.accept(c).is_none() {
                break;
            }
            end = index + c.len_utf8();
        }
        syllable.has_sound().then(|| (syllable, &text[end..]))
    }

    fn has_sound(self) -> bool {
        self.consonant.is_some() || self.rhyme.is_some()
    }

    /// Adds a symbol. Leaves the syllable unchanged and returns `None` if the
    /// symbol cannot follow the ones already added.
    fn accept(&mut self, symbol: char) -> Option<()> {
        if let Some(cell) = consonant(symbol) {
            if self.has_sound() {
                return None;
            }
            self.consonant = Some(cell);
            self.syllabic = matches!(symbol, 'ㄓ'..='ㄙ');
        } else if let Some(cell) = medial(symbol) {
            if self.rhyme.is_some() {
                return None;
            }
            self.medial = Some(symbol);
            self.rhyme = Some(cell);
        } else if let Some(cell) = vowel(symbol) {
            if self.has_vowel {
                return None;
            }
            self.rhyme = Some(match self.medial {
                Some(medial) => combination(medial, symbol)?,
                None => cell,
            });
            self.has_vowel = true;
        } else {
            let cell = tone(symbol)?;
            if !self.has_sound() || self.tone.is_some() {
                return None;
            }
            self.tone = Some(cell);
        }
        Some(())
    }

    fn write(self, notation: Notation, output: &mut String) {
        // The unwritten vowel is represented by ㄦ.
        let unwritten = self.syllabic.then(|| vowel('ㄦ')).flatten();
        let cells = [
            self.consonant,
            self.rhyme.or(unwritten),
            Some(self.tone.unwrap_or(FIRST_TONE)),
        ];
        output.extend(cells.into_iter().flatten().map(|cell| notation.pick(cell)));
    }
}

/// What the previous character belonged to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Initial,
    Bopomofo,
    Number,
    Word,
}

pub fn encode(text: &str, notation: Notation) -> String {
    // Text made only of spaces is not collapsed.
    if text.bytes().all(|byte| byte == b' ') {
        return text.to_owned();
    }

    let mut output = String::new();
    let mut state = State::Initial;
    let mut rest = text;
    while let Some(current) = rest.chars().next() {
        let after = &rest[current.len_utf8()..];
        if current == ' ' {
            if !output.is_empty() && !output.ends_with(' ') {
                output.push(' ');
            }
            state = State::Initial;
            rest = after;
            continue;
        }

        let continued = match state {
            State::Number => continue_number(rest, notation, &mut output),
            State::Word => push_letter(current, notation, &mut output)
                .or_else(|| push_half_width_mark(current, notation, &mut output))
                .map(|()| after),
            State::Initial | State::Bopomofo => None,
        };
        if let Some(remaining) = continued {
            rest = remaining;
            continue;
        }
        if matches!(state, State::Number | State::Word) {
            output.push(' ');
            state = State::Initial;
        }

        (state, rest) = if let Some((syllable, remaining)) = Syllable::parse(rest) {
            syllable.write(notation, &mut output);
            (State::Bopomofo, remaining)
        } else {
            (start(current, state, notation, &mut output), after)
        };
    }
    output
}

/// Encodes a character that neither continues anything nor starts a syllable.
fn start(current: char, previous: State, notation: Notation, output: &mut String) -> State {
    if let Some(mark) = full_width_mark(current) {
        output.push_str(notation.pick(mark));
        return State::Bopomofo;
    }
    // Unlike everything else, a half-width mark gets a space when nothing
    // precedes it, and none after Bopomofo.
    if let Some(mark) = half_width_mark(current) {
        if previous == State::Initial {
            output.push(' ');
        }
        output.push_str(notation.pick(mark));
        return State::Word;
    }

    if previous != State::Initial {
        output.push(' ');
    }
    if let Some(digit) = encode_digit(current, notation) {
        output.extend([notation.number_sign(), digit]);
        State::Number
    } else if push_letter(current, notation, output).is_some() {
        State::Word
    } else {
        output.push(current);
        State::Initial
    }
}

/// Encodes a digit or a mark inside a number and returns the remaining text.
fn continue_number<'a>(text: &'a str, notation: Notation, output: &mut String) -> Option<&'a str> {
    if let Some(digit) = text.chars().next().and_then(|c| encode_digit(c, notation)) {
        output.push(digit);
        return Some(&text[1..]);
    }
    let (braille, rest) = NUMBER_MARKS
        .iter()
        .find_map(|&(mark, braille)| Some((braille, text.strip_prefix(mark)?)))?;
    output.push_str(notation.pick(braille));
    Some(rest)
}

fn encode_digit(digit: char, notation: Notation) -> Option<char> {
    let index = usize::try_from(digit.to_digit(10)?).ok()?;
    Some(notation.pick((DIGITS[index], digit)))
}

fn push_letter(letter: char, notation: Notation, output: &mut String) -> Option<()> {
    if !letter.is_ascii_alphabetic() {
        return None;
    }
    if letter.is_ascii_uppercase() {
        output.push(notation.capital_sign());
    }
    let letter = letter.to_ascii_lowercase();
    let index = usize::try_from(u32::from(letter) - u32::from('a')).ok()?;
    output.push(notation.pick((LETTERS[index], letter)));
    Some(())
}

fn push_half_width_mark(mark: char, notation: Notation, output: &mut String) -> Option<()> {
    output.push_str(notation.pick(half_width_mark(mark)?));
    Some(())
}

#[cfg(test)]
mod tests {
    use super::Notation::{Ascii, Unicode};
    use super::*;

    #[test]
    fn syllables_numbers_and_words() {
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

    /// Expected values are the output of the original C++ converter. The rows
    /// cover every symbol of its tables.
    #[test]
    fn every_symbol_in_both_notations() {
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
    fn ascii_notation() {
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
        for (text, rest) in [
            ("\nㄅ", ""),
            ("ㄅ\tㄆ", "ㄆ"),
            ("ㄅ    ㄆ", " ㄆ"),
            ("ㄒㄧㄢˊ ", " "),
        ] {
            let (_, remaining) = Syllable::parse(text).unwrap();
            assert_eq!(remaining, rest, "{text:?}");
        }
    }

    #[test]
    fn invalid_syllables_are_rejected() {
        for text in [
            "", "  ", "ABC", "ㄓB", "ㄓㄨ1", "ㄅㄆ", "ㄧㄅ", "ㄧㄧ", "ㄚㄚ", "ㄚㄧ", "ㄧㄜ",
            "ㄧㄦ", "ㄨㄝ", "ㄩㄚ", "ㄚˊˇ", "ˊ",
        ] {
            let whole = Syllable::parse(text).is_some_and(|(_, rest)| rest.is_empty());
            assert!(!whole, "{text}");
        }
    }
}
