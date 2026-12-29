//! Phrases continuing what has been composed. A row alternates the characters of
//! a phrase and their readings, then has a score: `輸-ㄕㄨ-入-ㄖㄨˋ -4.2`.

use std::cmp::Ordering;
use std::collections::HashSet;

use crate::dictionary::parse_score;
use crate::phrase_table::PhraseTable;

#[derive(Debug, PartialEq, Eq)]
pub struct Phrase {
    pub value: String,
    pub readings: Vec<String>,
}

struct ScoredRow<'a> {
    score: f64,
    text: &'a [u8],
}

struct RowPhrase<'a> {
    value: Vec<u8>,
    readings: Vec<&'a [u8]>,
}

impl RowPhrase<'_> {
    fn decode(&self) -> Phrase {
        let decode_text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        Phrase {
            value: decode_text(&self.value),
            readings: self.readings.iter().copied().map(decode_text).collect(),
        }
    }
}

/// The best phrases come first. `readings` holds one reading per character of
/// `value`, or nothing to accept any reading of a single character.
pub fn phrases_starting_with(table: &PhraseTable, value: &str, readings: &[&str]) -> Vec<Phrase> {
    let Some(prefix) = row_prefix(value, readings) else {
        return Vec::new();
    };
    let mut offered_values = HashSet::new();
    rows_by_descending_score(table, &prefix)
        .into_iter()
        .filter_map(|row| {
            let phrase = split_row(row.text);
            offered_values
                .insert(phrase.value.clone())
                .then(|| phrase.decode())
        })
        .collect()
}

fn row_prefix(value: &str, readings: &[&str]) -> Option<String> {
    if value.is_empty() {
        None
    } else if readings.is_empty() {
        Some(format!("{value}-"))
    } else {
        (value.chars().count() == readings.len()).then(|| interleave(value, readings))
    }
}

fn interleave(value: &str, readings: &[&str]) -> String {
    let mut prefix = String::new();
    for (character, reading) in value.chars().zip(readings) {
        prefix.push(character);
        prefix.extend(["-", reading, "-"]);
    }
    prefix
}

fn rows_by_descending_score<'a>(table: &'a PhraseTable, prefix: &str) -> Vec<ScoredRow<'a>> {
    let mut rows: Vec<ScoredRow> = table
        .rows_with_prefix(prefix)
        .map(|text| ScoredRow {
            score: row_score(text),
            text,
        })
        .collect();
    // A stable sort keeps the file order of equal scores.
    rows.sort_by(|left, right| {
        right
            .score
            .partial_cmp(&left.score)
            .unwrap_or(Ordering::Equal)
    });
    rows
}

fn row_score(row: &[u8]) -> f64 {
    row.splitn(2, |&b| b == b' ')
        .nth(1)
        .and_then(parse_score)
        .unwrap_or(f64::MIN)
}

/// Each character and reading before the score ends with '-' or the space; an
/// unterminated one is dropped.
fn split_row(row: &[u8]) -> RowPhrase<'_> {
    let column_end = row
        .iter()
        .position(|&b| b == b' ')
        .map_or(row.len(), |space| space + 1);
    let mut fields = row[..column_end]
        .split_inclusive(|&b| b == b' ' || b == b'-')
        .filter_map(|field| {
            field
                .strip_suffix(b"-")
                .or_else(|| field.strip_suffix(b" "))
        });
    let mut value = Vec::new();
    let mut readings = Vec::new();
    while let Some(character) = fields.next() {
        value.extend_from_slice(character);
        readings.extend(fields.next());
    }
    RowPhrase { value, readings }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrase_table::TextSource;

    #[test]
    fn phrases_are_ranked_by_score_without_duplicates() {
        let text = "a-x-b-y -3\na-x-c-z -2\na-x-c-w -4\na-y-d-z -1\ne-x-f-y\n";
        let table = PhraseTable::open(TextSource::Memory(text.as_bytes())).unwrap();
        let found = |value, readings: &[&str]| -> Vec<(String, String)> {
            phrases_starting_with(&table, value, readings)
                .into_iter()
                .map(|phrase| (phrase.value, phrase.readings.join(" ")))
                .collect()
        };
        let pair = |value: &str, readings: &str| (value.to_owned(), readings.to_owned());
        assert_eq!(
            found("a", &[]),
            [pair("ad", "y z"), pair("ac", "x z"), pair("ab", "x y")]
        );
        assert_eq!(found("a", &["x"]), [pair("ac", "x z"), pair("ab", "x y")]);
        assert_eq!(found("ac", &["x", "z"]), []);
        // A row without a score ends in an unterminated reading.
        assert_eq!(found("e", &[]), [pair("ef", "x")]);
        for (value, readings) in [("", &[][..]), ("ab", &["x"]), ("a", &["x", "y"])] {
            assert_eq!(found(value, readings), [], "{value}");
        }
    }
}
