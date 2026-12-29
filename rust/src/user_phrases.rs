//! Parses the files that the user edits. Phrases and exclusions are lines of a
//! value followed by its reading; replacements are a value followed by what to
//! show instead. Columns are separated by spaces and tabs. Lines beginning with
//! `#` are comments, and lines with a single column are ignored.

use std::collections::HashMap;

const BLANKS: [char; 2] = [' ', '\t'];

/// The lines with content, without leading blanks. A NUL rejects the whole text,
/// except one at the very end.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    let text = text.strip_suffix('\0').unwrap_or(text);
    let text = if text.contains('\0') { "" } else { text };
    text.split(['\r', '\n'])
        .map(|line| line.trim_start_matches(BLANKS))
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// Values by reading, in file order. The reading is the last column, so that a
/// value may contain blanks.
#[derive(Debug, Default)]
pub struct Phrases(HashMap<Box<str>, Vec<Box<str>>>);

impl Phrases {
    pub fn parse(data: &[u8]) -> Self {
        let text = String::from_utf8_lossy(data);
        let mut phrases = Self::default();
        for line in lines(&text) {
            let line = line.trim_end_matches(BLANKS);
            if let Some((value, reading)) = line.rsplit_once(BLANKS) {
                let value = value.trim_end_matches(BLANKS);
                phrases
                    .0
                    .entry(reading.into())
                    .or_default()
                    .push(value.into());
            }
        }
        phrases
    }

    pub fn values(&self, reading: &str) -> &[Box<str>] {
        self.0.get(reading).map_or(&[], Vec::as_slice)
    }
}

/// The first replacement of each value. The replacement is the rest of the line.
#[derive(Debug, Default)]
pub struct Replacements(HashMap<Box<str>, Box<str>>);

impl Replacements {
    pub fn parse(data: &[u8]) -> Self {
        let text = String::from_utf8_lossy(data);
        let mut replacements = Self::default();
        for line in lines(&text) {
            let Some((value, rest)) = line.split_once(BLANKS) else {
                continue;
            };
            let rest = rest.trim_start_matches(BLANKS);
            let replacement = rest.trim_end_matches(BLANKS);
            if replacement.is_empty() {
                continue;
            }
            replacements
                .0
                .entry(value.into())
                .or_insert_with(|| replacement.into());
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
    fn phrase_lines() {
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
            // There are no comments after content.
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
            let phrases = Phrases::parse(text.as_bytes());
            let values: Vec<&str> = phrases.values(reading).iter().map(|v| &**v).collect();
            assert_eq!(values, expected, "{text:?}");
        }
    }

    #[test]
    fn replacement_lines() {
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
