//! The features of the Ctrl+\ menu that are not words of the dictionary.

use crate::icu::Timestamp;
use crate::macros::Macro;

#[derive(Clone, Copy, Debug)]
pub enum Feature {
    Big5,
    DateAndTime,
    Number,
    Transliteration,
}

pub const FEATURES: [Feature; 4] = [
    Feature::Big5,
    Feature::DateAndTime,
    Feature::Number,
    Feature::Transliteration,
];

impl Feature {
    pub fn name(self) -> &'static str {
        match self {
            Self::Big5 => "Big5 輸入",
            Self::DateAndTime => "日期與時間",
            Self::Number => "數字輸入",
            Self::Transliteration => "日韓多語拼音轉換",
        }
    }
}

const DATE_MACROS: [&str; 17] = [
    "MACRO@DATE_TODAY_SHORT",
    "MACRO@DATE_TODAY_MEDIUM",
    "MACRO@DATE_TODAY_MEDIUM_ROC",
    "MACRO@DATE_TODAY_MEDIUM_CHINESE",
    "MACRO@DATE_TODAY_MEDIUM_JAPANESE",
    "MACRO@THIS_YEAR_PLAIN",
    "MACRO@THIS_YEAR_PLAIN_WITH_ERA",
    "MACRO@THIS_YEAR_ROC",
    "MACRO@THIS_YEAR_JAPANESE",
    "MACRO@DATE_TODAY_WEEKDAY_SHORT",
    "MACRO@DATE_TODAY_WEEKDAY",
    "MACRO@DATE_TODAY2_WEEKDAY",
    "MACRO@DATE_TODAY_WEEKDAY_JAPANESE",
    "MACRO@TIME_NOW_SHORT",
    "MACRO@TIME_NOW_MEDIUM",
    "MACRO@THIS_YEAR_GANZHI",
    "MACRO@THIS_YEAR_CHINESE_ZODIAC",
];

/// The dates and times of `now` in every format offered.
pub fn dates(now: Timestamp) -> Vec<String> {
    DATE_MACROS
        .iter()
        .filter_map(|name| Macro::parse(name))
        .map(|date| date.expand(now))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_date_format_is_offered() {
        assert_eq!(dates(Timestamp::from_millis(0.0)).len(), DATE_MACROS.len());
    }
}
