//! Annotates characters for fonts that draw Bopomofo next to them, choosing the
//! reading with a Unicode variation selector or a glyph in the Private Use Area.

use crate::phrase_table::{PhraseTable, TextSource, after_key};

/// The reading under which the variant without any Bopomofo is listed.
const UNANNOTATED: &str = "na";

#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum AnnotationDatabase {
    PuaBlocks,
    Variants,
}

/// What an annotated character needs to show its reading. Each kind includes
/// what the kinds before it need.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnnotationUse {
    #[default]
    Plain,
    VariantSelector,
    /// A glyph in the Private Use Area, after a variation selector.
    Pua,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Annotation {
    pub text: String,
    pub used: AnnotationUse,
}

#[derive(Debug, Default)]
pub struct Annotator {
    pua_blocks: Option<PhraseTable>,
    variants: Option<PhraseTable>,
}

impl Annotator {
    /// Keeps the previous database and returns false if the source cannot be
    /// read or lacks the header.
    pub fn load(&mut self, database: AnnotationDatabase, source: TextSource) -> bool {
        let table = PhraseTable::open(source).ok();
        let Some(table) = table.filter(PhraseTable::has_header) else {
            return false;
        };
        match database {
            AnnotationDatabase::PuaBlocks => self.pua_blocks = Some(table),
            AnnotationDatabase::Variants => self.variants = Some(table),
        }
        true
    }

    pub fn is_loaded(&self) -> bool {
        self.pua_blocks.is_some() && self.variants.is_some()
    }

    pub fn annotate(&self, character: &str, reading: &str) -> Option<Annotation> {
        let (pua_blocks, variants) = (self.pua_blocks.as_ref()?, self.variants.as_ref()?);
        let find_variant =
            |reading: &str| text_after_key(variants, &format!("{character}-{reading} "));

        if let Some(variant) = find_variant(reading) {
            let used = if variant == character {
                AnnotationUse::Plain
            } else {
                AnnotationUse::VariantSelector
            };
            return Some(Annotation {
                text: variant,
                used,
            });
        }
        // A variant equal to the reading counts as missing.
        let Some(unannotated) = find_variant(UNANNOTATED).filter(|variant| variant != reading)
        else {
            return Some(unchanged(character));
        };
        let annotation = match text_after_key(pua_blocks, &format!("{reading} ")) {
            Some(pua_glyph) => Annotation {
                text: unannotated + &pua_glyph,
                used: AnnotationUse::Pua,
            },
            None => Annotation {
                text: unannotated,
                used: AnnotationUse::VariantSelector,
            },
        };
        Some(annotation)
    }
}

fn unchanged(character: &str) -> Annotation {
    Annotation {
        text: character.to_owned(),
        used: AnnotationUse::Plain,
    }
}

fn text_after_key(table: &PhraseTable, key: &str) -> Option<String> {
    let row = table.rows_with_prefix(key).next()?;
    let text = after_key(row)?;
    (!text.is_empty()).then(|| String::from_utf8_lossy(text).into_owned())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::test_support::annotator_of;

    /// The databases of upstream's annotator tests.
    const UPSTREAM_VARIANTS: &str = "\
# format org.openvanilla.mcbopomofo.sorted
一-na 一\u{E01E0}
一-ㄧ 一
一-ㄧˊ 一\u{E01E1}
一-ㄧˋ 一\u{E01E2}
個-na 個\u{E01E0}
個-ㄍㄜˇ 個\u{E01E2}
個-ㄍㄜˋ 個
個-ㄍㄜ˙ 個\u{E01E1}";

    const UPSTREAM_PUA_BLOCKS: &str = "\
# format org.openvanilla.mcbopomofo.sorted
ㄍㄚˋ \u{F145}
ㄧㄚˊ \u{F4BB}";

    type Case<'a> = (&'a str, &'a str, &'a str, AnnotationUse);

    fn assert_annotates(annotator: &Annotator, cases: &[Case]) {
        for &(character, reading, text, used) in cases {
            let expected = Annotation {
                text: text.to_owned(),
                used,
            };
            assert_eq!(
                annotator.annotate(character, reading),
                Some(expected),
                "{character} {reading}"
            );
        }
    }

    #[test]
    fn an_annotator_without_databases_annotates_nothing() {
        let annotator = Annotator::default();
        assert!(!annotator.is_loaded());
        assert_eq!(annotator.annotate("個", "ㄍㄜˋ"), None);
    }

    #[test]
    fn a_character_is_marked_as_its_reading_needs() {
        use AnnotationUse::{Plain, Pua, VariantSelector};
        let annotator = annotator_of(
            TextSource::Memory(UPSTREAM_VARIANTS.as_bytes()),
            TextSource::Memory(UPSTREAM_PUA_BLOCKS.as_bytes()),
        );
        assert!(annotator.is_loaded());
        assert_annotates(
            &annotator,
            &[
                ("個", "ㄍㄜˋ", "個", Plain),
                ("個", "ㄍㄜ˙", "個\u{E01E1}", VariantSelector),
                ("個", "ㄍㄚˋ", "個\u{E01E0}\u{F145}", Pua),
                ("個", "ㄍ", "個\u{E01E0}", VariantSelector),
                ("人", "ㄖㄣˊ", "人", Plain),
            ],
        );
    }

    #[test]
    fn the_data_annotates_characters_with_their_readings() {
        use AnnotationUse::{Plain, Pua, VariantSelector};
        let data = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../data"));
        let annotator = annotator_of(
            TextSource::File(&data.join("bpmfvs-variants.txt")),
            TextSource::File(&data.join("bpmfvs-pua.txt")),
        );
        assert_annotates(
            &annotator,
            &[
                // The default reading.
                ("行", "ㄒㄧㄥˊ", "行", Plain),
                ("行", "ㄏㄤˊ", "行\u{E01E1}", VariantSelector),
                ("行", "ㄍㄜˋ", "行\u{E01E0}\u{F156}", Pua),
                // No such block.
                ("行", "ㄅㄧㄤˋ", "行\u{E01E0}", VariantSelector),
                ("A", "ㄍㄜˋ", "A", Plain),
                ("，", "_punctuation_<", "，", Plain),
            ],
        );
    }

    #[test]
    fn only_databases_with_a_header_are_loaded() {
        let mut annotator = Annotator::default();
        assert!(!annotator.load(AnnotationDatabase::PuaBlocks, TextSource::Memory(b"a b\n")));
        assert!(annotator.load(
            AnnotationDatabase::PuaBlocks,
            TextSource::Memory(b"# format org.openvanilla.mcbopomofo.sorted\r\nr P\r\n"),
        ));
        assert!(!annotator.is_loaded());
        assert_eq!(annotator.annotate("c", "r"), None);
        assert!(annotator.load(
            AnnotationDatabase::Variants,
            TextSource::Memory(b"# format org.openvanilla.mcbopomofo.sorted\r\nc-na V\r\n"),
        ));
        let annotation = annotator.annotate("c", "r").unwrap();
        assert_eq!(annotation.text, "VP");
    }
}
