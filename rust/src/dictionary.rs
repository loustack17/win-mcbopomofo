//! The words offered for a reading: the shipped dictionary combined with the
//! user's phrases, exclusions and replacements.

use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use crate::associated_phrases::{self, Phrase};
use crate::icu::Timestamp;
use crate::macros::{self, Macro};
use crate::phrase_table::{PhraseTable, parse_score};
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
pub enum DictionaryFile {
    Model,
    AssociatedPhrases,
    UserPhrases,
    ExcludedPhrases,
    Replacements,
}

pub type Converter = Box<dyn Fn(&str) -> String>;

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
    /// A table that cannot be opened is unloaded. A file of the user counts as
    /// empty when it is missing, and keeps what was loaded when it cannot be read.
    pub fn load(&mut self, file: DictionaryFile, path: &Path) -> io::Result<()> {
        match file {
            DictionaryFile::Model => {
                self.model = None;
                self.model = Some(PhraseTable::open(path)?);
            }
            DictionaryFile::AssociatedPhrases => {
                self.associated_phrases = None;
                self.associated_phrases = Some(PhraseTable::open(path)?);
            }
            DictionaryFile::UserPhrases => {
                self.user_phrases = PhrasesByReading::parse(&read_if_present(path)?);
            }
            DictionaryFile::ExcludedPhrases => {
                self.excluded_phrases = PhrasesByReading::parse(&read_if_present(path)?);
            }
            DictionaryFile::Replacements => {
                self.replacements = Replacements::parse(&read_if_present(path)?);
            }
        }
        Ok(())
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

/// Copied instead of mapped, so that the user can still edit the file.
fn read_if_present(path: &Path) -> io::Result<Vec<u8>> {
    match fs::read(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        content => content,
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
    use crate::test_support::{JUNE_2026, TemporaryDirectory, dictionary_from, load_text};

    const MODEL: &str = "\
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
        load_text(&mut dictionary, DictionaryFile::Replacements, "甲 乙");
        load_text(&mut dictionary, DictionaryFile::ExcludedPhrases, "丙 s-s");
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

        let text = "\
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
        dictionary
            .load(DictionaryFile::AssociatedPhrases, path.as_ref())
            .unwrap();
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

    /// The model of upstream's engine tests.
    const UPSTREAM_MODEL: &str = "\
ㄇㄧㄥˊ 明 -3.07936356
ㄇㄧㄥˊ 名 -3.12166252
ㄇㄧㄥˊ 銘 -4.43019121
ㄇㄧㄥˊ-ㄘˊ 名詞 -4.61364867
ㄇㄧㄥˊ-ㄘˋ 名次 -5.47446950
ㄉㄨㄥˋ 動 -2.83459585
ㄉㄨㄥˋ 洞 -4.31757780
ㄉㄨㄥˋ-ㄗㄨㄛˋ 動作 -4.17449149
ㄐㄧㄣ-ㄊㄧㄢ 今天 -3.28959497
ㄐㄧㄣ-ㄊㄧㄢ MACRO@DATE_TODAY_SHORT -8
ㄐㄧㄣ-ㄊㄧㄢ MACRO@DATE_TODAY_MEDIUM -8
ㄔㄥˊ-ㄕˋ 城市 -3.98856498
ㄔㄥˊ-ㄕˋ 程式 -4.07624939
ㄔㄥˊ-ㄕˋ 成事 -5.88664994
ㄙㄜˋ-ㄍㄨˇ 澀谷 -6.78973993
ㄙㄜˋ-ㄍㄨˇ 渋谷 -6.78973993
";

    const UPSTREAM_USER_PHRASES: &str = "\
茗 ㄇㄧㄥˊ
丼 ㄉㄨㄥˋ
名刺 ㄇㄧㄥˊ-ㄘˋ
程式 ㄔㄥˊ-ㄕˋ
";

    const UPSTREAM_REPLACEMENTS: &str = "\
動作 动作
澀谷 渋谷
";

    fn upstream_dictionary(more: &[(DictionaryFile, &str)]) -> Dictionary {
        let model = [(DictionaryFile::Model, UPSTREAM_MODEL)];
        dictionary_from(&[&model, more].concat())
    }

    fn offered(dictionary: &Dictionary, reading: &str) -> Vec<(String, f64)> {
        let unigrams = dictionary.unigrams(reading, JUNE_2026).into_iter();
        unigrams
            .map(|unigram| (unigram.value, unigram.score))
            .collect()
    }

    fn values(dictionary: &Dictionary, reading: &str) -> Vec<String> {
        let unigrams = dictionary.unigrams(reading, JUNE_2026).into_iter();
        unigrams.map(|unigram| unigram.value).collect()
    }

    #[test]
    fn a_model_answers_only_for_its_readings() {
        let dictionary = upstream_dictionary(&[]);
        assert!(dictionary.has_unigrams("ㄇㄧㄥˊ-ㄘˊ", JUNE_2026));
        assert!(!dictionary.has_unigrams("ㄉㄨㄥˋ-ㄘˊ", JUNE_2026));
        let best = &offered(&dictionary, "ㄇㄧㄥˊ-ㄘˊ")[0];
        assert_eq!(best.0, "名詞");
        assert!(best.1 < 0.0);
    }

    #[test]
    fn a_user_phrase_outranks_the_model_word_it_repeats() {
        let without = upstream_dictionary(&[]);
        assert_eq!(values(&without, "ㄔㄥˊ-ㄕˋ")[0], "城市");
        let with = upstream_dictionary(&[(DictionaryFile::UserPhrases, UPSTREAM_USER_PHRASES)]);
        assert_eq!(values(&with, "ㄔㄥˊ-ㄕˋ")[0], "程式");
        assert_eq!(
            offered(&with, "ㄇㄧㄥˊ-ㄘˋ"),
            [("名刺".to_owned(), 0.0), ("名次".to_owned(), -5.474_469_5),]
        );
    }

    #[test]
    fn replacements_apply_only_while_enabled_and_merge_equal_words() {
        let mut dictionary =
            upstream_dictionary(&[(DictionaryFile::Replacements, UPSTREAM_REPLACEMENTS)]);
        assert_eq!(values(&dictionary, "ㄉㄨㄥˋ-ㄗㄨㄛˋ")[0], "動作");
        assert_eq!(values(&dictionary, "ㄙㄜˋ-ㄍㄨˇ").len(), 2);

        dictionary.replacement_enabled = true;
        assert_eq!(values(&dictionary, "ㄉㄨㄥˋ-ㄗㄨㄛˋ")[0], "动作");
        assert_eq!(values(&dictionary, "ㄙㄜˋ-ㄍㄨˇ"), ["渋谷"]);
    }

    #[test]
    fn enabling_a_missing_converter_changes_nothing() {
        let mut dictionary = upstream_dictionary(&[]);
        dictionary.converter_enabled = true;
        assert_eq!(values(&dictionary, "ㄇㄧㄥˊ-ㄘˊ")[0], "名詞");
    }

    #[test]
    fn words_converted_to_the_same_text_are_offered_once() {
        let mut dictionary = upstream_dictionary(&[]);
        assert!(values(&dictionary, "ㄇㄧㄥˊ").len() > 1);
        dictionary.converter = Some(Box::new(|_| "!".to_owned()));
        dictionary.converter_enabled = true;
        assert_eq!(values(&dictionary, "ㄇㄧㄥˊ"), ["!"]);
    }

    #[test]
    fn literal_digits_ignore_user_phrases_and_converters() {
        let mut dictionary = dictionary_from(&[
            (DictionaryFile::UserPhrases, "１ 1\n"),
            (DictionaryFile::ExcludedPhrases, "1 1\n"),
        ]);
        dictionary.converter = Some(Box::new(|_| "changed".to_owned()));
        dictionary.converter_enabled = true;
        for digit in '0'..='9' {
            let literal = digit.to_string();
            assert!(dictionary.has_unigrams(&literal, JUNE_2026), "{digit}");
            assert_eq!(values(&dictionary, &literal), [literal]);
        }
        assert!(dictionary.has_unigrams(" ", JUNE_2026));
        assert_eq!(values(&dictionary, " "), [" "]);
        assert!(!dictionary.has_unigrams("01", JUNE_2026));
        assert_eq!(values(&dictionary, "01"), [""; 0]);
    }

    fn load_shipped_model(dictionary: &mut Dictionary, name: &str) {
        let data = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../data"));
        dictionary
            .load(DictionaryFile::Model, &data.join(name))
            .unwrap();
    }

    #[test]
    fn the_data_offers_the_words_of_a_reading_in_file_order() {
        let mut dictionary = Dictionary::default();
        load_shipped_model(&mut dictionary, "data.txt");
        let cases: [(&str, &[(&str, f64)]); 7] = [
            // The first key of the file.
            ("_ctrl_punctuation_!", &[("！", 0.0)]),
            // The last key of the file.
            ("ㄩㄥˋ-ㄩˊ", &[("用於", -4.593_012_36)]),
            ("_punctuation_<", &[("，", 0.0)]),
            (
                "ㄇㄚ",
                &[
                    ("嗎", -3.678_322_63),
                    ("媽", -3.827_550_52),
                    ("嬤", -5.252_767_31),
                    ("嬷", -7.301_985_34),
                    ("㕰", -7.904_045_33),
                ],
            ),
            // A key that is also the prefix of a longer key.
            (
                "ㄅㄧㄥ-ㄑㄧˊ",
                &[("兵棋", -6.870_621_57), ("冰期", -7.171_651_57)],
            ),
            // Only the prefix of longer keys.
            ("ㄅㄚ-ㄅㄟˋ", &[]),
            ("ㄚ-ㄚ-ㄚ-ㄚ", &[]),
        ];
        for (reading, expected) in cases {
            let expected: Vec<(String, f64)> = expected
                .iter()
                .map(|&(value, score)| (value.to_owned(), score))
                .collect();
            assert_eq!(offered(&dictionary, reading), expected, "{reading}");
            assert_eq!(
                dictionary.has_unigrams(reading, JUNE_2026),
                !expected.is_empty(),
                "{reading}"
            );
        }
        assert_eq!(values(&dictionary, "_punctuation_list").len(), 217);

        load_shipped_model(&mut dictionary, "data-plain-bpmf.txt");
        let expected = ["媽", "嗎", "嬤", "㕰", "嬷"].map(|value| (value.to_owned(), 0.0));
        assert_eq!(offered(&dictionary, "ㄇㄚ"), expected);
    }

    #[test]
    fn user_phrase_files_are_read_from_disk() {
        let directory = TemporaryDirectory::new();
        let cases: [(&str, &str, &str, &[&str]); 12] = [
            (
                "plain.txt",
                "詞 ㄅ-ㄆ\n語 ㄅ-ㄆ\n詞 ㄅ-ㄆ\n",
                "ㄅ-ㄆ",
                &["詞", "語"],
            ),
            ("使用者詞彙.txt", "詞 ㄅ-ㄆ\n", "ㄅ-ㄆ", &["詞"]),
            ("comment.txt", "# 詞 ㄅ-ㄆ\n  # 語 ㄅ-ㄆ\n", "ㄅ-ㄆ", &[]),
            // There are no trailing comments: the last column is the reading.
            ("trailing.txt", "詞 ㄅ-ㄆ # note\n", "note", &["詞 ㄅ-ㄆ #"]),
            (
                "crlf.txt",
                "# c\r\n詞 ㄅ-ㄆ\r\n語 ㄅ-ㄆ\r\n",
                "ㄅ-ㄆ",
                &["詞", "語"],
            ),
            (
                "tabs.txt",
                "\t詞\tㄅ-ㄆ\t\n語 \t ㄅ-ㄆ \t \n",
                "ㄅ-ㄆ",
                &["詞", "語"],
            ),
            ("no-final-newline.txt", "詞 ㄅ-ㄆ", "ㄅ-ㄆ", &["詞"]),
            ("empty.txt", "", "ㄅ-ㄆ", &[]),
            // A byte order mark is not skipped: it becomes part of the first word.
            ("bom.txt", "\u{feff}詞 ㄅ-ㄆ\n", "ㄅ-ㄆ", &["\u{feff}詞"]),
            (
                "bom-comment.txt",
                "\u{feff}# 詞 說明\n",
                "說明",
                &["\u{feff}# 詞"],
            ),
            (
                "missing-column.txt",
                "# c\r\n\r\n詞 ㄅ-ㄆ\r\n孤\r\n\n語 ㄅ-ㄆ\nx \n",
                "ㄅ-ㄆ",
                &["詞", "語"],
            ),
            // A NUL rejects the whole file.
            ("embedded-nul.txt", "詞 ㄅ-ㄆ\n語 \0ㄅ-ㄆ\n", "ㄅ-ㄆ", &[]),
        ];
        for (name, content, reading, expected) in cases {
            let path = directory.write(name, content);
            let mut dictionary = Dictionary::default();
            dictionary.load(DictionaryFile::UserPhrases, &path).unwrap();
            assert_eq!(values(&dictionary, reading), expected, "{name}");
            assert_eq!(
                dictionary.has_unigrams(reading, JUNE_2026),
                !expected.is_empty(),
                "{name}"
            );
        }
    }

    #[test]
    fn exclusion_and_replacement_files_apply_to_user_phrases() {
        let directory = TemporaryDirectory::new();
        let mut dictionary = Dictionary::default();
        for (file, name, content) in [
            (
                DictionaryFile::UserPhrases,
                "data.txt",
                "台 ㄅ-ㄆ\n行 ㄅ-ㄆ\n刪 ㄅ-ㄆ\n",
            ),
            (
                DictionaryFile::ExcludedPhrases,
                "exclude-phrases.txt",
                "刪 ㄅ-ㄆ\n孤\n",
            ),
            (
                DictionaryFile::Replacements,
                "phrases-replacement.txt",
                "台 臺 灣\r\n行 列\n行 欄\n孤\n",
            ),
        ] {
            let path = directory.write(name, content);
            dictionary.load(file, &path).unwrap();
        }
        assert_eq!(values(&dictionary, "ㄅ-ㄆ"), ["台", "行"]);

        dictionary.replacement_enabled = true;
        assert_eq!(values(&dictionary, "ㄅ-ㄆ"), ["臺 灣", "列"]);
    }

    #[test]
    fn reloading_a_missing_file_drops_its_phrases() {
        let directory = TemporaryDirectory::new();
        let path = directory.write("data.txt", "詞 ㄅ-ㄆ\n孤\n");
        let mut dictionary = Dictionary::default();
        dictionary.load(DictionaryFile::UserPhrases, &path).unwrap();
        assert!(dictionary.has_unigrams("ㄅ-ㄆ", JUNE_2026));

        let missing = directory.path().join("data.txt.missing");
        dictionary
            .load(DictionaryFile::UserPhrases, &missing)
            .unwrap();
        assert!(!dictionary.has_unigrams("ㄅ-ㄆ", JUNE_2026));
    }

    // Editors may overwrite the user files while they are loaded.
    #[cfg(windows)]
    #[test]
    fn loaded_files_can_be_replaced_and_truncated() {
        let directory = TemporaryDirectory::new();
        let user = directory.write("data.txt", "詞 ㄅ-ㄆ\n");
        let excluded = directory.write("exclude-phrases.txt", "語 ㄅ-ㄆ\n");
        let mut dictionary = Dictionary::default();
        dictionary.load(DictionaryFile::UserPhrases, &user).unwrap();
        dictionary
            .load(DictionaryFile::ExcludedPhrases, &excluded)
            .unwrap();

        let temporary = directory.write("data.txt.tmp", "");
        fs::rename(temporary, user).unwrap();
        fs::File::create(excluded).unwrap();
    }
}
