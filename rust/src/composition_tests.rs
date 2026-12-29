use super::*;
use crate::annotation::{AnnotationDatabase, Annotator};
use crate::braille::Notation;
use crate::completions::{self, Completion, PrefixSearch, Word};
use crate::composed_text::{AnnotationUse, MarkingStatus};
use crate::dictionary::DictionaryFile;
use crate::phrase_table::TextSource;
use crate::test_language_model::sample_dictionary;

/// Words whose value has another number of characters than their reading, and
/// a symbol.
const MORE_WORDS: &str = "\
ㄏㄨㄛˇㄧㄢˋ 🔥 -5
ㄏㄨㄛˇ 火 -3.6
ㄐㄧ 機 -5
ㄧㄢˋ 焰 -5.4
ㄒㄧ 喜歡 -4
_punctuation_< ， 0
_punctuation_< 、 -1
";

const PHRASES: &str = "# format org.openvanilla.mcbopomofo.sorted
公-ㄍㄨㄥ-司-ㄙ-年-ㄋㄧㄢˊ-終-ㄓㄨㄥ -3
司-ㄙ-機-ㄐㄧ -2
年-ㄋㄧㄢˊ-終-ㄓㄨㄥ-獎-ㄐㄧㄤˇ-金-ㄐㄧㄣ -4
金-ㄐㄧㄣ- -5
";

fn now() -> Timestamp {
    Timestamp::from_millis(1_657_772_432_000.0)
}

fn dictionary_with(more_words: &str, phrases: &str) -> Dictionary {
    let mut dictionary = sample_dictionary(more_words);
    dictionary.load(
        DictionaryFile::AssociatedPhrases,
        TextSource::Memory(phrases.as_bytes()),
    );
    dictionary
}

fn dictionary() -> Dictionary {
    dictionary_with(MORE_WORDS, PHRASES)
}

fn words(dictionary: &Dictionary) -> Words<'_> {
    Words {
        dictionary,
        now: now(),
    }
}

fn typed(dictionary: &Dictionary, readings: &str) -> Composition {
    let mut composition = Composition::default();
    for reading in readings.split_whitespace() {
        composition.insert(words(dictionary), reading);
    }
    composition
}

fn text(composition: &Composition) -> String {
    composition.composed(FontAnnotation::Off).text
}

fn values(composition: &Composition, ordered_by_usage: bool) -> Vec<&str> {
    let candidates = composition.candidates(ordered_by_usage);
    candidates.iter().map(|candidate| candidate.value).collect()
}

/// Types keys of the Standard layout and composes them.
fn compose(composition: &mut Composition, words: Words, keys: &str, memory: bool) -> bool {
    for key in keys.bytes() {
        composition.reading_mut().push(key);
    }
    composition.compose_reading(words, memory)
}

#[test]
fn a_reading_without_words_is_dropped() {
    let dictionary = dictionary();
    let mut composition = Composition::default();
    assert!(!compose(&mut composition, words(&dictionary), "1", true));
    assert!(composition.reading().syllable().is_empty());
    assert_eq!(composition.readings(), [] as [String; 0]);
}

#[test]
fn a_composed_reading_takes_the_choice_remembered_in_its_context() {
    let dictionary = dictionary();
    let words = words(&dictionary);
    let mut composition = Composition::default();
    assert!(compose(&mut composition, words, "ru4", true));
    assert_eq!(text(&composition), "際");
    composition.choose("ㄐㄧˋ", "計", CursorAfterChoice::At(1), now());

    for (memory, expected) in [(true, "計"), (false, "際")] {
        composition.clear();
        compose(&mut composition, words, "ru4", memory);
        assert_eq!(text(&composition), expected);
    }
}

#[test]
fn a_rare_word_is_not_remembered() {
    let dictionary = dictionary();
    let words = words(&dictionary);
    let mut composition = Composition::default();
    compose(&mut composition, words, "ru4", true);
    composition.choose("ㄐㄧˋ", "暨", CursorAfterChoice::At(1), now());
    assert_eq!(text(&composition), "暨");
    composition.clear();
    compose(&mut composition, words, "ru4", true);
    assert_eq!(text(&composition), "際");
}

