//! The words offered for a reading: the shipped dictionary combined with the
//! user's phrases, exclusions and replacements.

use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt;

use crate::associated_phrases::{self, Phrase};
use crate::icu::Timestamp;
use crate::macros::{self, Macro};
use crate::table::{Source, Table};
use crate::user_phrases::{Phrases, Replacements};

/// The score of dictionary entries that stand for a macro.
const MACRO_SCORE: f64 = -8.0;
/// User phrases score higher than the dictionary, whose scores are log
/// probabilities.
const USER_SCORE: f64 = 0.0;

#[derive(Debug, PartialEq)]
pub struct Unigram {
    pub value: String,
    pub score: f64,
    /// The value as stored, before any conversion. Empty for literal readings
    /// and for user phrases whose score was lowered.
    pub raw: String,
}

/// The data that can be loaded into a `Dictionary`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum Data {
    Model,
    AssociatedPhrases,
    UserPhrases,
    ExcludedPhrases,
    Replacements,
}

type Converter = Box<dyn Fn(&str) -> String>;

#[derive(Default)]
pub struct Dictionary {
    model: Option<Table>,
    associated: Option<Table>,
    user: Phrases,
    excluded: Phrases,
    replacements: Replacements,
    pub replacement_enabled: bool,
    pub converter_enabled: bool,
    pub converter: Option<Converter>,
}

impl fmt::Debug for Dictionary {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Dictionary").finish_non_exhaustive()
    }
}

impl Dictionary {
    /// Replaces one kind of data. It is empty afterwards if the source cannot be
    /// read.
    pub fn load(&mut self, data: Data, source: Source) {
        let table = || Table::open(source).ok();
        let text = || source.read().unwrap_or_default();
        match data {
            Data::Model => self.model = table(),
            Data::AssociatedPhrases => self.associated = table(),
            Data::UserPhrases => self.user = Phrases::parse(&text()),
            Data::ExcludedPhrases => self.excluded = Phrases::parse(&text()),
            Data::Replacements => self.replacements = Replacements::parse(&text()),
        }
    }

    pub fn is_model_loaded(&self) -> bool {
        self.model.is_some()
    }

    /// `clock` tells the moment that macros are expanded for.
    pub fn unigrams(&self, reading: &str, clock: impl Fn() -> Timestamp) -> Vec<Unigram> {
        if is_literal(reading) {
            return vec![Unigram {
                value: reading.to_owned(),
                score: 0.0,
                raw: String::new(),
            }];
        }

        let excluded = self.excluded.values(reading);
        let user = self.user.values(reading).iter();
        let user = user.map(|value| (true, Cow::Borrowed(&**value), USER_SCORE));
        let model = self.model_rows(reading).map(parse_row);
        let model = model.map(|(value, score)| (false, value, score));

        let mut unigrams = Vec::new();
        let mut user_count = 0;
        let mut seen = HashSet::new();
        for (from_user, raw, score) in user.chain(model) {
            if excluded.iter().any(|value| **value == *raw) {
                continue;
            }
            let Some(value) = self.shown_value(&raw, score, &clock) else {
                continue;
            };
            if seen.insert(value.clone()) {
                user_count += usize::from(from_user);
                unigrams.push(Unigram {
                    value,
                    score,
                    raw: raw.into_owned(),
                });
            }
        }

        // A user phrase of a single syllable must not outweigh every longer
        // phrase containing that syllable, so it only ranks just above the
        // other words for it. Syllables are joined with '-'.
        let (user, others) = unigrams.split_at_mut(user_count);
        if !reading.contains('-') && !others.is_empty() {
            let top = others.iter().map(|u| u.score).fold(f64::MIN, f64::max);
            for unigram in user {
                unigram.score = top + 0.000_000_001;
                unigram.raw.clear();
            }
        }
        unigrams
    }

    /// May be true although `unigrams` is empty, when the only entries are
    /// unknown macros and nothing is excluded.
    pub fn has_unigrams(&self, reading: &str, clock: impl Fn() -> Timestamp) -> bool {
        if is_literal(reading) {
            true
        } else if self.excluded.values(reading).is_empty() {
            !self.user.values(reading).is_empty() || self.model_rows(reading).next().is_some()
        } else {
            !self.unigrams(reading, clock).is_empty()
        }
    }

    /// See `associated_phrases::find`.
    pub fn associated_phrases(&self, value: &str, readings: &[&str]) -> Vec<Phrase> {
        self.associated.as_ref().map_or_else(Vec::new, |table| {
            associated_phrases::find(table, value, readings)
        })
    }

    fn model_rows(&self, reading: &str) -> impl Iterator<Item = &[u8]> {
        let prefix = [reading.as_bytes(), b" "].concat();
        let rows = self.model.as_ref().map(|table| table.rows(prefix));
        rows.into_iter().flatten()
    }

