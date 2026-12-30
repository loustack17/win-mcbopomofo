//! What punctuation, letters and digits do on each keyboard layout.

use super::*;

const LAYOUTS: [KeyboardLayout; 6] = [
    KeyboardLayout::Standard,
    KeyboardLayout::ETen,
    KeyboardLayout::Hsu,
    KeyboardLayout::ETen26,
    KeyboardLayout::Ibm,
    KeyboardLayout::HanyuPinyin,
];

const PUNCTUATION: &str = "\
_half_punctuation_! ! -9.0
_half_punctuation_! ！ -1.0
_half_punctuation_, , -1.0
_half_punctuation_< , -1.0
_punctuation_, ， -1.0
_punctuation_< ， -1.0
ㄋㄧ 你 -1.0
ㄋㄧˇ 你 -1.0
";

const NUMBER_PAD_ENTRY: &str = "\
_numpad_1 １ 10.0
ㄋㄧ 你 -1.0
ㄋㄧˇ 你 -1.0
ㄋㄧˇ-1 changed 10.0
";

fn letters_and_digits() -> String {
    let letters = ('A'..='Z').map(|letter| {
        let lowercase = letter.to_ascii_lowercase();
        format!("_letter_{letter} {lowercase} 0.0\n_letter_{letter} {letter} -1.0\n")
    });
    let digits = ('0'..='9').map(|digit| format!("_numpad_{digit} {digit} 0.0\n"));
    let words = "_punctuation_! ！ -1.0\nㄋㄧ 你 -1.0\nㄋㄧˇ 你 -1.0\n";
    letters.chain(digits).chain([words.to_owned()]).collect()
}

fn harness(model: &str, layout: KeyboardLayout) -> Harness {
    let mut harness = Harness::new(model);
    harness.set(|settings| {
        settings.layout = layout;
        settings.space_chooses_candidates = false;
    });
    harness
}

/// The digits that no reading is typed with.
fn literal_digits(layout: KeyboardLayout) -> &'static str {
    match layout {
        KeyboardLayout::Standard | KeyboardLayout::Ibm => "",
        KeyboardLayout::ETen => "56",
        _ => "0123456789",
    }
}

fn keys_for_ni(layout: KeyboardLayout) -> &'static str {
    match layout {
        KeyboardLayout::Standard => NI,
        KeyboardLayout::ETen => "ne3",
        KeyboardLayout::Hsu => "nef",
        KeyboardLayout::ETen26 => "nej",
        KeyboardLayout::Ibm => "7a,",
        KeyboardLayout::HanyuPinyin => "ni3",
    }
}

fn compose_ni(harness: &mut Harness) {
    harness.keys(keys_for_ni(harness.settings.layout));
    assert_eq!(harness.text(), "你");
}

/// The text committed by this key alone.
fn committed_by(harness: &mut Harness, key: Key) -> String {
    harness.committed.clear();
    assert!(harness.press(key));
    harness.committed.clone()
}

#[test]
fn punctuation_and_space_commit_only_what_is_finished() {
    use KeyboardLayout::{Hsu, Standard};
    // (layout, half width, composed before, key, consumed, committed, left)
    for (layout, half_width, composed, key, consumed, committed, text) in [
        (Standard, false, "", shift(b'<'), true, "，", ""),
        (Standard, false, NI, character(key::SPACE), true, "你 ", ""),
        (Standard, false, "", character(key::SPACE), false, "", ""),
        (Standard, false, "s", shift(b'<'), true, "", "ㄋ"),
        (Standard, false, "su", character(key::SPACE), true, "", "你"),
        (Standard, true, NI, shift(b'<'), true, "你,", ""),
        // The best score wins, not the first row.
        (Standard, true, "", shift(b'!'), true, "！", ""),
        (Hsu, false, "", character(b','), true, "，", ""),
        (Hsu, true, "", character(b','), false, "", ""),
    ] {
        let mut harness = harness(PUNCTUATION, layout);
        harness.set(|settings| settings.half_width_punctuation = half_width);
        harness.keys(composed);
        assert_eq!(harness.press(key), consumed, "{composed} {key:?}");
        assert_eq!(
            (&*harness.committed, harness.text()),
            (committed, text.to_owned()),
            "{composed} {key:?}"
        );
        assert_eq!(harness.candidates(), [""; 0]);
    }
}

#[test]
fn a_shifted_letter_is_committed_in_the_chosen_case() {
    let model = letters_and_digits();
    for layout in LAYOUTS {
        for composes_uppercase_letters in [false, true] {
            let mut harness = harness(&model, layout);
            harness.set(|settings| {
                settings.composes_uppercase_letters = composes_uppercase_letters;
            });
            for letter in b'A'..=b'Z' {
                let typed = if composes_uppercase_letters {
                    letter.to_ascii_lowercase()
                } else {
                    letter
                };
                let typed = char::from(typed).to_string();
                assert_eq!(committed_by(&mut harness, character(letter)), typed);
                assert_eq!(harness.text(), "");

                compose_ni(&mut harness);
                let committed = committed_by(&mut harness, character(letter));
                assert_eq!(committed, format!("你{typed}"), "{layout:?}");
                assert_eq!(harness.text(), "");
            }
        }
    }
}