#[test]
fn choosing_moves_past_the_word_or_back() {
    let dictionary = dictionary();
    for (cursor_after, expected) in [
        (CursorAfterChoice::WordEnd, 2),
        (CursorAfterChoice::At(1), 1),
    ] {
        let mut composition = typed(&dictionary, "ㄍㄨㄥ ㄙ ㄍㄠ");
        composition.set_cursor(1);
        composition.choose("ㄍㄨㄥ-ㄙ", "公司", cursor_after, now());
        assert_eq!(composition.cursor(), expected);
    }
}

#[test]
fn a_candidate_that_the_grid_lacks_changes_nothing() {
    let dictionary = dictionary();
    let mut composition = typed(&dictionary, "ㄍㄠ ㄎㄜ");
    composition.set_cursor(1);
    composition.choose("ㄍㄠ", "無", CursorAfterChoice::WordEnd, now());
    assert_eq!(composition.cursor(), 1);
    assert_eq!(text(&composition), "高科");
}

#[test]
fn candidates_are_offered_for_the_reading_beside_the_cursor() {
    let dictionary = dictionary();
    let mut composition = typed(&dictionary, "ㄍㄠ ㄎㄜ ㄐㄧˋ");
    let positions = |composition: &Composition| -> Vec<usize> {
        (0..=5).map(|c| composition.candidate_position(c)).collect()
    };
    assert_eq!(positions(&composition), [0, 0, 1, 2, 2, 2]);
    composition.set_selects_after_cursor(true);
    assert_eq!(positions(&composition), [0, 1, 2, 2, 2, 2]);
    assert_eq!(Composition::default().candidate_position(3), 0);
}

#[test]
fn usage_orders_candidates_of_one_length() {
    let dictionary = dictionary();
    let mut composition = typed(&dictionary, "ㄋㄧㄢˊ ㄓㄨㄥ");
    let unordered = ["年中", "年終", "中", "鍾", "鐘", "終", "盅", "忠"];
    assert_eq!(values(&composition, true), unordered);
    for (reading, value, raw_value) in [
        ("ㄓㄨㄥ", "鐘", ""),
        ("ㄓㄨㄥ", "鐘", ""),
        ("ㄓㄨㄥ", "shown", "忠"),
        ("ㄓㄨㄥ", "shown", "忠"),
        ("ㄓㄨㄥ", "忠", ""),
    ] {
        assert!(composition.record_selection(reading, value, raw_value));
    }
    assert_eq!(values(&composition, false), unordered);
    let ordered = ["年中", "年終", "忠", "鐘", "中", "鍾", "終", "盅"];
    assert_eq!(values(&composition, true), ordered);
}

#[test]
fn cycling_starts_at_the_first_candidate_and_wraps() {
    let dictionary = dictionary();
    for (backwards, expected) in [
        (false, ["刻", "顆", "棵", "柯", "科", "刻"]),
        (true, ["柯", "棵", "顆", "刻", "科", "柯"]),
    ] {
        let mut composition = typed(&dictionary, "ㄎㄜ");
        for value in expected {
            assert!(composition.cycle_candidate(backwards, false, now()));
            assert_eq!(text(&composition), value, "{backwards}");
            assert_eq!(composition.cursor(), 1);
        }
    }
}

#[test]
fn a_word_never_chosen_cycles_to_the_first_candidate_unless_it_shows_it() {
    let dictionary = sample_dictionary("ㄍㄠㄎㄜ 膏棵 -30\n");
    for backwards in [false, true] {
        let mut composition = typed(&dictionary, "ㄍㄠ ㄎㄜ");
        composition.set_cursor(1);
        assert_eq!(text(&composition), "高科");
        assert!(composition.cycle_candidate(backwards, false, now()));
        assert_eq!(text(&composition), "膏棵");
    }

    let mut composition = typed(&dictionary, "ㄍㄠ ㄎㄜ ㄐㄧˋ");
    composition.set_cursor(1);
    assert_eq!(text(&composition), "高科技");
    assert!(composition.cycle_candidate(true, false, now()));
    assert_eq!(text(&composition), "篙科技");
    assert_eq!(composition.cursor(), 1);
    assert!(!Composition::default().cycle_candidate(false, false, now()));
}

