//! Converts typed Arabic numbers to Chinese, Roman and Suzhou numerals.

use crate::dictionary::Dictionary;
use crate::icu::Timestamp;

struct ChineseNames {
    digits: [&'static str; 10],
    places: [&'static str; 4],
}

const LOWER_CASE: ChineseNames = ChineseNames {
    digits: ["〇", "一", "二", "三", "四", "五", "六", "七", "八", "九"],
    places: ["", "十", "百", "千"],
};
const UPPER_CASE: ChineseNames = ChineseNames {
    digits: ["零", "壹", "貳", "參", "肆", "伍", "陸", "柒", "捌", "玖"],
    places: ["", "拾", "佰", "仟"],
};
const MYRIAD_UNITS: [&str; 12] = [
    "", "萬", "億", "兆", "京", "垓", "秭", "穰", "溝", "澗", "正", "載",
];

const SUZHOU_VERTICAL: [&str; 10] = ["〇", "〡", "〢", "〣", "〤", "〥", "〦", "〧", "〨", "〩"];
const SUZHOU_HORIZONTAL: [&str; 4] = ["〇", "一", "二", "三"];
const SUZHOU_TENS: [&str; 3] = ["〸", "〹", "〺"];
const SUZHOU_UNIT: &str = "單位";

#[derive(Clone, Copy)]
enum RomanStyle {
    Ascii,
    FullWidthUpper,
    FullWidthLower,
}

#[derive(Clone, Copy)]
struct TypedNumber<'a> {
    integer: &'a [u8],
    fraction: &'a [u8],
}

impl<'a> TypedNumber<'a> {
    fn parse(typed: &'a str) -> Option<Self> {
        let (integer, fraction) = typed.split_once('.').unwrap_or((typed, ""));
        let is_digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
        if typed.is_empty() || !is_digits(integer) || !is_digits(fraction) {
            return None;
        }
        Some(Self {
            integer: trim_leading_zeros(integer.as_bytes()),
            fraction: trim_trailing_zeros(fraction.as_bytes()),
        })
    }
}

/// Adds the words the dictionary has for the number to its numerals, ahead of
/// the Suzhou numeral.
pub fn candidates_with_words(
    typed: &str,
    dictionary: &Dictionary,
    clock: impl Fn() -> Timestamp,
) -> Vec<String> {
    let mut candidates = numerals(typed);
    let Some(suzhou) = candidates.pop() else {
        return candidates;
    };
    let reading = format!("_number_{typed}");
    for word in dictionary.unigrams(&reading, clock) {
        if !candidates.contains(&word.value) {
            candidates.push(word.value);
        }
    }
    candidates.push(suzhou);
    candidates
}

/// Returns nothing unless the text is ASCII digits with at most one point. The
/// Suzhou numeral comes last.
fn numerals(typed: &str) -> Vec<String> {
    let Some(number) = TypedNumber::parse(typed) else {
        return Vec::new();
    };
    let mut candidates = vec![chinese(number, &LOWER_CASE), chinese(number, &UPPER_CASE)];
    candidates.extend(roman_candidates(typed));
    candidates.push(suzhou(number));
    candidates
}

fn roman_candidates(typed: &str) -> Vec<String> {
    // Any digit after the point, even a zero, rules out Roman numerals.
    let integer = typed.strip_suffix('.').unwrap_or(typed);
    let Ok(number @ 1..=3999) = integer.parse::<u32>() else {
        return Vec::new();
    };
    let styles = [
        RomanStyle::Ascii,
        RomanStyle::FullWidthUpper,
        RomanStyle::FullWidthLower,
    ];
    styles.map(|style| roman(number, style)).to_vec()
}

fn digit_value(ascii_digit: u8) -> usize {
    usize::from(ascii_digit - b'0')
}

fn trim_leading_zeros(digits: &[u8]) -> &[u8] {
    let start = digits
        .iter()
        .position(|&digit| digit != b'0')
        .unwrap_or(digits.len());
    &digits[start..]
}

fn trim_trailing_zeros(digits: &[u8]) -> &[u8] {
    let end = digits
        .iter()
        .rposition(|&digit| digit != b'0')
        .map_or(0, |last| last + 1);
    &digits[..end]
}

struct ChineseWriter {
    names: &'static ChineseNames,
    numeral: String,
    zero_pending: bool,
}

impl ChineseWriter {
    fn push_integer(&mut self, digits: &[u8]) {
        if digits.is_empty() {
            self.numeral.push_str(self.names.digits[0]);
        }
        for (myriad, group) in digits.rchunks(4).enumerate().rev() {
            self.push_group(group, myriad);
        }
    }

