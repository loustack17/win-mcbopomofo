//! Converts between Bopomofo text and Taiwanese Bopomofo Braille.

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

/// Part of a decoded Braille text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    Syllable(String),
    Text(String),
}

/// A symbol and its Braille in both notations.
type Cell = (char, (char, char));
type Mark = (&'static str, (&'static str, &'static str));

const CONSONANTS: [Cell; 21] = [
    ('ㄅ', ('⠕', 'o')),
    ('ㄆ', ('⠏', 'p')),
    ('ㄇ', ('⠍', 'm')),
    ('ㄈ', ('⠟', 'q')),
    ('ㄉ', ('⠙', 'd')),
    ('ㄊ', ('⠋', 'f')),
    ('ㄋ', ('⠝', 'n')),
    ('ㄌ', ('⠉', 'c')),
    ('ㄍ', ('⠅', 'k')),
    ('ㄎ', ('⠇', 'l')),
    ('ㄏ', ('⠗', 'r')),
    ('ㄐ', ('⠅', 'k')),
    ('ㄑ', ('⠚', 'j')),
    ('ㄒ', ('⠑', 'e')),
    ('ㄓ', ('⠁', 'a')),
    ('ㄔ', ('⠃', 'b')),
    ('ㄕ', ('⠊', 'i')),
    ('ㄖ', ('⠛', 'g')),
    ('ㄗ', ('⠓', 'h')),
    ('ㄘ', ('⠚', 'j')),
    ('ㄙ', ('⠑', 'e')),
];

const MEDIALS: [Cell; 3] = [('ㄧ', ('⠡', '*')), ('ㄨ', ('⠌', '/')), ('ㄩ', ('⠳', '|'))];

const VOWELS: [Cell; 13] = [
    ('ㄚ', ('⠜', '>')),
    ('ㄛ', ('⠣', '<')),
    ('ㄜ', ('⠮', '!')),
    ('ㄝ', ('⠢', '5')),
    ('ㄞ', ('⠺', 'w')),
    ('ㄟ', ('⠴', '0')),
    ('ㄠ', ('⠩', '%')),
    ('ㄡ', ('⠷', '(')),
    ('ㄢ', ('⠧', 'v')),
    ('ㄣ', ('⠥', 'u')),
    ('ㄤ', ('⠭', 'x')),
    ('ㄥ', ('⠵', 'z')),
    ('ㄦ', ('⠱', ':')),
];

/// A medial and the vowel following it share one cell.
const COMBINATIONS: [(char, char, (char, char)); 22] = [
    ('ㄧ', 'ㄚ', ('⠾', ')')),
    ('ㄧ', 'ㄛ', ('⠴', '0')),
    ('ㄧ', 'ㄝ', ('⠬', '+')),
    ('ㄧ', 'ㄞ', ('⠢', '5')),
    ('ㄧ', 'ㄠ', ('⠪', '{')),
    ('ㄧ', 'ㄡ', ('⠎', 's')),
    ('ㄧ', 'ㄢ', ('⠞', 't')),
    ('ㄧ', 'ㄣ', ('⠹', '?')),
    ('ㄧ', 'ㄤ', ('⠨', '.')),
    ('ㄧ', 'ㄥ', ('⠽', 'y')),
    ('ㄨ', 'ㄚ', ('⠔', '9')),
    ('ㄨ', 'ㄛ', ('⠒', '3')),
    ('ㄨ', 'ㄞ', ('⠶', '7')),
    ('ㄨ', 'ㄟ', ('⠫', '$')),
    ('ㄨ', 'ㄢ', ('⠻', '}')),
    ('ㄨ', 'ㄣ', ('⠿', '=')),
    ('ㄨ', 'ㄤ', ('⠸', '_')),
    ('ㄨ', 'ㄥ', ('⠯', '&')),
    ('ㄩ', 'ㄝ', ('⠦', '8')),
    ('ㄩ', 'ㄢ', ('⠘', '~')),
    ('ㄩ', 'ㄣ', ('⠲', '4')),
    ('ㄩ', 'ㄥ', ('⠖', '6')),
];

const FIRST_TONE: (char, char) = ('⠄', '\'');
const TONES: [Cell; 4] = [
    ('ˊ', ('⠂', '1')),
    ('ˇ', ('⠈', '`')),
    ('ˋ', ('⠐', '"')),
    ('˙', ('⠁', 'a')),
];

const DIGITS: [char; 10] = ['⠴', '⠂', '⠆', '⠒', '⠲', '⠢', '⠖', '⠶', '⠦', '⠔'];

const LETTERS: [char; 26] = [
    '⠁', '⠃', '⠉', '⠙', '⠑', '⠋', '⠛', '⠓', '⠊', '⠚', '⠅', '⠇', '⠍', '⠝', '⠕', '⠏', '⠟', '⠗', '⠎',
    '⠞', '⠥', '⠧', '⠺', '⠭', '⠽', '⠵',
];

/// Marks that continue a number.
const NUMBER_MARKS: [Mark; 3] = [
    (".", ("⠨", ".")),
    ("%", ("⠈⠴", "`%")),
    ("°C", ("⠘⠨⠡ ⠰⠠⠉", "~.* ;,c")),
];

/// When decoding, the first match wins among marks with the same Braille.
const HALF_WIDTH_MARKS: [Mark; 18] = [
    (".", ("⠲", ".")),
    (",", ("⠂", ",")),
    (";", ("⠒", ";")),
    ("'", ("⠄", "'")),
    ("?", ("⠦", "?")),
    ("!", ("⠖", "!")),
    (":", ("⠒", ":")),
    ("-", ("⠤", "-")),
    ("*", ("⠔", "*")),
    ("...", ("⠄⠄⠄", "...")),
    ("‘", ("⠠⠦", "8")),
    ("’", ("⠴⠄", "0")),
    ("“", ("⠦", "8")),
    ("”", ("⠴", "0")),
    ("(", ("⠶", "(")),
    (")", ("⠶", ")")),
    ("[", ("⠠⠶", "[")),
    ("]", ("⠶⠄", "]")),
];

/// When decoding, the first match wins among marks with the same Braille.
const FULL_WIDTH_MARKS: [Mark; 24] = [
    ("。", ("⠤", "-")),
    ("·", ("⠤", ".")),
    ("，", ("⠆", "2")),
    ("；", ("⠰", ";")),
    ("、", ("⠠", ",")),
    ("？", ("⠕", "?")),
    ("！", ("⠇", "l")),
    ("：", ("⠒⠒", "33")),
    ("╴", ("⠰⠰", "|")),
    ("—", ("⠐⠂", "---")),
    ("﹏", ("⠠⠤", "~")),
    ("…", ("⠐⠐⠐", "'''")),
    ("※", ("⠈⠼", "`#")),
    ("◎", ("⠪⠕", "{o")),
    ("「", ("⠰⠤", ";-")),
    ("」", ("⠤⠆", "-2")),
    ("『", ("⠰⠤⠰⠤", "88")),
    ("』", ("⠤⠆⠤⠆", "00")),
    ("（", ("⠪", "{")),
    ("）", ("⠕", "o")),
    ("〔", ("⠯", "``(")),
    ("〕", ("⠽", "``)")),
    ("｛", ("⠦", ".(")),
    ("｝", ("⠴", ".)")),
];

/// Full-width marks recognized at the start of a Braille text or word.
const OPENING_MARKS: [&str; 6] = ["「", "『", "（", "〔", "｛", "※"];

fn encode_cell(cells: &[Cell], symbol: char, notation: Notation) -> Option<char> {
    let (_, braille) = cells.iter().find(|(s, _)| *s == symbol)?;
    Some(notation.pick(*braille))
}

fn decode_cell(cells: &[Cell], braille: char, notation: Notation) -> Option<char> {
    let (symbol, _) = cells.iter().find(|(_, b)| notation.pick(*b) == braille)?;
    Some(*symbol)
}

fn encode_mark(marks: &[Mark], mark: &str, notation: Notation) -> Option<&'static str> {
    let (_, braille) = marks.iter().find(|(m, _)| *m == mark)?;
    Some(notation.pick(*braille))
}