fn found(position: usize, reading: &str, value: &str) -> PrefixSearch {
    PrefixSearch::Found {
        position,
        reading: reading.to_owned(),
        value: value.to_owned(),
    }
}

#[test]
fn the_longest_prefix_before_the_cursor_is_completed() {
    let dictionary = dictionary();
    let search = |readings: &str, cursor| {
        let mut composition = typed(&dictionary, readings);
        composition.set_cursor(cursor);
        completions::prefix_before_cursor(&composition, &dictionary)
    };
    assert_eq!(search("ㄍㄨㄥ ㄙ", 2), found(1, "ㄍㄨㄥ-ㄙ", "公司"));
    // Only "公" is before the cursor, and nothing begins with it alone.
    assert_eq!(search("ㄍㄨㄥ ㄙ", 1), found(0, "ㄍㄨㄥ", "公"));
    assert_eq!(
        search("ㄋㄧㄢˊ ㄓㄨㄥ ㄍㄠ", 3),
        PrefixSearch::NothingContinues
    );
    assert_eq!(search("ㄍㄨㄥ ㄙ", 0), PrefixSearch::NoWord);
    assert_eq!(search("ㄏㄨㄛˇ ㄧㄢˋ", 2), PrefixSearch::NoWord);
}

fn completion(reading: &str, value: &str) -> Completion {
    Completion {
        reading: reading.to_owned(),
        value: value.to_owned(),
    }
}

#[test]
fn completions_hold_the_prefix_and_endings_do_not() {
    let dictionary = dictionary();
    let prefix = Word {
        reading: "ㄙ",
        value: "司",
    };
    assert_eq!(
        completions::continuing(&dictionary, prefix),
        [completion("ㄙ-ㄐㄧ", "司機")]
    );
    assert_eq!(
        completions::endings(&dictionary, prefix),
        [completion("ㄐㄧ", "機")]
    );
}

#[test]
fn a_completion_keeps_the_words_around_its_prefix() {
    let dictionary = dictionary();
    let words = sample_dictionary("ㄐㄧㄤˇ 獎 -1\nㄐㄧㄣ 金 -1\n");
    let words = Words {
        dictionary: &words,
        now: now(),
    };
    let mut composition = typed(&dictionary, "ㄍㄠ ㄋㄧㄢˊ ㄓㄨㄥ");
    assert_eq!(text(&composition), "高年中");
    let prefix = Word {
        reading: "ㄋㄧㄢˊ-ㄓㄨㄥ",
        value: "年中",
    };
    let phrase = Word {
        reading: "ㄋㄧㄢˊ-ㄓㄨㄥ-ㄐㄧㄤˇ-ㄐㄧㄣ",
        value: "年中獎金",
    };
    completions::insert(&mut composition, words, 2, prefix, phrase);
    assert_eq!(text(&composition), "高年中獎金");
    assert_eq!(composition.cursor(), 5);
}

#[test]
fn a_completion_splits_a_word_that_its_prefix_partly_covers() {
    let dictionary = dictionary();
    let prefix = Word {
        reading: "ㄙ",
        value: "司",
    };
    let phrase = Word {
        reading: "ㄙ-ㄐㄧ",
        value: "司機",
    };
    let mut composition = typed(&dictionary, "ㄍㄨㄥ ㄙ");
    completions::insert(&mut composition, words(&dictionary), 1, prefix, phrase);
    assert_eq!(text(&composition), "公司機");
    assert_eq!(composition.cursor(), 3);

    // The split stays even when the prefix cannot be forced afterwards.
    let mut composition = typed(&dictionary, "ㄍㄨㄥ ㄙ");
    let unknown = Word {
        reading: "ㄙ",
        value: "無",
    };
    completions::insert(&mut composition, words(&dictionary), 1, unknown, phrase);
    assert_eq!(text(&composition), "公司");
    assert_eq!(composition.walk().nodes().len(), 2);
}