    /// Applies the conversions. Returns `None` for a macro that this version
    /// does not know.
    fn shown_value(&self, raw: &str, score: f64, clock: &impl Fn() -> Timestamp) -> Option<String> {
        let replaced = self
            .replacements
            .get(raw)
            .filter(|_| self.replacement_enabled)
            .unwrap_or(raw);
        let mut value = match Macro::parse(replaced) {
            Some(parsed) => parsed.expand(clock()),
            None => replaced.to_owned(),
        };

        if score == MACRO_SCORE
            && value.len() > macros::PREFIX.len()
            && value.starts_with(macros::PREFIX)
        {
            return None;
        }

        if let Some(convert) = self.converter.as_ref().filter(|_| self.converter_enabled) {
            value = convert(&value);
        }
        Some(value)
    }
}

/// A space or a digit stands for itself.
fn is_literal(reading: &str) -> bool {
    matches!(reading.as_bytes(), [b' ' | b'0'..=b'9'])
}

/// Parses a `reading value score` row of the dictionary.
fn parse_row(row: &[u8]) -> (Cow<'_, str>, f64) {
    let mut columns = row.splitn(3, |&b| b == b' ').skip(1);
    let value = String::from_utf8_lossy(columns.next().unwrap_or_default());
    let score = columns.next().and_then(parse_score).unwrap_or(0.0);
    (value, score)
}

pub(crate) fn parse_score(text: &[u8]) -> Option<f64> {
    let text = std::str::from_utf8(text).ok()?;
    text.split_ascii_whitespace().next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = "\
# format org.openvanilla.mcbopomofo.sorted
m MACRO@THIS_YEAR_ROC -8
m MACRO@UNKNOWN -8
m MACRO@ -8
n MACRO@UNKNOWN -8
s 甲 -3.5
s 乙 -2.5
s-s 丙 -4
";

    /// 15 June 2026.
    fn now() -> Timestamp {
        Timestamp::from_millis(1_781_523_000_000.0)
    }

    fn dictionary(user: &str) -> Dictionary {
        let mut dictionary = Dictionary::default();
        dictionary.load(Data::Model, Source::Memory(MODEL.as_bytes()));
        dictionary.load(Data::UserPhrases, Source::Memory(user.as_bytes()));
        dictionary
    }

    fn unigrams(dictionary: &Dictionary, reading: &str) -> Vec<(String, f64, String)> {
        dictionary
            .unigrams(reading, now)
            .into_iter()
            .map(|u| (u.value, u.score, u.raw))
            .collect()
    }

    fn unigram(value: &str, score: f64, raw: &str) -> (String, f64, String) {
        (value.to_owned(), score, raw.to_owned())
    }

    #[test]
    fn macros_are_expanded_or_hidden() {
        let dictionary = dictionary("");
        assert_eq!(
            unigrams(&dictionary, "m"),
            [
                unigram("民國115年", -8.0, "MACRO@THIS_YEAR_ROC"),
                unigram("MACRO@", -8.0, "MACRO@"),
            ]
        );
        assert_eq!(dictionary.unigrams("n", now), [] as [Unigram; 0]);
        assert!(dictionary.has_unigrams("n", now));
    }

    #[test]
    fn only_single_syllable_user_phrases_are_lowered() {
        let dictionary = dictionary("丁 s\n丁 s-s\n戊 x\n");
        assert_eq!(
            unigrams(&dictionary, "s"),
            [
                unigram("丁", -2.5 + 0.000_000_001, ""),
                unigram("甲", -3.5, "甲"),
                unigram("乙", -2.5, "乙"),
            ]
        );
        assert_eq!(unigrams(&dictionary, "s-s")[0], unigram("丁", 0.0, "丁"));
        assert_eq!(unigrams(&dictionary, "x"), [unigram("戊", 0.0, "戊")]);
    }

    #[test]
    fn conversions_apply_in_order_and_remove_duplicates() {
        let mut dictionary = dictionary("甲 s\n");
        dictionary.load(Data::Replacements, Source::Memory("甲 乙".as_bytes()));
        dictionary.load(Data::ExcludedPhrases, Source::Memory("丙 s-s".as_bytes()));
        dictionary.converter = Some(Box::new(|value| format!("{value}!")));
        // The user phrase and the same word in the dictionary.
        assert_eq!(unigrams(&dictionary, "s").len(), 2);

        dictionary.replacement_enabled = true;
        dictionary.converter_enabled = true;
        // Every word is now the same, so there is nothing to rank below.
        assert_eq!(unigrams(&dictionary, "s"), [unigram("乙!", 0.0, "甲")]);
        // Its only word is excluded.
        assert!(!dictionary.has_unigrams("s-s", now));
        assert_eq!(unigrams(&dictionary, "7"), [unigram("7", 0.0, "")]);
        assert_eq!(unigrams(&dictionary, " "), [unigram(" ", 0.0, "")]);
        assert!(!dictionary.has_unigrams("77", now));
    }
}
