//! The words offered for a reading: the shipped dictionary combined with the
//! user's phrases, exclusions and replacements.

use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt;

use crate::associated_phrases::{self, Phrase};
use crate::icu::Timestamp;
use crate::macros::{self, Macro};
use crate::phrase_table::{PhraseTable, TextSource, parse_score};
use crate::user_phrases::{PhrasesByReading, Replacements};

const MACRO_ENTRY_SCORE: f64 = -8.0;
/// Dictionary scores are log probabilities, so zero outranks them all.
const USER_PHRASE_SCORE: f64 = 0.0;
const SCORE_MARGIN: f64 = 0.000_000_001;

#[derive(Debug, PartialEq)]
pub struct Unigram {
    pub value: String,
    pub score: f64,
    /// The value before any conversion. Empty for literal readings and for user
    /// phrases whose score was lowered.
    pub raw_value: String,
}

/// The dictionary as it reads at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Words<'a> {
    pub dictionary: &'a Dictionary,
    pub now: Timestamp,
}

impl Words<'_> {
    pub fn unigrams(self, reading: &str) -> Vec<Unigram> {
        self.dictionary.unigrams(reading, self.now)
    }

    pub fn knows(self, reading: &str) -> bool {
        self.dictionary.has_unigrams(reading, self.now)
    }

    /// The word with the highest score, the first of equals.
    pub fn best(self, reading: &str) -> Option<Unigram> {
        let unigrams = self.unigrams(reading).into_iter();
        unigrams.reduce(|best, unigram| {
            if unigram.score > best.score {
                unigram
            } else {
                best
            }
        })
    }
}

struct StoredUnigram<'a> {
    value: Cow<'a, str>,
    score: f64,
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[allow(dead_code, reason = "C++ names the variants")]
pub enum DictionaryFile {
    Model,
    AssociatedPhrases,
    UserPhrases,
    ExcludedPhrases,
    Replacements,
}

type Converter = Box<dyn Fn(&str) -> String>;

#[derive(Default)]
pub struct Dictionary {
    model: Option<PhraseTable>,
    associated_phrases: Option<PhraseTable>,
    user_phrases: PhrasesByReading,
    excluded_phrases: PhrasesByReading,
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
    pub fn load(&mut self, file: DictionaryFile, source: TextSource) {
        let open_table = || PhraseTable::open(source).ok();
        let read_text = || source.read().unwrap_or_default();
        match file {
            DictionaryFile::Model => self.model = open_table(),
            DictionaryFile::AssociatedPhrases => self.associated_phrases = open_table(),
            DictionaryFile::UserPhrases => {
                self.user_phrases = PhrasesByReading::parse(&read_text());
            }
            DictionaryFile::ExcludedPhrases => {
                self.excluded_phrases = PhrasesByReading::parse(&read_text());
            }
            DictionaryFile::Replacements => self.replacements = Replacements::parse(&read_text()),
        }
    }

    pub fn is_model_loaded(&self) -> bool {
        self.model.is_some()
    }

    pub fn unigrams(&self, reading: &str, now: Timestamp) -> Vec<Unigram> {
        if is_literal(reading) {
            return vec![literal_unigram(reading)];
        }

        let excluded = self.excluded_phrases.values(reading);
        let mut offered_values = HashSet::new();
        let mut offer = |stored: StoredUnigram| {
            if excluded.iter().any(|value| **value == *stored.value) {
                return None;
            }
            let unigram = self.converted(stored, now)?;
            let is_new = offered_values.insert(unigram.value.clone());
            is_new.then_some(unigram)
        };
        let user_unigrams = self.stored_user_unigrams(reading).filter_map(&mut offer);
        let mut unigrams: Vec<Unigram> = user_unigrams.collect();
        let user_count = unigrams.len();
        let model_unigrams = self.model_rows(reading).map(parse_model_row);
        unigrams.extend(model_unigrams.filter_map(&mut offer));

        let is_single_syllable = !reading.contains('-');
        if is_single_syllable {
            let (user, model) = unigrams.split_at_mut(user_count);
            rank_just_above(user, model);
        }
        unigrams
    }

    /// May be true although `unigrams` is empty, when the only entries are
    /// unknown macros and nothing is excluded.
    pub fn has_unigrams(&self, reading: &str, now: Timestamp) -> bool {
        if is_literal(reading) {
            true
        } else if self.excluded_phrases.values(reading).is_empty() {
            !self.user_phrases.values(reading).is_empty()
                || self.model_rows(reading).next().is_some()
        } else {
            !self.unigrams(reading, now).is_empty()
        }
    }