#[test]
fn a_literal_digit_is_committed_from_the_empty_state() {
    let model = letters_and_digits();
    for layout in LAYOUTS {
        let mut harness = harness(&model, layout);
        for digit in literal_digits(layout).bytes() {
            let committed = committed_by(&mut harness, character(digit));
            assert_eq!(committed, char::from(digit).to_string(), "{layout:?}");
            assert_eq!(harness.text(), "");
        }
    }
}

#[test]
fn a_literal_digit_commits_what_is_composed_whatever_the_dictionary_has() {
    let model = letters_and_digits();
    // (model, repeated punctuation cycles)
    for (model, cycles) in [(&*model, false), (&*model, true), (NUMBER_PAD_ENTRY, false)] {
        for layout in LAYOUTS {
            let mut harness = harness(model, layout);
            harness.set(|settings| settings.repeated_punctuation_cycles = cycles);
            for digit in literal_digits(layout).bytes() {
                compose_ni(&mut harness);
                let committed = committed_by(&mut harness, character(digit));
                assert_eq!(committed, format!("你{}", char::from(digit)), "{layout:?}");
                assert_eq!(harness.text(), "");
            }
        }
    }
}

#[test]
fn a_literal_digit_typed_inside_the_composition_stays_in_it() {
    let model = letters_and_digits();
    for layout in LAYOUTS {
        let mut harness = harness(&model, layout);
        for digit in literal_digits(layout).chars() {
            compose_ni(&mut harness);
            harness.committed.clear();
            assert!(harness.press(named(KeyName::Left)));
            assert!(harness.press(character(digit as u8)));
            assert_eq!(harness.committed, "");
            let expected = format!("{digit}你");
            assert_eq!((harness.text(), harness.cursor()), (expected.clone(), 1));
            assert_eq!(committed_by(&mut harness, character(key::RETURN)), expected);
        }
    }
}

#[test]
fn a_digit_of_the_layout_enters_the_reading() {
    let model = letters_and_digits();
    for layout in LAYOUTS {
        let mut harness = harness(&model, layout);
        let literal = literal_digits(layout);
        for digit in ('0'..='9').filter(|&digit| !literal.contains(digit)) {
            assert!(harness.press(character(digit as u8)));
            assert_eq!(harness.committed, "");
            let reading = harness.text();
            assert!(
                !reading.is_empty() && !reading.contains(digit),
                "{layout:?} {digit} {reading}"
            );
            assert!(harness.press(character(key::ESCAPE)));
        }
    }
}

#[test]
fn a_digit_still_selects_a_candidate() {
    let model = letters_and_digits();
    for layout in LAYOUTS {
        let mut harness = harness(&model, layout);
        compose_ni(&mut harness);
        assert!(harness.press(named(KeyName::Down)));
        assert_ne!(harness.candidates(), [""; 0]);
        assert!(harness.press(character(b'1')));
        assert_eq!(harness.committed, "");
        assert_eq!(harness.text(), "你");
        assert_eq!(harness.candidates(), [""; 0]);
        assert_eq!(committed_by(&mut harness, character(key::RETURN)), "你");
    }
}

#[test]
fn a_digit_of_the_number_pad_stays_in_the_composition() {
    let model = letters_and_digits();
    for layout in LAYOUTS {
        let mut harness = harness(&model, layout);
        for digit in b'0'..=b'9' {
            compose_ni(&mut harness);
            harness.committed.clear();
            assert!(harness.press(number_pad(digit)));
            assert_eq!(harness.committed, "");
            let expected = format!("你{}", char::from(digit));
            assert_eq!(harness.text(), expected, "{layout:?}");
            assert_eq!(committed_by(&mut harness, character(key::RETURN)), expected);
        }
    }
}

#[test]
fn a_shifted_digit_types_punctuation() {
    let model = letters_and_digits();
    for layout in LAYOUTS {
        let mut harness = harness(&model, layout);
        assert_eq!(committed_by(&mut harness, shift(b'!')), "！");
        assert_eq!(harness.text(), "");
    }
}

#[test]
fn no_digit_commits_an_unfinished_reading() {
    let mut harness = harness(&letters_and_digits(), KeyboardLayout::Hsu);
    harness.keys("b");
    assert_eq!(harness.text(), "ㄅ");
    for digit in b'0'..=b'9' {
        assert!(harness.press(character(digit)));
        assert_eq!(harness.committed, "");
        assert_eq!(harness.text(), "ㄅ", "{}", char::from(digit));
    }
}
