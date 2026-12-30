//! The user's phrases, exclusions and replacements on disk, loaded into the
//! dictionary again when they change.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::dictionary::{Dictionary, DictionaryFile};
use crate::{LINE_END, log, phrase_file};

const PHRASES_FILE: &str = "user.txt";
const EXCLUDED_FILE: &str = "exclude.txt";
const REPLACEMENTS_FILE: &str = "phrases-replacement.txt";
const PHRASES_HEADER: &str = "# McBopomofo User Phrases";
const EXCLUDED_HEADER: &str = "# McBopomofo Excluded Phrases";

#[derive(Debug)]
struct WatchedFile {
    path: PathBuf,
    loaded: Option<SystemTime>,
}

impl WatchedFile {
    fn new(path: PathBuf) -> Self {
        Self { path, loaded: None }
    }

    /// Whether the file exists and is not as it was when last recorded.
    fn has_changed(&self) -> bool {
        fs::metadata(&self.path).is_ok_and(|file| {
            let modified = file.modified();
            modified.map_or(true, |modified| Some(modified) != self.loaded)
        })
    }

    /// A file that cannot be read, as while another program locks it, is tried
    /// again at the next check.
    fn load_into(&mut self, dictionary: &mut Dictionary, kind: DictionaryFile) -> bool {
        let path = self.path.display();
        let modified = fs::metadata(&self.path).and_then(|file| file.modified());
        let result = dictionary.load(kind, &self.path);
        match &result {
            Ok(()) => log::info(format_args!("Loaded {path}")),
            Err(error) => log::warn(format_args!("Failed to load {path}: {error}")),
        }
        self.loaded = modified.ok().filter(|_| result.is_ok());
        result.is_ok()
    }
}

#[derive(Debug)]
pub struct UserFiles {
    phrases: WatchedFile,
    excluded: WatchedFile,
    replacements: WatchedFile,
}

impl UserFiles {
    /// Creates what is missing. None if there is no directory to keep them in.
    pub fn open(directory: &Path) -> Option<Self> {
        if !directory.exists()
            && let Err(error) = fs::create_dir(directory)
        {
            let directory = directory.display();
            log::warn(format_args!("Failed to create {directory}: {error}"));
            return None;
        }
        let watch = |name| WatchedFile::new(directory.join(name));
        let files = Self {
            phrases: watch(PHRASES_FILE),
            excluded: watch(EXCLUDED_FILE),
            replacements: watch(REPLACEMENTS_FILE),
        };
        create_if_missing(&files.phrases.path, PHRASES_HEADER);
        create_if_missing(&files.excluded.path, EXCLUDED_HEADER);
        Some(files)
    }

    /// A deleted file keeps its phrases until the next load, but replacement
    /// stops as soon as its file is gone.
    pub fn reload_changed(&mut self, dictionary: &mut Dictionary) {
        if self.phrases.has_changed() || self.excluded.has_changed() {
            self.load_phrases(dictionary);
        }
        self.reload_replacements(dictionary);
    }

    pub fn add_phrase(&mut self, dictionary: &mut Dictionary, reading: &str, phrase: &str) {
        let line = format!("{phrase} {reading}");
        if move_line(&line, &self.excluded.path, &self.phrases.path) {
            self.load_phrases(dictionary);
        }
    }

    pub fn exclude_phrase(&mut self, dictionary: &mut Dictionary, reading: &str, phrase: &str) {
        let line = format!("{phrase} {reading}");
        if move_line(&line, &self.phrases.path, &self.excluded.path) {
            self.load_phrases(dictionary);
        }
    }

    fn load_phrases(&mut self, dictionary: &mut Dictionary) {
        self.phrases
            .load_into(dictionary, DictionaryFile::UserPhrases);
        self.excluded
            .load_into(dictionary, DictionaryFile::ExcludedPhrases);
    }

    fn reload_replacements(&mut self, dictionary: &mut Dictionary) {
        let file = &mut self.replacements;
        if !file.path.exists() {
            if dictionary.replacement_enabled {
                dictionary.replacement_enabled = false;
                file.loaded = None;
                log::info(format_args!("Phrase replacement disabled"));
            }
        } else if file.has_changed() {
            let loaded = file.load_into(dictionary, DictionaryFile::Replacements);
            dictionary.replacement_enabled |= loaded;
        }
    }
}

fn create_if_missing(path: &Path, header: &str) {
    if path.exists() {
        return;
    }
    if let Err(error) = fs::write(path, format!("{header}{LINE_END}")) {
        let path = path.display();
        log::warn(format_args!("Failed to create {path}: {error}"));
    }
}

/// Returns false, having changed nothing, if the target does not exist. The
/// phrase itself is not logged, as it is personal.
fn move_line(line: &str, source: &Path, target: &Path) -> bool {
    if !target.exists() {
        let target = target.display();
        log::info(format_args!("Not writing {target}: it does not exist"));
        return false;
    }
    if let Err(error) = phrase_file::remove_line(source, line)
        && error.kind() != io::ErrorKind::NotFound
    {
        let source = source.display();
        log::warn(format_args!("Failed to edit {source}: {error}"));
    }
    if let Err(error) = phrase_file::add_line(target, line) {
        let target = target.display();
        log::warn(format_args!("Failed to edit {target}: {error}"));
    }
    true
}

#[cfg(test)]
#[path = "user_files_tests.rs"]
mod tests;