    pub fn associated_phrases(&self, value: &str, readings: &[&str]) -> Vec<Phrase> {
        self.associated_phrases
            .as_ref()
            .map_or_else(Vec::new, |table| {
                associated_phrases::phrases_starting_with(table, value, readings)
            })
    }

    fn stored_user_unigrams<'a>(
        &'a self,
        reading: &str,
    ) -> impl Iterator<Item = StoredUnigram<'a>> {
        let values = self.user_phrases.values(reading).iter();
        values.map(|value| StoredUnigram {
            value: Cow::Borrowed(&**value),
            score: USER_PHRASE_SCORE,
        })
    }

    fn model_rows(&self, reading: &str) -> impl Iterator<Item = &[u8]> {
        let prefix = [reading.as_bytes(), b" "].concat();
        let rows = self
            .model
            .as_ref()
            .map(|table| table.rows_with_prefix(prefix));
        rows.into_iter().flatten()
    }

    fn converted(&self, stored: StoredUnigram, now: Timestamp) -> Option<Unigram> {
        let value = expand_macro(self.replacement_for(&stored.value), now);
        if stored.score == MACRO_ENTRY_SCORE && is_named_macro(&value) {
            return None;
        }
        let value = match &self.converter {
            Some(convert) if self.converter_enabled => convert(&value),
            _ => value,
        };
        Some(Unigram {
            value,
            score: stored.score,
            raw_value: stored.value.into_owned(),
        })
    }

    fn replacement_for<'a>(&'a self, value: &'a str) -> &'a str {
        let replacement = self.replacements.get(value);
        replacement
            .filter(|_| self.replacement_enabled)
            .unwrap_or(value)
    }
}

fn expand_macro(value: &str, now: Timestamp) -> String {
    match Macro::parse(value) {
        Some(parsed) => parsed.expand(now),
        None => value.to_owned(),
    }
}

fn is_named_macro(value: &str) -> bool {
    value
        .strip_prefix(macros::PREFIX)
        .is_some_and(|name| !name.is_empty())
}

/// A space or a digit stands for itself.
fn is_literal(reading: &str) -> bool {
    matches!(reading.as_bytes(), [b' ' | b'0'..=b'9'])
}

fn literal_unigram(reading: &str) -> Unigram {
    Unigram {
        value: reading.to_owned(),
        score: 0.0,
        raw_value: String::new(),
    }
}

/// A user phrase of one syllable must not outweigh every longer phrase that
/// contains the syllable, so it only ranks just above the other words for it.
fn rank_just_above(user_unigrams: &mut [Unigram], model_unigrams: &[Unigram]) {
    if model_unigrams.is_empty() {
        return;
    }
    let scores = model_unigrams.iter().map(|unigram| unigram.score);
    let top_score = scores.fold(f64::MIN, f64::max);
    for unigram in user_unigrams {
        unigram.score = top_score + SCORE_MARGIN;
        unigram.raw_value.clear();
    }
}