#[test]
fn a_prefix_that_cannot_be_forced_inserts_nothing() {
    let dictionary = dictionary();
    let mut composition = typed(&dictionary, "ㄍㄠ ㄎㄜ");
    let prefix = Word {
        reading: "ㄎㄜ",
        value: "無",
    };
    let phrase = Word {
        reading: "ㄎㄜ-ㄐㄧˋ",
        value: "無計",
    };
    completions::insert(&mut composition, words(&dictionary), 1, prefix, phrase);
    assert_eq!(text(&composition), "高科");
    assert_eq!(composition.readings().len(), 2);
}

#[test]
fn a_part_of_a_shown_word_that_is_not_a_word_is_completed() {
    let phrases = "# format org.openvanilla.mcbopomofo.sorted\n高-ㄍㄠ-科-ㄎㄜ-際-ㄐㄧˋ -3\n";
    let dictionary = dictionary_with("", phrases);
    let mut composition = typed(&dictionary, "ㄋㄧㄢˊ ㄍㄠ ㄎㄜ ㄐㄧˋ");
    assert_eq!(text(&composition), "年高科技");
    composition.set_cursor(3);
    assert_eq!(
        completions::prefix_before_cursor(&composition, &dictionary),
        found(2, "ㄍㄠ-ㄎㄜ", "高科")
    );
    let prefix = Word {
        reading: "ㄍㄠ-ㄎㄜ",
        value: "高科",
    };
    let phrase = Word {
        reading: "ㄍㄠ-ㄎㄜ-ㄐㄧˋ",
        value: "高科際",
    };
    completions::insert(&mut composition, words(&dictionary), 2, prefix, phrase);
    // The following "技" is read like "際" and must not turn into it.
    assert_eq!(text(&composition), "年高科際技");
    assert_eq!(composition.cursor(), 4);
    assert_eq!(
        composition.readings(),
        ["ㄋㄧㄢˊ", "ㄍㄠ", "ㄎㄜ", "ㄐㄧˋ", "ㄐㄧˋ"]
    );
}

#[test]
fn a_repeated_word_is_completed_where_the_cursor_is() {
    let dictionary = dictionary_with(
        "ㄇㄣˋ 悶 -5\nㄇㄣˋㄇㄣˋ 悶悶 -5\nㄅㄨˋ 不 -4\nㄌㄜˋ 樂 -4\n",
        "# format org.openvanilla.mcbopomofo.sorted\n悶-ㄇㄣˋ-悶-ㄇㄣˋ-不-ㄅㄨˋ-樂-ㄌㄜˋ -3\n",
    );
    let prefix = Word {
        reading: "ㄇㄣˋ-ㄇㄣˋ",
        value: "悶悶",
    };
    let phrase = Word {
        reading: "ㄇㄣˋ-ㄇㄣˋ-ㄅㄨˋ-ㄌㄜˋ",
        value: "悶悶不樂",
    };
    let mut composition = typed(&dictionary, "ㄇㄣˋ ㄇㄣˋ ㄇㄣˋ ㄇㄣˋ");
    composition.set_cursor(2);
    completions::insert(&mut composition, words(&dictionary), 1, prefix, phrase);
    assert_eq!(text(&composition), "悶悶不樂悶悶");
    assert_eq!(composition.cursor(), 4);
}