fn decode_mark(marks: &[Mark], braille: &str, notation: Notation) -> Option<&'static str> {
    let (mark, _) = marks.iter().find(|(_, b)| notation.pick(*b) == braille)?;
    Some(mark)
}

fn encode_digit(digit: char, notation: Notation) -> Option<char> {
    let index = digit.to_digit(10)? as usize;
    Some(notation.pick((DIGITS[index], digit)))
}

fn decode_digit(braille: char, notation: Notation) -> Option<char> {
    match notation {
        Notation::Ascii => braille.is_ascii_digit().then_some(braille),
        Notation::Unicode => {
            let index = DIGITS.iter().position(|&b| b == braille)?;
            char::from_digit(index as u32, 10)
        }
    }
}

fn encode_letter(letter: char, notation: Notation, output: &mut String) -> Option<()> {
    if !letter.is_ascii_alphabetic() {
        return None;
    }
    if letter.is_ascii_uppercase() {
        output.push(notation.capital_sign());
    }
    let letter = letter.to_ascii_lowercase();
    let index = usize::from(letter as u8 - b'a');
    output.push(notation.pick((LETTERS[index], letter)));
    Some(())
}

fn decode_letter(braille: char, notation: Notation) -> Option<char> {
    match notation {
        Notation::Ascii => braille.is_ascii_lowercase().then_some(braille),
        Notation::Unicode => {
            let index = LETTERS.iter().position(|&b| b == braille)?;
            Some(char::from(b'a' + index as u8))
        }
    }
}

