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

    const SAMPLE: &str = "
# format org.openvanilla.mcbopomofo.sorted
一-ㄧ-一-ㄧ -4.3849
一-ㄧ-下-ㄒㄧㄚˋ -3.6225
一-ㄧ-九-ㄐㄧㄡˇ-九-ㄐㄧㄡˇ -4.1645
一-ㄧ-九-ㄐㄧㄡˇ-八-ㄅㄚ -4.4382
一-ㄧ-些-ㄒㄧㄝ -3.3862
一-ㄧ-件-ㄐㄧㄢˋ -4.4434
一-ㄧ-份-ㄈㄣˋ -4.5500
一-ㄧ-位-ㄨㄟˋ -4.1953
一-ㄧ-個-ㄍㄜ˙ -2.9779
一-ㄧ-個-ㄍㄜ˙-人-ㄖㄣˊ -4.2035
一-ㄧ-個-ㄍㄜ˙-月-ㄩㄝˋ -4.4501
不-ㄅㄨˋ-只-ㄓˇ -4.2502
不-ㄅㄨˋ-只-ㄓˇ-是-ㄕˋ -4.5019
不-ㄅㄨˋ-可-ㄎㄜˇ -3.6897
文-ㄨㄣˊ-書-ㄕㄨ-處-ㄔㄨˇ-理-ㄌㄧˇ -5.7488
文-ㄨㄣˊ-書-ㄕㄨ-處-ㄔㄨˋ-理-ㄌㄧˇ -5.7488
";

    fn sample_phrases(value: &str, readings: &[&str]) -> Vec<Phrase> {
        let text = SAMPLE.trim_start();
        let table = PhraseTable::open(TextSource::Memory(text.as_bytes())).unwrap();
        phrases_starting_with(&table, value, readings)
    }

    #[test]
    fn the_best_phrase_for_a_prefix_comes_first() {
        let best = &sample_phrases("一", &[])[0];
        assert_eq!(best.value, "一個");
        assert_eq!(best.readings, ["ㄧ", "ㄍㄜ˙"]);
        assert_eq!(sample_phrases("一", &["ㄧ"])[0].value, "一個");
        assert_eq!(sample_phrases("一個", &["ㄧ", "ㄍㄜ˙"])[0].value, "一個人");
        assert!(
            sample_phrases("一", &["ㄧ"])
                .iter()
                .all(|phrase| !phrase.value.contains("不-"))
        );
    }

    #[test]
    fn a_phrase_with_several_readings_is_offered_once() {
        let phrases = sample_phrases("文", &[]);
        assert_eq!(phrases.len(), 1);
        assert_eq!(phrases[0].value, "文書處理");
        assert_eq!(phrases[0].readings, ["ㄨㄣˊ", "ㄕㄨ", "ㄔㄨˇ", "ㄌㄧˇ"]);
    }

    #[test]
    fn nothing_continues_an_empty_unknown_or_mismatched_prefix() {
        assert_eq!(sample_phrases("", &[]), []);
        assert_eq!(sample_phrases("二", &[]), []);
        assert_eq!(sample_phrases("一個", &["ㄍㄜ˙"]), []);
        assert_eq!(sample_phrases("個", &["ㄧ", "ㄍㄜ˙"]), []);
    }
}