#[test]
fn a_reading_only_the_phrase_has_stays_whole_when_the_phrase_is_edited() {
    let dictionary = dictionary_with(
        "ㄐㄧ 機 -5\nㄍㄨㄥㄙㄐㄧㄚ˙ㄐㄧ 公司家機 -3\n",
        "# format org.openvanilla.mcbopomofo.sorted\n公-ㄍㄨㄥ-司-ㄙ-家-ㄐㄧㄚ˙-機-ㄐㄧ -3\n",
    );
    let words = words(&dictionary);
    let prefix = Word {
        reading: "ㄍㄨㄥ-ㄙ",
        value: "公司",
    };
    let phrase = Word {
        reading: "ㄍㄨㄥ-ㄙ-ㄐㄧㄚ˙-ㄐㄧ",
        value: "公司家機",
    };
    let mut composition = typed(&dictionary, "ㄍㄨㄥ ㄙ");
    completions::insert(&mut composition, words, 1, prefix, phrase);
    assert_eq!(text(&composition), "公司家機");
    assert_eq!(composition.cursor(), 4);

    composition.set_cursor(3);
    composition.insert(words, "ㄍㄠ");
    assert_eq!(text(&composition), "公司家高機");
    assert!(composition.delete(words, Deletion::BeforeCursor));
    assert_eq!(text(&composition), "公司家機");
    composition.set_cursor(1);
    assert!(composition.delete(words, Deletion::AfterCursor));
    // Without the phrase, "ㄍㄨㄥ" reads as its most likely word again.
    assert_eq!(text(&composition), "工家機");

    composition.insert(words, "ㄐㄧㄚ˙");
    assert_eq!(text(&composition), "工家機");
}

#[test]
fn splitting_keeps_a_character_that_only_its_word_reads_that_way() {
    let dictionary = dictionary_with(
        "ㄍㄠㄎㄜ 高課 -3\n",
        "# format org.openvanilla.mcbopomofo.sorted\n高-ㄍㄠ-年-ㄋㄧㄢˊ -3\n",
    );
    let prefix = Word {
        reading: "ㄍㄠ",
        value: "高",
    };
    let phrase = Word {
        reading: "ㄍㄠ-ㄋㄧㄢˊ",
        value: "高年",
    };
    let mut composition = typed(&dictionary, "ㄍㄠ ㄎㄜ");
    assert_eq!(text(&composition), "高課");
    completions::insert(&mut composition, words(&dictionary), 0, prefix, phrase);
    assert_eq!(text(&composition), "高年課");
}

#[test]
fn a_candidate_that_was_not_shown_is_completed_into_one_word() {
    let dictionary = dictionary();
    let prefix = Word {
        reading: "ㄍㄨㄥ",
        value: "公",
    };
    let phrase = Word {
        reading: "ㄍㄨㄥ-ㄙ",
        value: "公司",
    };
    let mut composition = typed(&dictionary, "ㄍㄠ ㄍㄨㄥ");
    assert_eq!(text(&composition), "高工");
    completions::insert(&mut composition, words(&dictionary), 1, prefix, phrase);
    assert_eq!(text(&composition), "高公司");
    assert_eq!(composition.walk().nodes().len(), 2);
}

#[test]
fn a_phrase_without_a_reading_for_each_character_inserts_nothing() {
    let dictionary = dictionary();
    let prefix = Word {
        reading: "ㄙ",
        value: "司",
    };
    for value in ["司", "司機機"] {
        let mut composition = typed(&dictionary, "ㄍㄨㄥ ㄙ");
        let phrase = Word {
            reading: "ㄙ-ㄐㄧ",
            value,
        };
        completions::insert(&mut composition, words(&dictionary), 1, prefix, phrase);
        assert_eq!(text(&composition), "公司");
        assert_eq!(composition.walk().nodes().len(), 1);
        assert_eq!(composition.cursor(), 2);
    }
}

#[test]
fn the_cursor_in_the_text_counts_bytes() {
    let dictionary = dictionary();
    let mut composition = typed(&dictionary, "ㄍㄠ ㄎㄜ");
    composition.set_cursor(1);
    composition.reading_mut().push(b's');
    let composed = composition.composed(FontAnnotation::Off);
    assert_eq!(composed.text, "高ㄋ科");
    assert_eq!(composed.cursor, "高ㄋ".len());
    assert_eq!(composed.between_readings, None);
    assert_eq!(composed.annotation, None);
}