/// Consonants that form a syllable without a vowel.
fn is_syllabic(consonant: char) -> bool {
    ('ㄓ'..='ㄙ').contains(&consonant)
}

fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

fn trim(text: &[char]) -> &[char] {
    let start = text.iter().position(|&c| !is_blank(c));
    let end = text.iter().rposition(|&c| !is_blank(c));
    match (start, end) {
        (Some(start), Some(end)) => &text[start..=end],
        _ => &[],
    }
}

#[derive(Default)]
struct Syllable {
    consonant: Option<char>,
    medial: Option<char>,
    vowel: Option<char>,
    /// The Bopomofo tone mark. The outer option tells whether a tone was given,
    /// the inner one is empty for the unmarked first tone.
    tone: Option<Option<char>>,
}

impl Syllable {
    fn has_sound(&self) -> bool {
        self.consonant.is_some() || self.medial.is_some() || self.vowel.is_some()
    }

    /// Stores `value` if the slot is still empty.
    fn fill<T>(slot: &mut Option<T>, value: T) -> Option<()> {
        if slot.is_some() {
            return None;
        }
        *slot = Some(value);
        Some(())
    }

    fn from_bopomofo(text: &[char]) -> Option<Self> {
        let mut syllable = Self::default();
        for &c in trim(text) {
            if CONSONANTS.iter().any(|(s, _)| *s == c) {
                if syllable.medial.is_some() || syllable.vowel.is_some() {
                    return None;
                }
                Self::fill(&mut syllable.consonant, c)?;
            } else if MEDIALS.iter().any(|(s, _)| *s == c) {
                if syllable.vowel.is_some() {
                    return None;
                }
                Self::fill(&mut syllable.medial, c)?;
            } else if VOWELS.iter().any(|(s, _)| *s == c) {
                if let Some(medial) = syllable.medial {
                    combination(medial, c)?;
                }
                Self::fill(&mut syllable.vowel, c)?;
            } else if TONES.iter().any(|(s, _)| *s == c) {
                if !syllable.has_sound() {
                    return None;
                }
                Self::fill(&mut syllable.tone, Some(c))?;
            } else {
                return None;
            }
        }
        syllable.has_sound().then_some(syllable)
    }