    fn push_group(&mut self, group: &[u8], myriad: usize) {
        if group.iter().all(|&digit| digit == b'0') {
            self.zero_pending = true;
            return;
        }
        for (place, &digit) in (0..group.len()).rev().zip(group) {
            self.push_digit(digit, place);
        }
        // Trailing zeros inside a group are not carried into the next one.
        self.zero_pending = false;
        let unit = MYRIAD_UNITS.get(myriad).copied().unwrap_or_default();
        self.numeral.push_str(unit);
    }

    fn push_digit(&mut self, digit: u8, place: usize) {
        if digit == b'0' {
            self.zero_pending = true;
            return;
        }
        if std::mem::take(&mut self.zero_pending) {
            self.numeral.push_str(self.names.digits[0]);
        }
        self.numeral.push_str(self.names.digits[digit_value(digit)]);
        self.numeral.push_str(self.names.places[place]);
    }

    fn push_fraction(&mut self, digits: &[u8]) {
        if digits.is_empty() {
            return;
        }
        self.numeral.push('點');
        let names = digits
            .iter()
            .map(|&digit| self.names.digits[digit_value(digit)]);
        self.numeral.extend(names);
    }
}

fn chinese(number: TypedNumber, names: &'static ChineseNames) -> String {
    let mut writer = ChineseWriter {
        names,
        numeral: String::new(),
        zero_pending: false,
    };
    writer.push_integer(number.integer);
    writer.push_fraction(number.fraction);
    writer.numeral
}

fn roman(number: u32, style: RomanStyle) -> String {
    let symbols = match (style, number) {
        (RomanStyle::FullWidthUpper, 11) => return "Ⅺ".to_owned(),
        (RomanStyle::FullWidthUpper, 12) => return "Ⅻ".to_owned(),
        (RomanStyle::FullWidthLower, 11) => return "ⅺ".to_owned(),
        (RomanStyle::FullWidthLower, 12) => return "ⅻ".to_owned(),
        (RomanStyle::Ascii, _) => ['I', 'V', 'X', 'L', 'C', 'D', 'M'],
        (RomanStyle::FullWidthUpper, _) => ['Ⅰ', 'Ⅴ', 'Ⅹ', 'Ⅼ', 'Ⅽ', 'Ⅾ', 'Ⅿ'],
        (RomanStyle::FullWidthLower, _) => ['ⅰ', 'ⅴ', 'ⅹ', 'ⅼ', 'ⅽ', 'ⅾ', 'ⅿ'],
    };

    let mut numeral = String::new();
    numeral.extend((0..number / 1000).map(|_| symbols[6]));
    push_roman_digit(&mut numeral, number / 100 % 10, &symbols[4..]);
    push_roman_digit(&mut numeral, number / 10 % 10, &symbols[2..]);
    let ones = number % 10;
    match style {
        RomanStyle::Ascii => push_roman_digit(&mut numeral, ones, &symbols),
        // Unicode has single characters for the full-width forms of 1 to 9.
        RomanStyle::FullWidthUpper => push_numeral_character(&mut numeral, 'Ⅰ', ones),
        RomanStyle::FullWidthLower => push_numeral_character(&mut numeral, 'ⅰ', ones),
    }
    numeral
}

/// `place_symbols` starts with the characters for one, five and ten.
fn push_roman_digit(numeral: &mut String, digit: u32, place_symbols: &[char]) {
    let (one, five) = (place_symbols[0], place_symbols[1]);
    match digit {
        9 => numeral.extend([one, place_symbols[2]]),
        4 => numeral.extend([one, five]),
        _ => {
            if digit >= 5 {
                numeral.push(five);
            }
            numeral.extend((0..digit % 5).map(|_| one));
        }
    }
}

fn push_numeral_character(numeral: &mut String, numeral_for_one: char, digit: u32) {
    if digit > 0 {
        numeral.extend(char::from_u32(u32::from(numeral_for_one) + digit - 1));
    }
}

/// Zeros that end an integer are expressed by the place name alone.
struct SignificantDigits {
    values: Vec<usize>,
    integer_length: usize,
    trailing_zeros: usize,
}

impl SignificantDigits {
    fn of(number: TypedNumber) -> Self {
        let mut integer = number.integer;
        let mut trailing_zeros = 0;
        if number.fraction.is_empty() {
            integer = trim_trailing_zeros(integer);
            trailing_zeros = number.integer.len() - integer.len();
        }
        if integer.is_empty() {
            integer = b"0";
        }
        let digits = integer.iter().chain(number.fraction);
        Self {
            values: digits.map(|&digit| digit_value(digit)).collect(),
            integer_length: integer.len(),
            trailing_zeros,
        }
    }
}

fn suzhou(number: TypedNumber) -> String {
    let digits = SignificantDigits::of(number);
    match (digits.values.as_slice(), digits.trailing_zeros) {
        (&[tens @ 1..=3], 1) => format!("{}{SUZHOU_UNIT}", SUZHOU_TENS[tens - 1]),
        (&[_], 0) => suzhou_strokes(&digits.values) + SUZHOU_UNIT,
        (values, trailing_zeros) => {
            let strokes = suzhou_strokes(values);
            let line_break = if values.len() > 1 { "\n" } else { "" };
            let place = suzhou_place_name(digits.integer_length + trailing_zeros - 1);
            format!("{strokes}{line_break}{place}{SUZHOU_UNIT}")
        }
    }
}

fn suzhou_strokes(digits: &[usize]) -> String {
    let mut strokes = String::new();
    let mut vertical = true;
    for &digit in digits {
        // Adjacent strokes alternate direction to stay distinguishable.
        if (1..=3).contains(&digit) {
            let symbols: &[&str] = if vertical {
                &SUZHOU_VERTICAL
            } else {
                &SUZHOU_HORIZONTAL
            };
            strokes.push_str(symbols[digit]);
            vertical = !vertical;
        } else {
            strokes.push_str(SUZHOU_VERTICAL[digit]);
            vertical = true;
        }
    }
    strokes
}

fn suzhou_place_name(place: usize) -> String {
    let unit = match place / 4 {
        // Suzhou numerals are written with the simple form of 萬.
        1 => "万",
        myriad => MYRIAD_UNITS.get(myriad).copied().unwrap_or_default(),
    };
    [LOWER_CASE.places[place % 4], unit].concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::DictionaryFile;
    use crate::phrase_table::TextSource;

    #[test]
    fn dictionary_words_come_before_the_suzhou_numeral_without_duplicates() {
        const MODEL: &str = "\
# format org.openvanilla.mcbopomofo.sorted
_number_1 ① -1
_number_1 壹 -2
";
        let mut dictionary = Dictionary::default();
        dictionary.load(DictionaryFile::Model, TextSource::Memory(MODEL.as_bytes()));
        let result = candidates_with_words("1", &dictionary, || Timestamp::from_millis(0.0));
        assert_eq!(result, ["一", "壹", "I", "Ⅰ", "ⅰ", "①", "〡單位"]);
    }

    #[test]
    fn chinese_numerals_mark_skipped_places_with_one_zero() {
        for (number, lower, upper) in [
            ("0000", "〇", "零"),
            ("0000.0", "〇", "零"),
            ("0001", "一", "壹"),
            ("0011", "一十一", "壹拾壹"),
            ("1234", "一千二百三十四", "壹仟貳佰參拾肆"),
            ("12345", "一萬二千三百四十五", "壹萬貳仟參佰肆拾伍"),
            ("10001", "一萬〇一", "壹萬零壹"),
            ("100000001", "一億〇一", "壹億零壹"),
            ("0.50", "〇點五", "零點伍"),
        ] {
            let result = numerals(number);
            assert_eq!(result[0], lower, "{number}");
            assert_eq!(result[1], upper, "{number}");
        }
    }

    #[test]
    fn roman_numerals_are_offered_from_1_to_3999() {
        assert_eq!(numerals("1994")[2..5], ["MCMXCIV", "ⅯⅭⅯⅩⅭⅣ", "ⅿⅽⅿⅹⅽⅳ"]);
        assert_eq!(numerals("12")[2..5], ["XII", "Ⅻ", "ⅻ"]);
        assert_eq!(numerals("1990")[2..5], ["MCMXC", "ⅯⅭⅯⅩⅭ", "ⅿⅽⅿⅹⅽ"]);
        assert_eq!(numerals("3999")[2], "MMMCMXCIX");
        for number in ["0", "4000", "1.5", "99999999999999999999"] {
            assert_eq!(numerals(number).len(), 3, "{number}");
        }
    }

    #[test]
    fn the_suzhou_numeral_is_the_last_candidate() {
        for (number, expected) in [
            ("0001", "〡單位"),
            ("0010", "〸單位"),
            ("1.5", "〡〥\n單位"),
            ("1234", "〡二〣〤\n千單位"),
            ("1234.5", "〡二〣〤〥\n千單位"),
            ("50000", "〥万單位"),
        ] {
            assert_eq!(numerals(number).last().unwrap(), expected, "{number}");
        }
    }

    #[test]
    fn invalid_input_has_no_candidates() {
        for number in ["", "abc", "-1", "+1", "1.2.3", "１"] {
            assert!(numerals(number).is_empty(), "{number}");
        }
    }
}
