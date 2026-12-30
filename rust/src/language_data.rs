//! The dictionaries of the data directory together with the user's files.

use std::path::Path;

use crate::annotation::{AnnotationDatabase, Annotator};
use crate::dictionary::{Converter, Dictionary, DictionaryFile};
use crate::icu::Timestamp;
use crate::log;
use crate::session::{Effect, Sources};
use crate::user_files::UserFiles;

const MODEL_FILE: &str = "data.txt";
const ASSOCIATED_PHRASES_FILE: &str = "associated-phrases-v2.txt";
const PUA_FILE: &str = "bpmfvs-pua.txt";
const VARIANTS_FILE: &str = "bpmfvs-variants.txt";

#[derive(Debug, Default)]
pub struct LanguageData {
    dictionary: Dictionary,
    annotator: Annotator,
    user_files: Option<UserFiles>,
}

impl LanguageData {
    pub fn open(data_directory: &Path, user_directory: Option<&Path>) -> Self {
        let mut data = Self::default();
        data.load_model(&data_directory.join(MODEL_FILE));
        data.load_associated_phrases(&data_directory.join(ASSOCIATED_PHRASES_FILE));
        for (database, name) in [
            (AnnotationDatabase::PuaBlocks, PUA_FILE),
            (AnnotationDatabase::Variants, VARIANTS_FILE),
        ] {
            let path = data_directory.join(name);
            let loaded = data.annotator.load(database, &path);
            log_loading(&path, loaded);
        }
        data.user_files = user_directory.and_then(UserFiles::open);
        data.reload_changed_user_files();
        data
    }

    /// A file that cannot be read unloads the model.
    pub fn load_model(&mut self, path: &Path) {
        let loaded = self.dictionary.load(DictionaryFile::Model, path);
        log_loading(path, loaded.is_ok());
    }

    pub fn is_model_loaded(&self) -> bool {
        self.dictionary.is_model_loaded()
    }

    pub fn reload_changed_user_files(&mut self) {
        if let Some(files) = &mut self.user_files {
            files.reload_changed(&mut self.dictionary);
        }
    }

    pub fn set_converter(&mut self, converter: Converter) {
        self.dictionary.converter = Some(converter);
    }

    pub fn set_converter_enabled(&mut self, enabled: bool) {
        self.dictionary.converter_enabled = enabled;
    }

    pub fn sources(&self, now: Timestamp) -> Sources<'_> {
        Sources {
            dictionary: &self.dictionary,
            annotator: Some(&self.annotator),
            now,
        }
    }

    /// Carries out the edits of the user's phrases among the effects, in order.
    pub fn carry_out_phrase_edits(&mut self, effects: &[Effect]) {
        let Some(files) = &mut self.user_files else {
            return;
        };
        for effect in effects {
            match effect {
                Effect::AddUserPhrase { reading, phrase } => {
                    files.add_phrase(&mut self.dictionary, reading, phrase);
                }
                Effect::ExcludeUserPhrase { reading, phrase } => {
                    files.exclude_phrase(&mut self.dictionary, reading, phrase);
                }
                _ => {}
            }
        }
    }

    fn load_associated_phrases(&mut self, path: &Path) {
        let loaded = self
            .dictionary
            .load(DictionaryFile::AssociatedPhrases, path);
        log_loading(path, loaded.is_ok());
    }
}

fn log_loading(path: &Path, loaded: bool) {
    let path = path.display();
    if loaded {
        log::info(format_args!("Loaded {path}"));
    } else {
        log::warn(format_args!("Failed to load {path}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{JUNE_2026, TemporaryDirectory, sorted_table_text};

    fn data_directory() -> TemporaryDirectory {
        let data = TemporaryDirectory::new();
        data.write(MODEL_FILE, &sorted_table_text("s 甲 -3.5\n"));
        data
    }

    fn values(words: &LanguageData) -> Vec<String> {
        let unigrams = words.dictionary.unigrams("s", JUNE_2026);
        unigrams.into_iter().map(|unigram| unigram.value).collect()
    }

    fn add() -> Effect {
        Effect::AddUserPhrase {
            reading: "s".to_owned(),
            phrase: "乙".to_owned(),
        }
    }

    fn exclude() -> Effect {
        Effect::ExcludeUserPhrase {
            reading: "s".to_owned(),
            phrase: "乙".to_owned(),
        }
    }

    #[test]
    fn phrase_edits_are_carried_out_in_order() {
        for (effects, expected) in [
            (vec![add()], ["乙", "甲"].as_slice()),
            (vec![add(), Effect::Beep, exclude()], &["甲"]),
            (vec![exclude(), Effect::Redraw, add()], &["乙", "甲"]),
        ] {
            let data = data_directory();
            let user = TemporaryDirectory::new();
            let mut words = LanguageData::open(data.path(), Some(user.path()));
            words.carry_out_phrase_edits(&effects);
            assert_eq!(values(&words), expected, "{effects:?}");
        }
    }

    #[test]
    fn without_a_user_directory_edits_are_ignored() {
        let data = data_directory();
        let mut words = LanguageData::open(data.path(), None);

        words.carry_out_phrase_edits(&[add()]);
        words.reload_changed_user_files();

        assert_eq!(values(&words), ["甲"]);
    }

    #[test]
    fn a_model_that_cannot_be_read_unloads_the_model() {
        let data = data_directory();
        let mut words = LanguageData::open(data.path(), None);
        assert!(words.is_model_loaded());

        words.load_model(&data.path().join("missing.txt"));
        assert!(!words.is_model_loaded());

        words.load_model(&data.path().join(MODEL_FILE));
        assert!(words.is_model_loaded());
    }

    #[test]
    fn the_converter_applies_while_enabled() {
        let data = data_directory();
        let mut words = LanguageData::open(data.path(), None);
        words.set_converter(Box::new(|value| format!("{value}!")));
        assert_eq!(values(&words), ["甲"]);

        words.set_converter_enabled(true);
        assert_eq!(values(&words), ["甲!"]);
    }
}
