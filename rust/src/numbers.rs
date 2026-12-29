//! Converts typed Arabic numbers to Chinese, Roman and Suzhou numerals.

const LOWER_DIGITS: [&str; 10] = ["〇", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
const UPPER_DIGITS: [&str; 10] = ["零", "壹", "貳", "參", "肆", "伍", "陸", "柒", "捌", "玖"];
const LOWER_PLACES: [&str; 4] = ["", "十", "百", "千"];
const UPPER_PLACES: [&str; 4] = ["", "拾", "佰", "仟"];
/// Names for each group of four digits.
const GROUPS: [&str; 12] = [
    "", "萬", "億", "兆", "京", "垓", "秭", "穰", "溝", "澗", "正", "載",
];

const SUZHOU_VERTICAL: [&str; 10] = ["〇", "〡", "〢", "〣", "〤", "〥", "〦", "〧", "〨", "〩"];
const SUZHOU_HORIZONTAL: [&str; 4] = ["〇", "一", "二", "三"];
const SUZHOU_UNIT: &str = "單位";

#[derive(Clone, Copy)]
enum ChineseCase {
    Lower,
    Upper,
}

#[derive(Clone, Copy)]
enum RomanStyle {
    Ascii,
    FullWidthUpper,
    FullWidthLower,
}

/// The ASCII digits around the decimal point, without insignificant zeros.
#[derive(Clone, Copy)]
struct Number<'a> {
    integer: &'a [u8],
    fraction: &'a [u8],
}

impl<'a> Number<'a> {
    fn new(integer: &'a str, fraction: &'a str) -> Option<Self> {
        let is_digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
        if !is_digits(integer) || !is_digits(fraction) {
            return None;
        }
        Some(Self {
            integer: trim_leading_zeros(integer.as_bytes()),
            fraction: trim_trailing_zeros(fraction.as_bytes()),
        })
    }
}

/// Returns the candidates for a number made of ASCII digits and at most one
/// decimal point. Returns nothing for any other input.
///
/// The last candidate is always the Suzhou numeral. The caller inserts
/// dictionary entries before it.
pub fn candidates(text: &str) -> Vec<String> {
    let (integer, fraction) = text.split_once('.').unwrap_or((text, ""));
    let Some(number) = Number::new(integer, fraction).filter(|_| !text.is_empty()) else {
        return Vec::new();
    };

    let mut result = vec![
        chinese(number, ChineseCase::Lower),
        chinese(number, ChineseCase::Upper),
    ];
    if fraction.is_empty()
        && let Ok(value @ 1..=3999) = integer.parse::<u32>()
    {
        result.extend(
            [
                RomanStyle::Ascii,
                RomanStyle::FullWidthUpper,
                RomanStyle::FullWidthLower,
            ]
            .map(|style| roman(value, style)),
        );
    }
    result.push(suzhou(number));
    result
}

fn value(digit: u8) -> usize {
    usize::from(digit - b'0')
}

fn trim_leading_zeros(digits: &[u8]) -> &[u8] {
    let start = digits
        .iter()
        .position(|&d| d != b'0')
        .unwrap_or(digits.len());
    &digits[start..]
}

fn trim_trailing_zeros(digits: &[u8]) -> &[u8] {
    let end = digits.iter().rposition(|&d| d != b'0').map_or(0, |i| i + 1);
    &digits[..end]
}

fn chinese(number: Number, case: ChineseCase) -> String {
    let (names, places) = match case {
        ChineseCase::Lower => (&LOWER_DIGITS, &LOWER_PLACES),
        ChineseCase::Upper => (&UPPER_DIGITS, &UPPER_PLACES),
    };
    let Number { integer, fraction } = number;

    let mut output = String::new();
    if integer.is_empty() {
        output.push_str(names[0]);
    }
    // `rchunks` splits from the right; reversing visits the highest group first.
    let mut pending_zero = false;
    for (group, digits) in integer.rchunks(4).enumerate().rev() {
        if digits.iter().all(|&d| d == b'0') {
            pending_zero = true;
            continue;
        }
        for (place, &digit) in (0..digits.len()).rev().zip(digits) {
            if digit == b'0' {
                pending_zero = true;
                continue;
            }
            if pending_zero {
                output.push_str(names[0]);
                pending_zero = false;
            }
            output.push_str(names[value(digit)]);
            output.push_str(places[place]);
        }
        // Trailing zeros inside a group are not carried into the next one.
        pending_zero = false;
        output.push_str(GROUPS.get(group).copied().unwrap_or_default());
    }

    if !fraction.is_empty() {
        output.push('點');
        output.extend(fraction.iter().map(|&digit| names[value(digit)]));
    }
    output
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

    let mut output = String::new();
    output.extend((0..number / 1000).map(|_| symbols[6]));
    push_roman_digit(&mut output, number / 100 % 10, &symbols[4..]);
    push_roman_digit(&mut output, number / 10 % 10, &symbols[2..]);
    let ones = number % 10;
    match style {
        RomanStyle::Ascii => push_roman_digit(&mut output, ones, &symbols),
        // Unicode has single characters for the full-width forms of 1 to 9.
        RomanStyle::FullWidthUpper => push_from(&mut output, 'Ⅰ', ones),
        RomanStyle::FullWidthLower => push_from(&mut output, 'ⅰ', ones),
    }
    output
}