fn parse_model_row(row: &[u8]) -> StoredUnigram<'_> {
    let mut columns = row.splitn(3, |&b| b == b' ').skip(1);
    let value = String::from_utf8_lossy(columns.next().unwrap_or_default());
    let score = columns.next().and_then(parse_score).unwrap_or(0.0);
    StoredUnigram { value, score }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{JUNE_2026, dictionary_from};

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

    fn dictionary(user: &str) -> Dictionary {
        dictionary_from(&[
            (DictionaryFile::Model, MODEL),
            (DictionaryFile::UserPhrases, user),
        ])
    }

    fn unigrams(dictionary: &Dictionary, reading: &str) -> Vec<(String, f64, String)> {
        dictionary
            .unigrams(reading, JUNE_2026)
            .into_iter()
            .map(|unigram| (unigram.value, unigram.score, unigram.raw_value))
            .collect()
    }

    fn unigram(value: &str, score: f64, raw: &str) -> (String, f64, String) {
        (value.to_owned(), score, raw.to_owned())
    }

    #[test]
    fn known_macros_are_expanded_and_unknown_ones_hidden() {
        let dictionary = dictionary("");
        assert_eq!(
            unigrams(&dictionary, "m"),
            [
                unigram("民國115年", -8.0, "MACRO@THIS_YEAR_ROC"),
                unigram("MACRO@", -8.0, "MACRO@"),
            ]
        );
        assert_eq!(dictionary.unigrams("n", JUNE_2026), [] as [Unigram; 0]);
        assert!(dictionary.has_unigrams("n", JUNE_2026));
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
        dictionary.load(
            DictionaryFile::Replacements,
            TextSource::Memory("甲 乙".as_bytes()),
        );
        dictionary.load(
            DictionaryFile::ExcludedPhrases,
            TextSource::Memory("丙 s-s".as_bytes()),
        );
        dictionary.converter = Some(Box::new(|value| format!("{value}!")));
        assert_eq!(unigrams(&dictionary, "s").len(), 2);

        dictionary.replacement_enabled = true;
        dictionary.converter_enabled = true;
        // Every word is now the same, so there is nothing to rank below.
        assert_eq!(unigrams(&dictionary, "s"), [unigram("乙!", 0.0, "甲")]);
        assert!(!dictionary.has_unigrams("s-s", JUNE_2026));
        assert_eq!(unigrams(&dictionary, "7"), [unigram("7", 0.0, "")]);
        assert_eq!(unigrams(&dictionary, " "), [unigram(" ", 0.0, "")]);
        assert!(!dictionary.has_unigrams("77", JUNE_2026));
    }

    /// A prefix, its readings, how many phrases begin with it, and the best.
    type Ranking<'a> = (&'a str, &'a [&'a str], usize, &'a [(&'a str, &'a str)]);

    #[test]
    fn associated_phrases_need_their_file() {
        assert_eq!(Dictionary::default().associated_phrases("", &[]), []);

        let text = "# format org.openvanilla.mcbopomofo.sorted\n\
名-ㄇㄧㄥˊ-下-ㄒㄧㄚˋ -5.7106\n\
名-ㄇㄧㄥˊ-不-ㄅㄨˊ-見-ㄐㄧㄢˋ-經-ㄐㄧㄥ-傳-ㄓㄨㄢˋ -5.9904\n";
        let dictionary = dictionary_from(&[(DictionaryFile::AssociatedPhrases, text)]);
        let phrases = dictionary.associated_phrases("名", &["ㄇㄧㄥˊ"]);
        assert_eq!(phrases[0].value, "名下");
        assert_eq!(phrases[0].readings, ["ㄇㄧㄥˊ", "ㄒㄧㄚˋ"]);
        assert_eq!(dictionary.associated_phrases("銘", &["ㄇㄧㄥˊ"]), []);
    }

    #[test]
    fn associated_phrases_of_the_data_are_ranked_by_score() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../data/associated-phrases-v2.txt"
        );
        let mut dictionary = Dictionary::default();
        dictionary.load(
            DictionaryFile::AssociatedPhrases,
            TextSource::File(path.as_ref()),
        );
        let cases: [Ranking; 3] = [
            (
                "麻",
                &[],
                60,
                &[
                    ("麻煩", "ㄇㄚˊ-ㄈㄢˊ"),
                    ("麻省理工學院", "ㄇㄚˊ-ㄕㄥˇ-ㄌㄧˇ-ㄍㄨㄥ-ㄒㄩㄝˊ-ㄩㄢˋ"),
                    ("麻省理工", "ㄇㄚˊ-ㄕㄥˇ-ㄌㄧˇ-ㄍㄨㄥ"),
                ],
            ),
            (
                "中",
                &["ㄓㄨㄥˋ"],
                29,
                &[
                    ("中毒", "ㄓㄨㄥˋ-ㄉㄨˊ"),
                    ("中風", "ㄓㄨㄥˋ-ㄈㄥ"),
                    ("中規中矩", "ㄓㄨㄥˋ-ㄍㄨㄟ-ㄓㄨㄥˋ-ㄐㄩˇ"),
                ],
            ),
            (
                "中國",
                &["ㄓㄨㄥ", "ㄍㄨㄛˊ"],
                6,
                &[
                    ("中國大陸", "ㄓㄨㄥ-ㄍㄨㄛˊ-ㄉㄚˋ-ㄌㄨˋ"),
                    ("中國人", "ㄓㄨㄥ-ㄍㄨㄛˊ-ㄖㄣˊ"),
                ],
            ),
        ];
        for (prefix, readings, count, first) in cases {
            let phrases = dictionary.associated_phrases(prefix, readings);
            assert_eq!(phrases.len(), count, "{prefix}");
            for (phrase, (value, reading)) in phrases.iter().zip(first) {
                assert_eq!(phrase.value, *value, "{prefix}");
                assert_eq!(phrase.readings.join("-"), *reading, "{prefix}");
            }
        }
    }
}
