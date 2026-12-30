//! The user's files as the dictionary sees them.

use std::time::Duration;

use super::*;
use crate::language_data::LanguageData;
use crate::session::Effect;
use crate::test_support::{JUNE_2026, TemporaryDirectory, sorted_table_text};

const MODEL: &str = "s 甲 -3.5\ns-s 丙 -4\n";

struct User {
    _data: TemporaryDirectory,
    directory: TemporaryDirectory,
    words: LanguageData,
}

impl User {
    fn new() -> Self {
        Self::with_files(&[])
    }

    fn with_files(files: &[(&str, &str)]) -> Self {
        let data = data_directory();
        let directory = TemporaryDirectory::new();
        for (name, content) in files {
            directory.write(name, content);
        }
        let words = LanguageData::open(data.path(), Some(directory.path()));
        Self {
            _data: data,
            directory,
            words,
        }
    }

    fn values(&self, reading: &str) -> Vec<String> {
        values(&self.words, reading)
    }

    fn add(&mut self, reading: &str, phrase: &str) {
        add(&mut self.words, reading, phrase);
    }

    fn exclude(&mut self, reading: &str, phrase: &str) {
        exclude(&mut self.words, reading, phrase);
    }

    fn reload(&mut self) {
        self.words.reload_changed_user_files();
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap()
    }

    /// Writes as another program would, at a time the test chooses.
    fn write_at(&self, name: &str, content: &str, seconds: u64) {
        let path = self.directory.write(name, content);
        let file = fs::OpenOptions::new().write(true).open(path).unwrap();
        let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
        file.set_modified(modified).unwrap();
    }

    fn delete(&self, name: &str) {
        fs::remove_file(self.path(name)).unwrap();
    }
}

fn data_directory() -> TemporaryDirectory {
    let data = TemporaryDirectory::new();
    data.write("data.txt", &sorted_table_text(MODEL));
    data
}

fn values(words: &LanguageData, reading: &str) -> Vec<String> {
    let unigrams = words
        .sources(JUNE_2026)
        .dictionary
        .unigrams(reading, JUNE_2026);
    unigrams.into_iter().map(|unigram| unigram.value).collect()
}

fn add(words: &mut LanguageData, reading: &str, phrase: &str) {
    let (reading, phrase) = (reading.to_owned(), phrase.to_owned());
    words.carry_out_phrase_edits(&[Effect::AddUserPhrase { reading, phrase }]);
}

fn exclude(words: &mut LanguageData, reading: &str, phrase: &str) {
    let (reading, phrase) = (reading.to_owned(), phrase.to_owned());
    words.carry_out_phrase_edits(&[Effect::ExcludeUserPhrase { reading, phrase }]);
}

fn lines(lines: &[&str]) -> String {
    lines.join(LINE_END) + LINE_END
}

#[test]
fn missing_files_are_created_with_their_headers() {
    let user = User::new();

    assert_eq!(user.read("user.txt"), lines(&["# McBopomofo User Phrases"]));
    assert_eq!(
        user.read("exclude.txt"),
        lines(&["# McBopomofo Excluded Phrases"])
    );
    assert!(!user.path("phrases-replacement.txt").exists());
}

#[test]
fn existing_files_are_loaded_as_they_are() {
    let user = User::with_files(&[("user.txt", "乙 s"), ("exclude.txt", "甲 s")]);

    assert_eq!(user.read("user.txt"), "乙 s");
    assert_eq!(user.read("exclude.txt"), "甲 s");
    assert_eq!(user.values("s"), ["乙"]);
}

#[test]
fn an_edited_phrase_changes_files_and_words_at_once() {
    let mut user = User::new();
    let user_header = "# McBopomofo User Phrases";
    let excluded_header = "# McBopomofo Excluded Phrases";

    user.add("s", "乙");
    assert_eq!(user.values("s"), ["乙", "甲"]);
    assert_eq!(user.read("user.txt"), lines(&[user_header, "乙 s"]));

    user.exclude("s", "乙");
    assert_eq!(user.values("s"), ["甲"]);
    assert_eq!(user.read("user.txt"), lines(&[user_header]));
    assert_eq!(user.read("exclude.txt"), lines(&[excluded_header, "乙 s"]));

    user.add("s", "乙");
    assert_eq!(user.values("s"), ["乙", "甲"]);
    assert_eq!(user.read("user.txt"), lines(&[user_header, "乙 s"]));
    assert_eq!(user.read("exclude.txt"), lines(&[excluded_header]));
}

#[test]
fn a_phrase_listed_in_both_files_takes_effect_when_edited() {
    let both = [("user.txt", "乙 s\n"), ("exclude.txt", "乙 s\n")];

    let mut user = User::with_files(&both);
    assert_eq!(user.values("s"), ["甲"]);
    user.add("s", "乙");
    assert_eq!(user.values("s"), ["乙", "甲"]);
    assert_eq!(user.read("user.txt"), "乙 s\n");
    assert_eq!(user.read("exclude.txt"), "");

    let mut user = User::with_files(&both);
    user.exclude("s", "乙");
    assert_eq!(user.values("s"), ["甲"]);
    assert_eq!(user.read("user.txt"), "");
    assert_eq!(user.read("exclude.txt"), "乙 s\n");
}

