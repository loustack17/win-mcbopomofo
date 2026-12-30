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
        self.dictionary.load(DictionaryFile::Model, path);
        log_loading(path, self.is_model_loaded());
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
        self.dictionary
            .load(DictionaryFile::AssociatedPhrases, path);
        log_loading(path, self.dictionary.has_associated_phrases());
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
