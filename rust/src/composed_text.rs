//! What the walk looks like as text: the composing buffer, a marked part of it,
//! and the other forms it can be committed in.

use crate::annotation::Annotator;
use crate::braille::{self, Notation};
use crate::composition::Words;
use crate::pinyin;
use crate::reading_grid::{join_readings, split_readings};
use crate::syllable::Syllable;
use crate::walk::{Walk, WalkedNode};

const MINIMUM_MARKED_READINGS: usize = 2;
const MAXIMUM_MARKED_READINGS: usize = 8;

/// Whether the text is drawn by a font that shows Bopomofo next to characters.
#[derive(Clone, Copy, Debug)]
pub enum FontAnnotation<'a> {
    Off,
    /// Without an annotator the characters stay as they are.
    On(Option<&'a Annotator>),
}

/// What the annotated characters of a text use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnnotationUse {
    pub variant_selector: bool,
    pub pua: bool,
}

#[derive(Debug, Default)]
pub struct Composed {
    pub text: String,
    /// In bytes.
    pub cursor: usize,
    /// The readings around a cursor that the text cannot show between them.
    pub between_readings: Option<(String, String)>,
    /// None when no character is annotated.
    pub annotation: Option<AnnotationUse>,
}

impl Composed {
    pub fn insert_at_cursor(&mut self, text: &str) {
        self.text.insert_str(self.cursor, text);
        self.cursor += text.len();
    }

    fn note_annotation(&mut self, used: AnnotationUse) {
        let total = self.annotation.get_or_insert_default();
        total.variant_selector |= used.variant_selector;
        total.pua |= used.pua;
    }
}

/// A word as it is shown, one piece for each of its characters.
struct ShownWord {
    characters: Vec<String>,
    annotation: Option<AnnotationUse>,
}

impl ShownWord {
    /// Annotates only when each character has a reading of its own.
    fn of(node: &WalkedNode, readings: &[String], annotation: FontAnnotation) -> Self {
        match annotation {
            FontAnnotation::On(Some(annotator)) if node.value.chars().count() == readings.len() => {
                Self::annotated(&node.value, readings, annotator)
            }
            _ => Self {
                characters: node.value.chars().map(String::from).collect(),
                annotation: None,
            },
        }
    }

    fn annotated(value: &str, readings: &[String], annotator: &Annotator) -> Self {
        let mut used = AnnotationUse::default();
        let characters = value
            .chars()
            .zip(readings)
            .map(|(character, reading)| {
                let character = character.to_string();
                let Some(annotated) = annotator.annotate(&character, reading) else {
                    return character;
                };
                used.variant_selector |= annotated.has_variant_selector;
                used.pua |= annotated.has_pua;
                annotated.text
            })
            .collect();
        Self {
            characters,
            annotation: Some(used),
        }
    }

    fn length_of_first(&self, count: usize) -> usize {
        self.characters.iter().take(count).map(String::len).sum()
    }
}