    fn to_braille(&self, notation: Notation) -> Option<String> {
        let mut output = String::new();
        if let Some(consonant) = self.consonant {
            output.push(encode_cell(&CONSONANTS, consonant, notation)?);
        }
        match (self.medial, self.vowel) {
            (Some(medial), Some(vowel)) => {
                output.push(notation.pick(combination(medial, vowel)?));
            }
            (Some(medial), None) => output.push(encode_cell(&MEDIALS, medial, notation)?),
            (None, Some(vowel)) => output.push(encode_cell(&VOWELS, vowel, notation)?),
            // The unwritten vowel is represented by ㄦ.
            (None, None) if self.consonant.is_some_and(is_syllabic) => {
                output.push(encode_cell(&VOWELS, 'ㄦ', notation)?);
            }
            (None, None) => {}
        }
        output.push(match self.tone.flatten() {
            Some(tone) => encode_cell(&TONES, tone, notation)?,
            None => notation.pick(FIRST_TONE),
        });
        Some(output)
    }

    fn from_braille(text: &[char], notation: Notation) -> Option<Self> {
        let text = trim(text);
        if text.len() < 2 {
            return None;
        }
        let mut syllable = Self::default();
        for (i, &cell) in text.iter().enumerate() {
            let has_rhyme = syllable.medial.is_some() || syllable.vowel.is_some();

            // Cells whose meaning depends on their position come first.
            if encode_cell(&VOWELS, 'ㄦ', notation) == Some(cell) {
                if i == 0 {
                    syllable.vowel = Some('ㄦ');
                } else if syllable.consonant.is_some_and(|c| !is_syllabic(c)) {
                    return None;
                }
            } else if encode_cell(&CONSONANTS, 'ㄓ', notation) == Some(cell) {
                if i == 0 {
                    syllable.consonant = Some('ㄓ');
                } else if syllable.has_sound() {
                    Self::fill(&mut syllable.tone, Some('˙'))?;
                } else {
                    return None;
                }
            } else if let Some(consonant) = decode_shared_consonant(cell, text.get(i + 1), notation)
            {
                Self::fill(&mut syllable.consonant, consonant?)?;
            } else if let Some(consonant) = decode_cell(&CONSONANTS, cell, notation) {
                if has_rhyme {
                    return None;
                }
                Self::fill(&mut syllable.consonant, consonant)?;
            } else if let Some(medial) = decode_cell(&MEDIALS, cell, notation) {
                if has_rhyme {
                    return None;
                }
                syllable.medial = Some(medial);
            } else if let Some(vowel) = decode_cell(&VOWELS, cell, notation) {
                if has_rhyme {
                    return None;
                }
                syllable.vowel = Some(vowel);
            } else if let Some((medial, vowel, _)) = COMBINATIONS
                .iter()
                .find(|(_, _, braille)| notation.pick(*braille) == cell)
            {
                if has_rhyme {
                    return None;
                }
                syllable.medial = Some(*medial);
                syllable.vowel = Some(*vowel);
            } else if notation.pick(FIRST_TONE) == cell {
                Self::fill(&mut syllable.tone, None)?;
            } else {
                let tone = decode_cell(&TONES, cell, notation)?;
                Self::fill(&mut syllable.tone, Some(tone))?;
            }
        }
        let complete = syllable.medial.is_some()
            || syllable.vowel.is_some()
            || syllable.consonant.is_some_and(is_syllabic);
        (complete && syllable.tone.is_some()).then_some(syllable)
    }

    fn to_bopomofo(&self) -> String {
        [self.consonant, self.medial, self.vowel, self.tone.flatten()]
            .into_iter()
            .flatten()
            .collect()
    }
}

fn combination(medial: char, vowel: char) -> Option<(char, char)> {
    COMBINATIONS
        .iter()
        .find(|(m, v, _)| (*m, *v) == (medial, vowel))
        .map(|(_, _, braille)| *braille)
}