#[test]
fn a_cursor_inside_a_word_of_another_length_is_between_readings() {
    let dictionary = dictionary();
    let mut composition = typed(&dictionary, "ㄏㄨㄛˇ ㄧㄢˋ");
    composition.set_cursor(1);
    let composed = composition.composed(FontAnnotation::Off);
    assert_eq!(composed.text, "🔥");
    assert_eq!(composed.cursor, "🔥".len());
    let between = ("ㄏㄨㄛˇ".to_owned(), "ㄧㄢˋ".to_owned());
    assert_eq!(composed.between_readings, Some(between));
}

fn annotator(variants: &str, pua: &str) -> Annotator {
    let mut annotator = Annotator::default();
    let header = "# format org.openvanilla.mcbopomofo.sorted\n";
    for (database, rows) in [
        (AnnotationDatabase::Variants, variants),
        (AnnotationDatabase::PuaBlocks, pua),
    ] {
        let text = format!("{header}{rows}");
        assert!(annotator.load(database, TextSource::Memory(text.as_bytes())));
    }
    annotator
}

#[test]
fn annotated_text_moves_the_cursor_and_skips_words_of_another_length() {
    let dictionary = dictionary();
    let annotator = annotator("高-ㄍㄠ 高高\n", "");
    let mut composition = typed(&dictionary, "ㄍㄠ ㄒㄧ");
    composition.set_cursor(1);
    let composed = composition.composed(FontAnnotation::On(Some(&annotator)));
    assert_eq!(composed.text, "高高喜歡");
    assert_eq!(composed.cursor, "高高".len());
    let used = AnnotationUse {
        variant_selector: true,
        pua: false,
    };
    assert_eq!(composed.annotation, Some(used));
    let without_annotator = composition.composed(FontAnnotation::On(None));
    assert_eq!(without_annotator.text, "高喜歡");
}

#[test]
fn a_marking_splits_the_text_in_either_direction() {
    let dictionary = dictionary();
    for (begin, cursor) in [(1, 3), (3, 1)] {
        let mut composition = typed(&dictionary, "ㄍㄠ ㄎㄜ ㄐㄧˋ");
        composition.set_cursor(cursor);
        let marking = composition.marking(words(&dictionary), begin, FontAnnotation::Off);
        assert_eq!(marking.text, "高科技");
        assert_eq!(marking.cursor, cursor * "高".len());
        assert_eq!(
            [marking.head, marking.marked, marking.tail],
            ["高", "科技", ""]
        );
        assert_eq!(marking.readings, ["ㄎㄜ", "ㄐㄧˋ"]);
        assert_eq!(marking.status, MarkingStatus::AlreadyExists);
    }
}

#[test]
fn a_marking_is_a_new_phrase_of_two_to_eight_readings() {
    let dictionary = dictionary();
    let status = |count: usize, annotation| {
        let mut composition = typed(&dictionary, &"ㄍㄠ ".repeat(9));
        composition.set_cursor(count);
        composition
            .marking(words(&dictionary), 0, annotation)
            .status
    };
    let too_short = MarkingStatus::TooShort { minimum: 2 };
    assert_eq!(status(1, FontAnnotation::Off), too_short);
    assert_eq!(status(2, FontAnnotation::Off), MarkingStatus::Addable);
    assert_eq!(status(8, FontAnnotation::Off), MarkingStatus::Addable);
    let too_long = MarkingStatus::TooLong { maximum: 8 };
    assert_eq!(status(9, FontAnnotation::Off), too_long);
    assert_eq!(
        status(2, FontAnnotation::On(None)),
        MarkingStatus::UnavailableWithFontAnnotation
    );
}

