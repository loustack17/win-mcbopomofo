//! What tests need around the code under test.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::annotation::{AnnotationDatabase, Annotator};
use crate::dictionary::{Dictionary, DictionaryFile};
use crate::icu::Timestamp;
use crate::phrase_table::TextSource;

/// The moment at which text is composed: 14 July 2022.
pub const NOW: Timestamp = Timestamp::from_millis(1_657_772_432_000.0);
/// The moment that date macros are expanded at: 15 June 2026, 11:30 UTC.
pub const JUNE_2026: Timestamp = Timestamp::from_millis(1_781_523_000_000.0);

pub fn dictionary_from(files: &[(DictionaryFile, &str)]) -> Dictionary {
    let mut dictionary = Dictionary::default();
    for &(file, text) in files {
        dictionary.load(file, TextSource::Memory(text.as_bytes()));
    }
    dictionary
}

pub fn annotator_of(variants: TextSource, pua: TextSource) -> Annotator {
    let mut annotator = Annotator::default();
    assert!(annotator.load(AnnotationDatabase::Variants, variants));
    assert!(annotator.load(AnnotationDatabase::PuaBlocks, pua));
    annotator
}

/// A directory of its own, removed when dropped. Its name is not ASCII, as a
/// user's may not be.
pub struct TemporaryDirectory(PathBuf);

impl TemporaryDirectory {
    pub fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "mcbopomofo-測試-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn file(&self) -> PathBuf {
        self.0.join("candidate-usage.txt")
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