/// Three cells each stand for two consonants. The first of a pair is only used
/// before ㄧ and ㄩ. Returns `Some(None)` for such a cell without a next one.
fn decode_shared_consonant(
    cell: char,
    next: Option<&char>,
    notation: Notation,
) -> Option<Option<char>> {
    let (palatal, other) = [('ㄒ', 'ㄙ'), ('ㄑ', 'ㄘ'), ('ㄐ', 'ㄍ')]
        .into_iter()
        .find(|(palatal, _)| encode_cell(&CONSONANTS, *palatal, notation) == Some(cell))?;
    let Some(&next) = next else {
        return Some(None);
    };
    let is_front = |medial: char| medial != 'ㄨ';
    let before_front = MEDIALS
        .iter()
        .any(|(medial, braille)| is_front(*medial) && notation.pick(*braille) == next)
        || COMBINATIONS
            .iter()
            .any(|(medial, _, braille)| is_front(*medial) && notation.pick(*braille) == next);
    Some(Some(if before_front { palatal } else { other }))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Initial,
    Bopomofo,
    Digits,
    Letters,
}

/// Reads the longest prefix of up to `longest` characters accepted by `parse`.
fn read_longest<T>(
    text: &mut &[char],
    longest: usize,
    parse: impl Fn(&[char]) -> Option<T>,
) -> Option<T> {
    for length in (1..=longest.min(text.len())).rev() {
        if let Some(value) = parse(&text[..length]) {
            *text = &text[length..];
            return Some(value);
        }
    }
    None
}

fn read_marks(
    text: &mut &[char],
    longest: usize,
    lookup: impl Fn(&str) -> Option<&'static str>,
) -> Option<&'static str> {
    read_longest(text, longest, |part| {
        lookup(&part.iter().collect::<String>())
    })
}

/// Adds a space unless the text is empty or already ends with one.
fn push_separator(output: &mut String) {
    if !output.is_empty() && !output.ends_with(' ') {
        output.push(' ');
    }
}

pub fn encode(text: &str, notation: Notation) -> String {
    if text.chars().all(|c| c == ' ') {
        return text.to_owned();
    }

    let characters: Vec<char> = text.chars().collect();
    let mut rest = characters.as_slice();
    let mut state = State::Initial;
    let mut output = String::new();

    while let Some(&current) = rest.first() {
        if current == ' ' {
            push_separator(&mut output);
            rest = &rest[1..];
            state = State::Initial;
            continue;
        }

        if state == State::Digits {
            if let Some(digit) = encode_digit(current, notation) {
                output.push(digit);
                rest = &rest[1..];
                continue;
            }
            if let Some(mark) = read_marks(&mut rest, 2, |part| {
                encode_mark(&NUMBER_MARKS, part, notation)
            }) {
                output.push_str(mark);
                continue;
            }
            state = State::Initial;
            output.push(' ');
        }

        if state == State::Letters {
            if encode_letter(current, notation, &mut output).is_some() {
                rest = &rest[1..];
                continue;
            }
            if let Some(mark) = encode_half_width_mark(&mut rest, notation) {
                output.push_str(mark);
                continue;
            }
            state = State::Initial;
            output.push(' ');
        }

        if let Some(syllable) = read_longest(&mut rest, 4, |part| {
            Syllable::from_bopomofo(part)?.to_braille(notation)
        }) {
            output.push_str(&syllable);
            state = State::Bopomofo;
        } else if let Some(mark) = read_marks(&mut rest, 1, |part| {
            encode_mark(&FULL_WIDTH_MARKS, part, notation)
        }) {
            output.push_str(mark);
            state = State::Bopomofo;
        } else if let Some(digit) = encode_digit(current, notation) {
            if state != State::Initial {
                output.push(' ');
            }
            output.push(notation.number_sign());
            output.push(digit);
            rest = &rest[1..];
            state = State::Digits;
        } else if current.is_ascii_alphabetic() {
            if state != State::Initial {
                output.push(' ');
            }
            encode_letter(current, notation, &mut output);
            rest = &rest[1..];
            state = State::Letters;
        } else if let Some(mark) = encode_half_width_mark(&mut rest, notation) {
            if state == State::Initial {
                output.push(' ');
            }
            output.push_str(mark);
            state = State::Letters;
        } else {
            if state != State::Initial {
                output.push(' ');
            }
            output.push(current);
            rest = &rest[1..];
            state = State::Initial;
        }
    }
    output
}

fn encode_half_width_mark(text: &mut &[char], notation: Notation) -> Option<&'static str> {
    read_marks(text, 1, |part| {
        encode_mark(&HALF_WIDTH_MARKS, part, notation)
    })
}

