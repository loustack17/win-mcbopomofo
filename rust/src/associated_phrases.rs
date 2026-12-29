//! Phrases continuing what has been composed. Rows of the file alternate the
//! characters of a phrase and their readings, followed by a score:
//! `輸-ㄕㄨ-入-ㄖㄨˋ -4.2`.

use std::cmp::Ordering;
use std::collections::HashSet;

use crate::dictionary::parse_score;
use crate::table::Table;

#[derive(Debug, PartialEq, Eq)]
pub struct Phrase {
    pub value: String,
    pub readings: Vec<String>,
}

/// Returns the phrases beginning with `value`, the best first. `readings` holds
/// one reading per character of `value`, or nothing to accept any reading of a
/// single character.
pub fn find(table: &Table, value: &str, readings: &[&str]) -> Vec<Phrase> {
    let prefix = if value.is_empty() {
        return Vec::new();
    } else if readings.is_empty() {
        format!("{value}-")
    } else if value.chars().count() == readings.len() {
        let mut prefix = String::new();
        for (character, reading) in value.chars().zip(readings) {
            prefix.push(character);
            prefix.extend(["-", reading, "-"]);
        }
        prefix
    } else {
        return Vec::new();
    };

    let mut rows: Vec<(f64, &[u8])> = table.rows(prefix).map(|row| (score(row), row)).collect();
    // The sort is stable: equal scores keep the file order.
    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(Ordering::Equal));

    let mut seen = HashSet::new();
    rows.into_iter()
        .filter_map(|(_, row)| {
            let (value, readings) = split_row(row);
            seen.insert(value.clone()).then(|| Phrase {
                value: String::from_utf8_lossy(&value).into_owned(),
                readings: readings
                    .into_iter()
                    .map(|reading| String::from_utf8_lossy(reading).into_owned())
                    .collect(),
            })
        })
        .collect()
}

fn score(row: &[u8]) -> f64 {
    row.splitn(2, |&b| b == b' ')
        .nth(1)
        .and_then(parse_score)
        .unwrap_or(f64::MIN)
}

/// Splits the column before the score into the phrase and its readings. Each
/// part ends with '-' or the space; an unterminated one is dropped.
fn split_row(row: &[u8]) -> (Vec<u8>, Vec<&[u8]>) {
    let end = row
        .iter()
        .position(|&b| b == b' ')
        .map_or(row.len(), |i| i + 1);
    let mut parts = row[..end]
        .split_inclusive(|&b| b == b' ' || b == b'-')
        .filter_map(|part| part.strip_suffix(b"-").or_else(|| part.strip_suffix(b" ")));
    let mut value = Vec::new();
    let mut readings = Vec::new();
    while let Some(character) = parts.next() {
        value.extend_from_slice(character);
        readings.extend(parts.next());
    }
    (value, readings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::Source;

    #[test]
    fn ranks_and_deduplicates() {
        let text = "a-x-b-y -3\na-x-c-z -2\na-x-c-w -4\na-y-d-z -1\ne-x-f-y\n";
        let table = Table::open(Source::Memory(text.as_bytes())).unwrap();
        let found = |value, readings: &[&str]| -> Vec<(String, String)> {
            find(&table, value, readings)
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