#[test]
fn the_composition_is_written_in_other_forms() {
    let dictionary = dictionary();
    let composition = typed(&dictionary, "ㄎㄜ ㄐㄧˋ _punctuation_<");
    for (form, expected) in [
        (OutputForm::Readings, "ㄎㄜ-ㄐㄧˋ-_punctuation_<"),
        (
            OutputForm::HtmlRuby,
            "<ruby>科技<rp>(</rp><rt>ㄎㄜ ㄐㄧˋ</rt><rp>)</rp></ruby>，",
        ),
        (OutputForm::HanyuPinyin, "keji，"),
    ] {
        assert_eq!(composition.written_as(form), expected);
    }
    for notation in [Notation::Unicode, Notation::Ascii] {
        let expected = [
            crate::braille::encode("ㄎㄜㄐㄧˋ", notation),
            crate::braille::encode("，", notation),
        ]
        .concat();
        assert_eq!(
            composition.written_as(OutputForm::Braille(notation)),
            expected
        );
    }
}

#[test]
fn the_cursor_moves_within_the_readings() {
    let dictionary = dictionary();
    let mut composition = typed(&dictionary, "ㄍㄠ ㄎㄜ");
    for (movement, moved, cursor) in [
        (CursorMove::Right, false, 2),
        (CursorMove::Left, true, 1),
        (CursorMove::Home, true, 0),
        (CursorMove::Home, true, 0),
        (CursorMove::Left, false, 0),
        (CursorMove::Right, true, 1),
        (CursorMove::End, true, 2),
    ] {
        assert_eq!(composition.move_cursor(movement), moved, "{movement:?}");
        assert_eq!(composition.cursor(), cursor, "{movement:?}");
    }
}

#[test]
fn the_reading_offering_candidates_depends_on_the_setting() {
    let dictionary = dictionary();
    for (selects_after_cursor, cursor, left) in [(false, 1, "科"), (true, 0, "高")] {
        let mut composition = typed(&dictionary, "ㄍㄠ ㄎㄜ");
        composition.set_selects_after_cursor(selects_after_cursor);
        composition.set_cursor(1);
        composition.step_back_to_candidates();
        assert_eq!(composition.cursor(), cursor);
        composition.set_cursor(1);
        composition.delete_candidate_reading(words(&dictionary));
        assert_eq!(text(&composition), left);
    }

    // At either end there is a reading on one side only.
    for (selects_after_cursor, cursor, left) in [(false, 0, "科"), (true, 2, "高")] {
        let mut composition = typed(&dictionary, "ㄍㄠ ㄎㄜ");
        composition.set_selects_after_cursor(selects_after_cursor);
        composition.set_cursor(cursor);
        composition.delete_candidate_reading(words(&dictionary));
        assert_eq!(text(&composition), left);

        composition.delete_candidate_reading(words(&dictionary));
        composition.delete_candidate_reading(words(&dictionary));
        assert_eq!(composition.readings(), [] as [String; 0]);
    }
}

#[test]
fn an_inserted_value_is_selected() {
    let dictionary = dictionary();
    let mut composition = Composition::default();
    composition.insert_with_value(words(&dictionary), "ㄎㄜ", "顆");
    assert_eq!(text(&composition), "顆");
}

#[test]
fn a_typed_symbol_has_alternatives() {
    let dictionary = dictionary();
    let composition = typed(&dictionary, "_punctuation_<");
    assert!(composition.has_alternatives_before_cursor("_punctuation_<"));
    assert!(!composition.has_alternatives_before_cursor("_punctuation_>"));
    assert!(!Composition::default().has_alternatives_before_cursor("_punctuation_<"));
}

#[test]
fn annotated_text_reports_private_use_glyphs() {
    let dictionary = dictionary();
    let annotator = annotator("科-ㄎㄜ 科\n高-na 高高\n", "ㄍㄠ 注\n");
    let composition = typed(&dictionary, "ㄍㄠ _punctuation_< ㄎㄜ");
    let composed = composition.composed(FontAnnotation::On(Some(&annotator)));
    assert_eq!(composed.text, "高高注，科");
    let used = AnnotationUse {
        variant_selector: true,
        pua: true,
    };
    assert_eq!(composed.annotation, Some(used));
}

