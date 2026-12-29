//! The files that the user edits, with columns separated by spaces or tabs and
//! `#` starting a comment line. Lines with a single column are ignored.

use std::collections::HashMap;

const BLANKS: [char; 2] = [' ', '\t'];

/// A NUL anywhere but at the very end rejects the whole text.
fn content_lines(text: &str) -> impl Iterator<Item = &str> {
    let text = text.strip_suffix('\0').unwrap_or(text);
    let text = if text.contains('\0') { "" } else { text };
    text.split(['\r', '\n'])
        .map(|line| line.trim_start_matches(BLANKS))
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

#[derive(Debug, Default)]
pub struct PhrasesByReading(HashMap<Box<str>, Vec<Box<str>>>);

impl PhrasesByReading {
    pub fn parse(file_content: &[u8]) -> Self {
        let text = String::from_utf8_lossy(file_content);
        let mut phrases = Self::default();
        for line in content_lines(&text) {
            // The reading is the last column, so a value may contain blanks.
            let line = line.trim_end_matches(BLANKS);
            if let Some((value, reading)) = line.rsplit_once(BLANKS) {
                let value = value.trim_end_matches(BLANKS);
                let values = phrases.0.entry(reading.into()).or_default();
                values.push(value.into());
            }
        }
        phrases
    }

    pub fn values(&self, reading: &str) -> &[Box<str>] {
        self.0.get(reading).map_or(&[], Vec::as_slice)
    }
}

#[derive(Debug, Default)]
pub struct Replacements(HashMap<Box<str>, Box<str>>);

impl Replacements {
    pub fn parse(file_content: &[u8]) -> Self {
        let text = String::from_utf8_lossy(file_content);
        let mut replacements = Self::default();
        for line in content_lines(&text) {
            let Some((value, after_value)) = line.split_once(BLANKS) else {
                continue;
            };
            let replacement = after_value.trim_matches(BLANKS);
            if !replacement.is_empty() {
                let entry = replacements.0.entry(value.into());
                entry.or_insert_with(|| replacement.into());
            }
        }
        replacements
    }

    pub fn get(&self, value: &str) -> Option<&str> {
        self.0.get(value).map(|replacement| &**replacement)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phrase_line_ends_with_its_reading() {
        for (text, reading, expected) in [
            (
                "value1 reading1\nvalue2 \nvalue3 reading2",
                "reading1",
                &["value1"][..],
            ),
            ("value1 reading1\nvalue2 \nvalue3 reading2", "value2", &[]),
            ("v a l u e 1 reading1\n", "reading1", &["v a l u e 1"]),
            (
                "many words in value    key   \nanother value key",
                "key",
                &["many words in value", "another value"],
            ),
            (
                "value1\tkey\r\nvalue2 \t key\n",
                "key",
                &["value1", "value2"],
            ),
            ("value1 \t 2   key\n", "key", &["value1 \t 2"]),
            ("  # value key\n", "key", &[]),
            (
                "value1 \t key1  # comment",
                "comment",
                &["value1 \t key1  #"],
            ),
            ("key\n\n   key      \n", "key", &[]),
            ("\u{feff}a key", "key", &["\u{feff}a"]),
            ("a key\0", "key", &["a"]),
            ("a key\n\0b key\n", "key", &[]),
            ("", "key", &[]),
        ] {
            let phrases = PhrasesByReading::parse(text.as_bytes());
            let values: Vec<&str> = phrases
                .values(reading)
                .iter()
                .map(|value| &**value)
                .collect();
            assert_eq!(values, expected, "{text:?}");
        }
    }

    #[test]
    fn the_first_replacement_of_a_value_wins() {
        for (text, value, expected) in [
            ("key value\nkey2\nkey3 value3", "key", Some("value")),
            ("key value\nkey2\nkey3 value3", "key2", None),
            ("key value\nkey2\nkey3 value3", "key3", Some("value3")),
            ("some_key  some_value \t \n", "some_key", Some("some_value")),
            ("k a value  # kept \n", "k", Some("a value  # kept")),
            ("k first\nk second\n", "k", Some("first")),
            ("k v", "k", Some("v")),
            ("k v ", "k", Some("v")),
            ("k v \t\n", "k", Some("v")),
            ("k 列 ", "k", Some("列")),
            ("smile 😊", "smile", Some("😊")),
            ("k      ", "k", None),
            ("k v\n\0", "k", Some("v")),
            ("k v\nx\0 y", "k", None),
        ] {
            let replacements = Replacements::parse(text.as_bytes());
            assert_eq!(replacements.get(value), expected, "{text:?}");
        }
    }
}
