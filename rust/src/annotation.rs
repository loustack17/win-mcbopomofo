//! Annotates characters for fonts that draw Bopomofo next to them, choosing the
//! reading with a Unicode variation selector or a glyph in the Private Use Area.

use crate::table::{Source, Table};

/// The reading under which the variant without any Bopomofo is listed.
const UNANNOTATED: &str = "na";

#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum Database {
    /// Bopomofo blocks in the Private Use Area, by reading.
    Pua,
    /// Variants of characters, by character and reading.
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
    pua: Option<Table>,
    variants: Option<Table>,
}

impl Annotator {
    /// Keeps the previous database and returns false if the source cannot be
    /// read or lacks the header.
    pub fn load(&mut self, database: Database, source: Source) -> bool {
        let Some(table) = Table::open(source).ok().filter(Table::has_header) else {
            return false;
        };
        match database {
            Database::Pua => self.pua = Some(table),
            Database::Variants => self.variants = Some(table),
        }
        true
    }

    pub fn is_loaded(&self) -> bool {
        self.pua.is_some() && self.variants.is_some()
    }

    /// Returns `None` until both databases are loaded.
    pub fn annotate(&self, character: &str, reading: &str) -> Option<Annotation> {
        let (pua, variants) = (self.pua.as_ref()?, self.variants.as_ref()?);
        let variant = |reading: &str| lookup(variants, &format!("{character}-{reading} "));
        let annotation = |text, has_variant_selector, has_pua| Annotation {
            text,
            has_variant_selector,
            has_pua,
        };

        if let Some(text) = variant(reading) {
            // Anything but the character itself carries a selector.
            let has_selector = text != character;
            return Some(annotation(text, has_selector, false));
        }
        let Some(unannotated) = variant(UNANNOTATED).filter(|text| text != reading) else {
            return Some(annotation(character.to_owned(), false, false));
        };
        Some(match lookup(pua, &format!("{reading} ")) {
            Some(block) => annotation(unannotated + &block, true, true),
            None => annotation(unannotated, true, false),
        })
    }
}

/// Returns what follows the first space of the first row starting with `key`.
fn lookup(table: &Table, key: &str) -> Option<String> {
    let row = table.rows(key).next()?;
    let text = row.splitn(2, |&b| b == b' ').nth(1)?;
    (!text.is_empty()).then(|| String::from_utf8_lossy(text).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn databases_need_the_header() {
        let mut annotator = Annotator::default();
        assert!(!annotator.load(Database::Pua, Source::Memory(b"a b\n")));
        assert!(annotator.load(
            Database::Pua,
            Source::Memory(b"# format org.openvanilla.mcbopomofo.sorted\r\nr P\r\n"),
        ));
        assert!(!annotator.is_loaded());
        assert_eq!(annotator.annotate("c", "r"), None);
        assert!(annotator.load(
            Database::Variants,
            Source::Memory(b"# format org.openvanilla.mcbopomofo.sorted\r\nc-na V\r\n"),
        ));
        let annotation = annotator.annotate("c", "r").unwrap();
        assert_eq!(annotation.text, "VP");
    }
}
