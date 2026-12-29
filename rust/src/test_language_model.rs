// Based on Gramambular 2, Copyright (c) 2022 and onwards Lukhnos Liu, MIT License (see LICENSE.txt).

//! A language model for tests, read from `reading value score` lines.

use std::collections::HashMap;

use crate::dictionary::{Dictionary, DictionaryFile, Unigram};
use crate::phrase_table::TextSource;
use crate::syllable::Slot;

/// From libtabe (<https://sourceforge.net/projects/libtabe/>), last updated in
/// 2002. The project was initiated by Pai-Hsiang Hsiao in 1999, and its
/// frequency table of Taiwanese Mandarin words is under the BSD License.
pub const SAMPLE_DATA: &str = "\
ㄙ 絲 -9.495858
ㄙ 思 -9.006414
ㄙ 私 -99.000000
ㄙ 斯 -8.091803
ㄙ 司 -99.000000
ㄙ 嘶 -13.513987
ㄙ 撕 -12.259095
ㄍㄠ 高 -7.171551
ㄎㄜ 顆 -10.574273
ㄎㄜ 棵 -11.504072
ㄎㄜ 刻 -10.450457
ㄎㄜ 科 -7.171052
ㄎㄜ 柯 -99.000000
ㄍㄠ 膏 -11.928720
ㄍㄠ 篙 -13.624335
ㄍㄠ 糕 -12.390804
ㄉㄜ˙ 的 -3.516024
ㄉㄧˊ 的 -3.516024
ㄉㄧˋ 的 -3.516024
ㄓㄨㄥ 中 -5.809297
ㄉㄜ˙ 得 -7.427179
ㄍㄨㄥ 共 -8.381971
ㄍㄨㄥ 供 -8.501463
ㄐㄧˋ 既 -99.000000
ㄐㄧㄣ 今 -8.034095
ㄍㄨㄥ 紅 -8.858181
ㄐㄧˋ 際 -7.608341
ㄐㄧˋ 季 -99.000000
ㄐㄧㄣ 金 -7.290109
ㄐㄧˋ 騎 -10.939895
ㄓㄨㄥ 終 -99.000000
ㄐㄧˋ 記 -99.000000
ㄐㄧˋ 寄 -99.000000
ㄐㄧㄣ 斤 -99.000000
ㄐㄧˋ 繼 -9.715317
ㄐㄧˋ 計 -7.926683
ㄐㄧˋ 暨 -8.373022
ㄓㄨㄥ 鐘 -9.877580
ㄐㄧㄣ 禁 -10.711079
ㄍㄨㄥ 公 -7.877973
ㄍㄨㄥ 工 -7.822167
ㄍㄨㄥ 攻 -99.000000
ㄍㄨㄥ 功 -99.000000
ㄍㄨㄥ 宮 -99.000000
ㄓㄨㄥ 鍾 -9.685671
ㄐㄧˋ 繫 -10.425662
ㄍㄨㄥ 弓 -99.000000
ㄍㄨㄥ 恭 -99.000000
ㄐㄧˋ 劑 -8.888722
ㄐㄧˋ 祭 -10.204425
ㄐㄧㄣ 浸 -11.378321
ㄓㄨㄥ 盅 -99.000000
ㄐㄧˋ 忌 -99.000000
ㄐㄧˋ 技 -8.450826
ㄐㄧㄣ 筋 -11.074890
ㄍㄨㄥ 躬 -99.000000
ㄐㄧˋ 冀 -12.045357
ㄓㄨㄥ 忠 -99.000000
ㄐㄧˋ 妓 -99.000000
ㄐㄧˋ 濟 -9.517568
ㄐㄧˋ 薊 -12.021587
ㄐㄧㄣ 巾 -99.000000
ㄐㄧㄣ 襟 -12.784206
ㄋㄧㄢˊ 年 -6.086515
ㄐㄧㄤˇ 講 -9.164384
ㄐㄧㄤˇ 獎 -8.690941
ㄐㄧㄤˇ 蔣 -10.127828
ㄋㄧㄢˊ 黏 -11.336864
ㄋㄧㄢˊ 粘 -11.285740
ㄐㄧㄤˇ 槳 -12.492933
ㄍㄨㄥㄙ 公司 -6.299461
ㄎㄜㄐㄧˋ 科技 -6.736613
ㄐㄧˋㄍㄨㄥ 濟公 -13.336653
ㄐㄧㄤˇㄐㄧㄣ 獎金 -10.344678
ㄋㄧㄢˊㄓㄨㄥ 年終 -11.668947
ㄋㄧㄢˊㄓㄨㄥ 年中 -11.373044
ㄍㄠㄎㄜㄐㄧˋ 高科技 -9.842421
";

pub fn unigram(value: &str, score: f64) -> Unigram {
    Unigram {
        value: value.to_owned(),
        score,
        raw_value: String::new(),
    }
}

/// The data, followed by `more`, as the dictionary stores it: sorted, with the
/// syllables of a reading joined by `-`.
pub fn sample_dictionary(more: &str) -> Dictionary {
    let mut rows: Vec<String> = SAMPLE_DATA
        .lines()
        .chain(more.lines())
        .filter_map(|line| line.split_once(' '))
        .map(|(reading, word)| format!("{} {word}\n", separated(reading)))
        .collect();
    rows.sort_by(|a, b| a.split(' ').next().cmp(&b.split(' ').next()));
    let mut dictionary = Dictionary::default();
    let text = rows.concat();
    dictionary.load(DictionaryFile::Model, TextSource::Memory(text.as_bytes()));
    dictionary
}

/// A symbol that cannot follow the one before it starts a new syllable.
fn separated(reading: &str) -> String {
    let mut separated = String::new();
    let mut previous = None;
    for symbol in reading.chars() {
        let slot = Slot::of(symbol);
        if slot.is_some() && previous.is_some() && slot <= previous {
            separated.push('-');
        }
        separated.push(symbol);
        previous = slot;
    }
    separated
}

/// The readings of the data join syllables without a separator.
pub struct SampleModel(HashMap<String, Vec<Unigram>>);

impl SampleModel {
    pub fn new(data: &str) -> Self {
        Self::keyed_by(data, 0, 1)
    }

    /// Takes the words as readings, to segment text.
    pub fn reversed(data: &str) -> Self {
        Self::keyed_by(data, 1, 0)
    }

    fn keyed_by(data: &str, reading_column: usize, value_column: usize) -> Self {
        let mut model: HashMap<String, Vec<Unigram>> = HashMap::new();
        for line in data.lines().filter(|line| !line.starts_with('#')) {
            let columns: Vec<&str> = line.split_whitespace().collect();
            let Some(score) = columns.get(2) else {
                continue;
            };
            let score = score.parse().unwrap();
            let words = model.entry(columns[reading_column].to_owned()).or_default();
            words.push(unigram(columns[value_column], score));
        }
        Self(model)
    }

    pub fn unigrams(&self, reading: &str) -> Vec<Unigram> {
        let words = self.0.get(&reading.replace('-', ""));
        words.map_or_else(Vec::new, |words| {
            words.iter().map(|u| unigram(&u.value, u.score)).collect()
        })
    }
}