/// `symbols` starts with the characters for one, five and ten of this place.
fn push_roman_digit(output: &mut String, digit: u32, symbols: &[char]) {
    let (one, five) = (symbols[0], symbols[1]);
    match digit {
        9 => output.extend([one, symbols[2]]),
        4 => output.extend([one, five]),
        _ => {
            if digit >= 5 {
                output.push(five);
            }
            output.extend((0..digit % 5).map(|_| one));
        }
    }
}

fn push_from(output: &mut String, first: char, digit: u32) {
    if digit > 0 {
        output.extend(char::from_u32(u32::from(first) + digit - 1));
    }
}

fn suzhou(number: Number) -> String {
    let Number {
        mut integer,
        fraction,
    } = number;
    let mut trailing_zeros = 0;
    if fraction.is_empty() {
        let trimmed = trim_trailing_zeros(integer);
        trailing_zeros = integer.len() - trimmed.len();
        integer = trimmed;
    }
    if integer.is_empty() {
        integer = b"0";
    }

    let count = integer.len() + fraction.len();
    let digits = integer.iter().chain(fraction).map(|&digit| value(digit));
    if count == 1
        && trailing_zeros == 1
        && let Some(digit @ 1..=3) = digits.clone().next()
    {
        return format!("{}{SUZHOU_UNIT}", ["〸", "〹", "〺"][digit - 1]);
    }

    let mut output = String::new();
    let mut vertical = true;
    for digit in digits {
        // Adjacent strokes alternate direction to stay distinguishable.
        if (1..=3).contains(&digit) {
            let symbols: &[&str] = if vertical {
                &SUZHOU_VERTICAL
            } else {
                &SUZHOU_HORIZONTAL
            };
            output.push_str(symbols[digit]);
            vertical = !vertical;
        } else {
            output.push_str(SUZHOU_VERTICAL[digit]);
            vertical = true;
        }
    }
    if count == 1 && trailing_zeros == 0 {
        return output + SUZHOU_UNIT;
    }

    if count > 1 {
        output.push('\n');
    }
    let place = integer.len() + trailing_zeros - 1;
    output.push_str(LOWER_PLACES[place % 4]);
    // Suzhou numerals are written with the simple form of 萬.
    output.push_str(match place / 4 {
        1 => "万",
        group => GROUPS.get(group).copied().unwrap_or_default(),
    });
    output + SUZHOU_UNIT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_numbers() {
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
            let result = candidates(number);
            assert_eq!(result[0], lower, "{number}");
            assert_eq!(result[1], upper, "{number}");
        }
    }

    #[test]
    fn roman_numerals_are_offered_from_1_to_3999() {
        assert_eq!(candidates("1994")[2..5], ["MCMXCIV", "ⅯⅭⅯⅩⅭⅣ", "ⅿⅽⅿⅹⅽⅳ"]);
        assert_eq!(candidates("12")[2..5], ["XII", "Ⅻ", "ⅻ"]);
        assert_eq!(candidates("1990")[2..5], ["MCMXC", "ⅯⅭⅯⅩⅭ", "ⅿⅽⅿⅹⅽ"]);
        assert_eq!(candidates("3999")[2], "MMMCMXCIX");
        for number in ["0", "4000", "1.5", "99999999999999999999"] {
            assert_eq!(candidates(number).len(), 3, "{number}");
        }
    }

    #[test]
    fn suzhou_numerals_come_last() {
        for (number, expected) in [
            ("0001", "〡單位"),
            ("0010", "〸單位"),
            ("1.5", "〡〥\n單位"),
            ("1234", "〡二〣〤\n千單位"),
            ("1234.5", "〡二〣〤〥\n千單位"),
            ("50000", "〥万單位"),
        ] {
            assert_eq!(candidates(number).last().unwrap(), expected, "{number}");
        }
    }

    #[test]
    fn invalid_input_has_no_candidates() {
        for number in ["", "abc", "-1", "+1", "1.2.3", "１"] {
            assert!(candidates(number).is_empty(), "{number}");
        }
    }
}