/// A cursor inside a word goes after as many characters as there are readings
/// before it, or after the whole word if the word is shorter.
pub fn compose(
    walk: &Walk,
    readings: &[String],
    cursor: usize,
    annotation: FontAnnotation,
) -> Composed {
    let mut composed = Composed::default();
    let mut start = 0;
    for node in walk.nodes() {
        let end = start + node.length;
        let word = ShownWord::of(node, &readings[start..end], annotation);
        if end <= cursor {
            composed.cursor += word.length_of_first(usize::MAX);
        } else if start < cursor {
            composed.cursor += word.length_of_first(cursor - start);
            if node.value.chars().count() != node.length {
                composed.between_readings =
                    Some((readings[cursor - 1].clone(), readings[cursor].clone()));
            }
        }
        if let Some(used) = word.annotation {
            composed.note_annotation(used);
        }
        composed.text.extend(word.characters);
        start = end;
    }
    composed
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkingStatus {
    UnavailableWithFontAnnotation,
    TooShort { minimum: usize },
    TooLong { maximum: usize },
    AlreadyExists,
    Addable,
}

/// A part of the composed text that may be added as a phrase.
#[derive(Debug)]
pub struct Marking {
    pub text: String,
    /// In bytes.
    pub cursor: usize,
    pub head: String,
    pub marked: String,
    pub tail: String,
    pub readings: Vec<String>,
    pub status: MarkingStatus,
}

/// The marking runs from `begin` to `cursor`, in either order.
pub fn mark(
    walk: &Walk,
    readings: &[String],
    begin: usize,
    cursor: usize,
    annotation: FontAnnotation,
    words: Words,
) -> Marking {
    let at_begin = compose(walk, readings, begin, annotation);
    let at_cursor = compose(walk, readings, cursor, annotation);
    let first = at_begin.cursor.min(at_cursor.cursor);
    let last = at_begin.cursor.max(at_cursor.cursor);
    let text = at_cursor.text;
    let marked = text[first..last].to_owned();
    let marked_range = begin.min(cursor)..begin.max(cursor);
    let readings = readings.get(marked_range).unwrap_or_default().to_vec();
    let status = if matches!(annotation, FontAnnotation::On(_)) {
        MarkingStatus::UnavailableWithFontAnnotation
    } else {
        marking_status(&readings, &marked, words)
    };
    Marking {
        head: text[..first].to_owned(),
        tail: text[last..].to_owned(),
        cursor: at_cursor.cursor,
        text,
        marked,
        readings,
        status,
    }
}

fn marking_status(readings: &[String], marked: &str, words: Words) -> MarkingStatus {
    if readings.len() < MINIMUM_MARKED_READINGS {
        MarkingStatus::TooShort {
            minimum: MINIMUM_MARKED_READINGS,
        }
    } else if readings.len() > MAXIMUM_MARKED_READINGS {
        MarkingStatus::TooLong {
            maximum: MAXIMUM_MARKED_READINGS,
        }
    } else if words
        .dictionary
        .unigrams(&join_readings(readings), || words.now)
        .iter()
        .any(|unigram| unigram.value == marked)
    {
        MarkingStatus::AlreadyExists
    } else {
        MarkingStatus::Addable
    }
}

#[derive(Clone, Copy, Debug)]
pub enum OutputForm {
    Readings,
    HtmlRuby,
    HanyuPinyin,
    Braille(Notation),
}

pub fn written_as(walk: &Walk, readings: &[String], form: OutputForm) -> String {
    let nodes = walk.nodes().iter();
    match form {
        OutputForm::Readings => join_readings(readings),
        OutputForm::HtmlRuby => nodes.map(ruby).collect(),
        OutputForm::HanyuPinyin => nodes.map(hanyu_pinyin).collect(),
        OutputForm::Braille(notation) => nodes.map(|node| braille_of(node, notation)).collect(),
    }
}

/// Punctuation and symbols are typed with private readings, so their value
/// stands for itself.
fn is_symbol(node: &WalkedNode) -> bool {
    node.reading.starts_with('_')
}

fn ruby(node: &WalkedNode) -> String {
    if is_symbol(node) {
        return node.value.clone();
    }
    let reading = split_readings(&node.reading).join(" ");
    format!(
        "<ruby>{}<rp>(</rp><rt>{reading}</rt><rp>)</rp></ruby>",
        node.value
    )
}

fn hanyu_pinyin(node: &WalkedNode) -> String {
    if is_symbol(node) {
        return node.value.clone();
    }
    split_readings(&node.reading)
        .into_iter()
        .map(|reading| pinyin::spell(&Syllable::parse(reading)))
        .collect()
}

fn braille_of(node: &WalkedNode, notation: Notation) -> String {
    if is_symbol(node) {
        braille::encode(&node.value, notation)
    } else {
        braille::encode(&split_readings(&node.reading).concat(), notation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::annotation::AnnotationDatabase;
    use crate::phrase_table::TextSource;

    const VARIANTS: &str = "# format org.openvanilla.mcbopomofo.sorted
一-na 一\u{E01E0}
一-ㄧ 一
一-ㄧˊ 一\u{E01E1}
一-ㄧˋ 一\u{E01E2}
個-na 個\u{E01E0}
個-ㄍㄜˇ 個\u{E01E2}
個-ㄍㄜˋ 個
個-ㄍㄜ˙ 個\u{E01E1}";

    const PUA: &str = "# format org.openvanilla.mcbopomofo.sorted
ㄍㄚˋ \u{F145}
ㄧㄚˊ \u{F4BB}";

    fn annotator_of(variants: TextSource, pua: TextSource) -> Annotator {
        let mut annotator = Annotator::default();
        assert!(annotator.load(AnnotationDatabase::Variants, variants));
        assert!(annotator.load(AnnotationDatabase::PuaBlocks, pua));
        annotator
    }

    fn sample_annotator() -> Annotator {
        annotator_of(
            TextSource::Memory(VARIANTS.as_bytes()),
            TextSource::Memory(PUA.as_bytes()),
        )
    }

    fn annotated(annotator: &Annotator, value: &str, readings: &[&str]) -> ShownWord {
        let readings: Vec<String> = readings.iter().copied().map(String::from).collect();
        ShownWord::annotated(value, &readings, annotator)
    }

    fn used(variant_selector: bool, pua: bool) -> AnnotationUse {
        AnnotationUse {
            variant_selector,
            pua,
        }
    }

    #[test]
    fn an_annotator_without_data_shows_plain_characters() {
        let word = annotated(&Annotator::default(), "個", &["ㄍㄜˋ"]);
        assert_eq!(word.characters.concat(), "個");
        assert_eq!(word.annotation, Some(used(false, false)));
    }

    #[test]
    fn each_character_is_annotated_with_its_reading() {
        let annotator = sample_annotator();
        let readings = ["ㄍㄜˋ", "ㄖㄣˊ", "ㄧˊ", "ㄍㄜ˙", "ㄖㄣˊ", "ㄧ", "ㄍㄚˋ"];
        let word = annotated(&annotator, "個人一個人一個", &readings);
        let text = "個人一\u{E01E1}個\u{E01E1}人一個\u{E01E0}\u{F145}";
        assert_eq!(word.characters.concat(), text);
        assert_eq!(word.annotation, Some(used(true, true)));
        assert_eq!(word.length_of_first(0), 0);
        assert_eq!(word.length_of_first(1), "個".len());
        assert_eq!(word.length_of_first(3), "個人一\u{E01E1}".len());
        assert_eq!(
            word.length_of_first(6),
            "個人一\u{E01E1}個\u{E01E1}人一".len()
        );
        assert_eq!(word.length_of_first(7), text.len());
    }

    #[test]
    fn annotations_report_what_they_use() {
        let annotator = sample_annotator();
        for (last, suffix, expected) in [
            ("ㄍㄜˋ", "", used(false, false)),
            ("ㄍㄚˋ", "\u{E01E0}\u{F145}", used(true, true)),
            ("ㄍ", "\u{E01E0}", used(true, false)),
        ] {
            let readings = ["ㄍㄜˋ", "ㄖㄣˊ", "ㄧ", "ㄍㄜˋ", "ㄖㄣˊ", "ㄧ", last];
            let word = annotated(&annotator, "個人一個人一個", &readings);
            assert_eq!(word.characters.concat(), format!("個人一個人一個{suffix}"));
            assert_eq!(word.annotation, Some(expected), "{last}");
        }
    }

    #[test]
    fn annotations_of_the_data() {
        let data = |name| format!("{}/../data/{name}", env!("CARGO_MANIFEST_DIR"));
        let (variants, pua) = (data("bpmfvs-variants.txt"), data("bpmfvs-pua.txt"));
        let annotator = annotator_of(
            TextSource::File(variants.as_ref()),
            TextSource::File(pua.as_ref()),
        );
        let word = annotated(&annotator, "銀行行", &["ㄧㄣˊ", "ㄏㄤˊ", "ㄍㄜˋ"]);
        assert_eq!(word.characters.concat(), "銀行\u{E01E1}行\u{E01E0}\u{F156}");
        assert_eq!(word.annotation, Some(used(true, true)));
        let lengths: Vec<usize> = (0..=3).map(|count| word.length_of_first(count)).collect();
        assert_eq!(lengths, [0, 3, 10, 20]);
    }
}
