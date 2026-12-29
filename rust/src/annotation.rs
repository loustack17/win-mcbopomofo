//! Annotates characters for fonts that draw Bopomofo next to them, choosing the
//! reading with a Unicode variation selector or a glyph in the Private Use Area.

use crate::phrase_table::{PhraseTable, TextSource};

/// The reading under which the variant without any Bopomofo is listed.
const UNANNOTATED: &str = "na";

#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum AnnotationDatabase {
    PuaBlocks,
    Variants,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Annotation {
    pub text: String,
    pub has_variant_selector: bool,
    pub has_pua: bool,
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
            return Some(Annotation {
                has_variant_selector: variant != character,
                text: variant,
                has_pua: false,
            });
        }
        // A variant equal to the reading counts as missing.
        let Some(unannotated) = find_variant(UNANNOTATED).filter(|variant| variant != reading)
        else {
            return Some(unchanged(character));
        };
        let pua_glyph = text_after_key(pua_blocks, &format!("{reading} "));
        Some(Annotation {
            has_variant_selector: true,
            has_pua: pua_glyph.is_some(),
            text: unannotated + pua_glyph.as_deref().unwrap_or_default(),
        })
    }
}

fn unchanged(character: &str) -> Annotation {
    Annotation {
        text: character.to_owned(),
        has_variant_selector: false,
        has_pua: false,
    }
}

fn text_after_key(table: &PhraseTable, key: &str) -> Option<String> {
    let row = table.rows_with_prefix(key).next()?;
    let text = row.splitn(2, |&b| b == b' ').nth(1)?;
    (!text.is_empty()).then(|| String::from_utf8_lossy(text).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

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