pub fn decode_to_tokens(braille: &str, notation: Notation) -> Vec<Token> {
    if braille.is_empty() {
        return Vec::new();
    }
    if braille.chars().all(|c| c == ' ') {
        return vec![Token::Text(braille.to_owned())];
    }

    let characters: Vec<char> = braille.chars().collect();
    let mut rest = characters.as_slice();
    let mut state = State::Initial;
    let mut output = Vec::new();
    let mut text = String::new();

    while let Some(&current) = rest.first() {
        if current == ' ' {
            if !text.ends_with(' ') {
                text.push(' ');
            }
            rest = &rest[1..];
            state = State::Initial;
            continue;
        }

        if state == State::Digits {
            if let Some(digit) = decode_digit(current, notation) {
                text.push(digit);
                rest = &rest[1..];
                continue;
            }
            if let Some(mark) = read_marks(&mut rest, 7, |part| {
                decode_mark(&NUMBER_MARKS, part, notation)
            }) {
                text.push_str(mark);
                continue;
            }
            state = State::Initial;
        }

        if state == State::Letters {
            if let Some(letter) = read_letter(&mut rest, notation) {
                text.push(letter);
                continue;
            }
            if let Some(mark) = decode_half_width_mark(&mut rest, notation) {
                text.push_str(mark);
                continue;
            }
            state = State::Initial;
        }

        if let Some(syllable) = read_longest(&mut rest, 3, |part| {
            // A syllable never takes the space that follows it.
            if part.ends_with(&[' ']) {
                return None;
            }
            Syllable::from_braille(part, notation)
        }) {
            if !text.is_empty() {
                output.push(Token::Text(std::mem::take(&mut text)));
            }
            output.push(Token::Syllable(syllable.to_bopomofo()));
            state = State::Bopomofo;
        } else if let Some(mark) = read_marks(&mut rest, 4, |part| {
            decode_mark(&FULL_WIDTH_MARKS, part, notation)
                .filter(|mark| state != State::Initial || OPENING_MARKS.contains(mark))
        }) {
            text.push_str(mark);
            state = State::Bopomofo;
        } else if let Some(digit) = (current == notation.number_sign())
            .then(|| decode_digit(*rest.get(1)?, notation))
            .flatten()
        {
            text.push(digit);
            rest = &rest[2..];
            state = State::Digits;
        } else if let Some(letter) = read_letter(&mut rest, notation) {
            text.push(letter);
            state = State::Letters;
        } else if let Some(mark) = decode_half_width_mark(&mut rest, notation) {
            text.push_str(mark);
            state = State::Letters;
        } else {
            text.push(current);
            rest = &rest[1..];
        }
    }

    if !text.is_empty() {
        output.push(Token::Text(text));
    }
    output
}

/// Reads a letter with its optional capital sign.
fn read_letter(text: &mut &[char], notation: Notation) -> Option<char> {
    let (letter, length) = match **text {
        [sign, next, ..] if sign == notation.capital_sign() => {
            (decode_letter(next, notation)?.to_ascii_uppercase(), 2)
        }
        [letter, ..] => (decode_letter(letter, notation)?, 1),
        [] => return None,
    };
    *text = &text[length..];
    Some(letter)
}

fn decode_half_width_mark(text: &mut &[char], notation: Notation) -> Option<&'static str> {
    read_marks(text, 3, |part| {
        decode_mark(&HALF_WIDTH_MARKS, part, notation)
    })
}