#[test]
fn nothing_is_written_when_the_target_file_is_missing() {
    let mut user = User::with_files(&[("exclude.txt", "乙 s\n")]);
    user.delete("user.txt");
    user.add("s", "乙");
    assert!(!user.path("user.txt").exists());
    assert_eq!(user.read("exclude.txt"), "乙 s\n");

    let mut user = User::with_files(&[("user.txt", "乙 s\n")]);
    user.delete("exclude.txt");
    user.exclude("s", "乙");
    assert!(!user.path("exclude.txt").exists());
    assert_eq!(user.read("user.txt"), "乙 s\n");
    assert_eq!(user.values("s"), ["乙", "甲"]);
}

#[test]
fn a_phrase_is_added_although_the_other_file_is_missing() {
    let mut user = User::new();
    user.delete("exclude.txt");

    user.add("s", "乙");

    assert_eq!(user.values("s"), ["乙", "甲"]);
    assert!(!user.path("exclude.txt").exists());
}

#[test]
fn a_file_is_read_again_when_its_time_changes() {
    for (name, before, after) in [
        ("user.txt", ["甲"].as_slice(), ["乙", "甲"].as_slice()),
        ("exclude.txt", &["甲"], &[]),
    ] {
        let mut user = User::new();
        let line = if name == "user.txt" {
            "乙 s\n"
        } else {
            "甲 s\n"
        };
        user.write_at(name, "", 1_000);
        user.reload();

        user.write_at(name, line, 1_000);
        user.reload();
        assert_eq!(user.values("s"), before, "{name}");

        // An older time counts as a change too.
        user.write_at(name, line, 999);
        user.reload();
        assert_eq!(user.values("s"), after, "{name}");
    }
}

#[test]
fn a_deleted_file_keeps_its_phrases_until_the_next_load() {
    let mut user = User::new();
    user.write_at("user.txt", "乙 s\n", 1_000);
    user.write_at("exclude.txt", "甲 s\n", 1_000);
    user.reload();

    user.delete("user.txt");
    user.reload();
    assert_eq!(user.values("s"), ["乙"]);

    user.write_at("exclude.txt", "", 2_000);
    user.reload();
    assert_eq!(user.values("s"), ["甲"]);

    user.write_at("user.txt", "乙 s\n", 1_000);
    user.reload();
    assert_eq!(user.values("s"), ["乙", "甲"]);
}

#[test]
fn replacement_goes_off_and_on_with_its_file() {
    let mut user = User::new();
    assert_eq!(user.values("s"), ["甲"]);

    user.write_at("phrases-replacement.txt", "甲 丁\n", 1_000);
    user.reload();
    assert_eq!(user.values("s"), ["丁"]);

    user.write_at("phrases-replacement.txt", "甲 戊\n", 2_000);
    user.reload();
    assert_eq!(user.values("s"), ["戊"]);

    user.delete("phrases-replacement.txt");
    user.reload();
    assert_eq!(user.values("s"), ["甲"]);

    // Back as it was, with the time it had.
    user.write_at("phrases-replacement.txt", "甲 戊\n", 2_000);
    user.reload();
    assert_eq!(user.values("s"), ["戊"]);
}

#[test]
fn the_user_directory_may_have_any_name() {
    let data = data_directory();
    let parent = TemporaryDirectory::new();
    let directory = parent.path().join("使用者 é 𠮷 😀");
    let mut words = LanguageData::open(data.path(), Some(&directory));

    add(&mut words, "s", "乙");
    exclude(&mut words, "s", "甲");

    assert_eq!(values(&words, "s"), ["乙"]);
    assert!(directory.join("user.txt").exists());
}

#[test]
fn a_directory_that_cannot_be_created_keeps_no_user_files() {
    let parent = TemporaryDirectory::new();
    let directory = parent.path().join("missing").join("user");

    assert!(UserFiles::open(&directory).is_none());
    assert!(!parent.path().join("missing").exists());
}

#[test]
fn a_file_that_cannot_be_read_keeps_its_phrases_and_is_tried_again() {
    for (name, before, offered) in [
        ("user.txt", "乙 s\n", &["乙", "甲"][..]),
        ("exclude.txt", "甲 s\n", &[]),
        ("phrases-replacement.txt", "甲 乙\n", &["乙"]),
    ] {
        let mut user = User::new();
        user.write_at(name, before, 1);
        user.reload();
        assert_eq!(user.values("s"), offered, "{name}");

        // A directory in its place exists but cannot be read.
        user.delete(name);
        fs::create_dir(user.path(name)).unwrap();
        user.reload();
        assert_eq!(user.values("s"), offered, "{name}");

        fs::remove_dir(user.path(name)).unwrap();
        user.write_at(name, "", 1);
        user.reload();
        assert_eq!(user.values("s"), ["甲"], "{name}");
    }
}