#[test]
fn an_annotator_that_was_not_loaded_leaves_the_text_plain() {
    let dictionary = dictionary();
    let mut composition = typed(&dictionary, "ㄍㄠ ㄎㄜ");
    composition.set_cursor(1);
    let composed = composition.composed(FontAnnotation::On(Some(&Annotator::default())));
    assert_eq!(composed.text, "高科");
    assert_eq!(composed.cursor, "高".len());
    assert_eq!(composed.annotation, Some(AnnotationUse::default()));
}

#[test]
fn a_cursor_before_a_word_of_another_length_is_not_between_readings() {
    let dictionary = dictionary();
    for (readings, cursor, before) in [("ㄏㄨㄛˇ ㄧㄢˋ", 0, ""), ("ㄍㄠ ㄏㄨㄛˇ ㄧㄢˋ", 1, "高")]
    {
        let mut composition = typed(&dictionary, readings);
        composition.set_cursor(cursor);
        let composed = composition.composed(FontAnnotation::Off);
        assert_eq!(composed.cursor, before.len());
        assert_eq!(composed.between_readings, None);
    }
}

#[test]
fn a_cursor_inside_a_later_word_counts_the_characters_before_it() {
    let dictionary = dictionary();
    let mut composition = typed(&dictionary, "ㄍㄠ ㄍㄨㄥ ㄙ");
    composition.set_cursor(2);
    let composed = composition.composed(FontAnnotation::Off);
    assert_eq!(composed.text, "高公司");
    assert_eq!(composed.cursor, "高公".len());
}

#[test]
fn the_unfinished_reading_can_be_read() {
    let mut composition = Composition::default();
    composition.reading_mut().push(b's');
    assert_eq!(composition.reading().syllable().to_string(), "ㄋ");
}

#[test]
fn usage_is_kept_in_the_file_at_its_path() {
    let dictionary = dictionary();
    let path = std::env::temp_dir().join(format!(
        "mcbopomofo-composition-usage-{}",
        std::process::id()
    ));
    let mut recording = Composition::default();
    recording.set_usage_path(Some(path.clone()));
    for _ in 0..2 {
        assert!(recording.record_selection("ㄓㄨㄥ", "鐘", ""));
    }

    let mut composition = typed(&dictionary, "ㄓㄨㄥ");
    composition.set_usage_path(Some(path.clone()));
    assert_eq!(values(&composition, true)[0], "鐘");
    composition.set_usage_path(None);
    assert_eq!(values(&composition, true)[0], "中");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_word_with_the_lowest_remembered_score_or_less_is_not_remembered() {
    let dictionary = sample_dictionary("ㄐㄧˋ 跡 -8\nㄐㄧˋ 寂 -7.9\n");
    let words = words(&dictionary);
    for (chosen, expected) in [("跡", "際"), ("寂", "寂")] {
        let mut composition = Composition::default();
        compose(&mut composition, words, "ru4", true);
        composition.choose("ㄐㄧˋ", chosen, CursorAfterChoice::At(1), now());
        composition.clear();
        compose(&mut composition, words, "ru4", true);
        assert_eq!(text(&composition), expected);
    }
}

#[test]
fn a_word_without_another_candidate_has_no_alternatives() {
    let dictionary = dictionary();
    let composition = typed(&dictionary, "ㄉㄧˊ");
    assert!(!composition.has_alternatives_before_cursor("ㄉㄧˊ"));
}

#[test]
fn a_phrase_no_longer_than_its_prefix_has_no_ending() {
    let dictionary = dictionary();
    let prefix = Word {
        reading: "ㄐㄧㄣ",
        value: "金",
    };
    assert_eq!(completions::endings(&dictionary, prefix), []);
    assert_eq!(
        completions::continuing(&dictionary, prefix),
        [completion("ㄐㄧㄣ", "金")]
    );
}