pub fn decode(braille: &str, notation: Notation) -> String {
    decode_to_tokens(braille, notation)
        .into_iter()
        .map(|token| match token {
            Token::Syllable(text) | Token::Text(text) => text,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::Notation::{Ascii, Unicode};
    use super::*;

    #[test]
    fn round_trips() {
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
            ("abc.", "⠁⠃⠉⠲"),
        ] {
            assert_eq!(encode(text, Unicode), braille);
            assert_eq!(decode(braille, Unicode), text);
        }
    }

    #[test]
    fn different_kinds_of_text_are_separated() {
        for (text, braille, decoded) in [
            ("ㄊㄞˊabc", "⠋⠺⠂ ⠁⠃⠉", "ㄊㄞˊ abc"),
            ("ㄊㄞˊAbc", "⠋⠺⠂ ⠠⠁⠃⠉", "ㄊㄞˊ Abc"),
            ("Abcㄊㄞˊ", "⠠⠁⠃⠉ ⠋⠺⠂", "Abc ㄊㄞˊ"),
            ("ㄊㄞˊ1234", "⠋⠺⠂ ⠼⠂⠆⠒⠲", "ㄊㄞˊ 1234"),
            ("ㄉㄧˋ1", "⠙⠡⠐ ⠼⠂", "ㄉㄧˋ 1"),
        ] {
            assert_eq!(encode(text, Unicode), braille);
            assert_eq!(decode(braille, Unicode), decoded);
        }
    }

    #[test]
    fn ascii_notation() {
        for (text, braille, decoded) in [("ㄊㄞˊ", "fw1", "ㄊㄞˊ"), ("Ab3", ",ab #3", "Ab 3")]
        {
            assert_eq!(encode(text, Ascii), braille);
            assert_eq!(decode(braille, Ascii), decoded);
        }
    }

    #[test]
    fn letters_round_trip() {
        for notation in [Unicode, Ascii] {
            for text in [
                "AbC",
                "abcdefghijklmnopqrstuvwxyz",
                "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
            ] {
                assert_eq!(decode(&encode(text, notation), notation), text);
            }
        }
    }

    #[test]
    fn incomplete_signs_stay_literal() {
        assert_eq!(decode("⠼", Unicode), "⠼");
        assert_eq!(decode("⠁⠠", Unicode), "a⠠");
        assert_eq!(decode("#", Ascii), "#");
        assert_eq!(decode("a,", Ascii), "a,");
    }

    #[test]
    fn pure_spaces_are_kept() {
        for notation in [Unicode, Ascii] {
            assert_eq!(encode("", notation), "");
            assert_eq!(decode_to_tokens("", notation), []);
            for text in [" ", "   "] {
                assert_eq!(encode(text, notation), text);
                assert_eq!(
                    decode_to_tokens(text, notation),
                    [Token::Text(text.to_owned())]
                );
            }
        }
    }

    #[test]
    fn unsupported_text_is_kept() {
        let braille = encode("ㄊㄞˊ中文😀", Unicode);
        assert_eq!(braille, "⠋⠺⠂ 中文😀");
        assert_eq!(decode(&braille, Unicode), "ㄊㄞˊ 中文😀");
    }

    #[test]
    fn tokens_separate_syllables_from_text() {
        let syllable = |text: &str| Token::Syllable(text.to_owned());
        let text = |text: &str| Token::Text(text.to_owned());
        assert_eq!(
            decode_to_tokens("⠼⠂⠻⠄", Unicode),
            [text("1"), syllable("ㄨㄢ")]
        );
        assert_eq!(
            decode_to_tokens("⠠⠁⠻⠄", Unicode),
            [text("A"), syllable("ㄨㄢ")]
        );
        assert_eq!(decode_to_tokens("⠝⠁⠍⠑", Unicode), [text("name")]);
        assert_eq!(
            decode_to_tokens("⠑⠪⠈ ⠍⠺⠐", Unicode),
            [syllable("ㄒㄧㄠˇ"), text(" "), syllable("ㄇㄞˋ")]
        );
    }

    #[test]
    fn invalid_syllables_are_rejected() {
        for text in ["", "  ", "ABC", "ㄓB", "ㄓㄨ1", "ㄅㄆ", "ㄧㄅ", "ㄧㄦ", "ˊ"] {
            let characters: Vec<char> = text.chars().collect();
            assert!(Syllable::from_bopomofo(&characters).is_none(), "{text}");
        }
        for braille in ["", "  ", "ABC", "⠁", "⠕⠄", "⠡⠡⠄", "⠻"] {
            let characters: Vec<char> = braille.chars().collect();
            assert!(
                Syllable::from_braille(&characters, Unicode).is_none(),
                "{braille}"
            );
        }
    }
}
