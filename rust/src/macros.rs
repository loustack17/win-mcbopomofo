//! Expands dictionary entries such as `MACRO@DATE_TODAY_SHORT` into the date,
//! time or year of a given moment.

use std::ffi::CStr;

use crate::icu::{Calendar, CalendarKind, DateFormat, Field, Style, Timestamp, ZoneName};

/// Starts the dictionary values that are macros.
pub const PREFIX: &str = "MACRO@";
const WEEKDAY: &str = "EEEE";

/// The locale decides both the calendar and the language.
const TAIWAN: &CStr = c"zh_Hant_TW";
const ROC: &CStr = c"zh_Hant_TW@calendar=roc";
const CHINESE: &CStr = c"zh_Hant_TW@calendar=chinese";
const JAPANESE: &CStr = c"ja_JP@calendar=japanese";

const STEMS: [&str; 10] = ["癸", "甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬"];
const BRANCHES: [&str; 12] = [
    "亥", "子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌",
];
const ELEMENTS: [&str; 10] = ["水", "木", "木", "火", "火", "土", "土", "金", "金", "水"];
const ANIMALS: [&str; 12] = [
    "豬", "鼠", "牛", "虎", "兔", "龍", "蛇", "馬", "羊", "猴", "雞", "狗",
];

/// A parsed macro, ready to be expanded at any moment.
#[derive(Clone, Copy, Debug)]
pub enum Macro {
    Time(Style),
    Zone(ZoneName),
    /// A date `days` away from today.
    Date {
        days: i32,
        locale: &'static CStr,
        format: Date,
    },
    /// A year `years` away from this one.
    Year {
        years: i32,
        format: Year,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum Date {
    Styled(Style),
    Pattern(&'static str),
    /// The weekday with 禮拜 instead of 星期.
    ColloquialWeekday,
}

#[derive(Clone, Copy, Debug)]
pub enum Year {
    Pattern(&'static CStr, &'static str),
    Ganzhi,
    Zodiac,
}

impl Macro {
    /// Returns `None` if the text is not a known macro.
    pub fn parse(text: &str) -> Option<Self> {
        let name = text.strip_prefix(PREFIX)?;
        Some(match name {
            "TIME_NOW_SHORT" => Self::Time(Style::Short),
            "TIME_NOW_MEDIUM" => Self::Time(Style::Medium),
            "TIMEZONE_STANDARD" => Self::Zone(ZoneName::Standard),
            "TIMEZONE_GENERIC_SHORT" => Self::Zone(ZoneName::ShortStandard),
            _ => match name.strip_prefix("DATE_") {
                Some(date) => Self::parse_date(date)?,
                None => Self::parse_year(name)?,
            },
        })
    }

    fn parse_date(name: &str) -> Option<Self> {
        let (day, format) = name.split_once('_')?;
        // The names ending in 2 are the colloquial ones.
        let (day, colloquial) = match day.strip_suffix('2') {
            Some(day) => (day, true),
            None => (day, false),
        };
        let days = match day {
            "YESTERDAY" => -1,
            "TODAY" => 0,
            "TOMORROW" => 1,
            _ => return None,
        };
        let (locale, format) = match (format, colloquial) {
            ("SHORT", false) => (TAIWAN, Date::Styled(Style::Short)),
            ("MEDIUM", false) => (TAIWAN, Date::Styled(Style::Medium)),
            ("MEDIUM_ROC", false) => (ROC, Date::Styled(Style::Medium)),
            ("MEDIUM_CHINESE", false) => (CHINESE, Date::Styled(Style::Medium)),
            ("MEDIUM_JAPANESE", false) => (JAPANESE, Date::Styled(Style::Medium)),
            ("WEEKDAY", false) => (TAIWAN, Date::Pattern(WEEKDAY)),
            ("WEEKDAY", true) => (TAIWAN, Date::ColloquialWeekday),
            ("WEEKDAY_SHORT", false) => (TAIWAN, Date::Pattern("E")),
            ("WEEKDAY_JAPANESE", false) => (JAPANESE, Date::Pattern(WEEKDAY)),
            _ => return None,
        };
        Some(Self::Date {
            days,
            locale,
            format,
        })
    }

    fn parse_year(name: &str) -> Option<Self> {
        const ERA_YEAR: &str = "Gy";

        let (year, format) = name.split_once("_YEAR_")?;
        let years = match year {
            "LAST" => -1,
            "THIS" => 0,
            "NEXT" => 1,
            _ => return None,
        };
        let format = match format {
            "PLAIN" => Year::Pattern(TAIWAN, "y"),
            "PLAIN_WITH_ERA" => Year::Pattern(TAIWAN, ERA_YEAR),
            "ROC" => Year::Pattern(ROC, ERA_YEAR),
            "JAPANESE" => Year::Pattern(JAPANESE, ERA_YEAR),
            "GANZHI" => Year::Ganzhi,
            "CHINESE_ZODIAC" => Year::Zodiac,
            _ => return None,
        };
        Some(Self::Year { years, format })
    }

    /// The text is empty if ICU fails, except that a year keeps its 年.
    pub fn expand(self, now: Timestamp) -> String {
        let mut expansion = self.evaluate(now).unwrap_or_default();
        if matches!(self, Self::Year { .. }) {
            expansion.push('年');
        }
        expansion
    }

    fn evaluate(self, now: Timestamp) -> Option<String> {
        match self {
            Self::Time(style) => {
                let calendar = Calendar::at(now, TAIWAN, CalendarKind::Default)?;
                DateFormat::with_styles(TAIWAN, Style::None, style)?.format(&calendar)
            }
            Self::Zone(name) => {
                Calendar::at(now, TAIWAN, CalendarKind::Default)?.zone_name(name, TAIWAN)
            }
            Self::Date {
                days,
                locale,
                format,
            } => {
                let mut calendar = Calendar::at(now, locale, CalendarKind::Default)?;
                calendar.add(Field::Date, days)?;
                format.format(&calendar, locale)
            }
            Self::Year { years, format } => format.evaluate(now, years),
        }
    }
}

impl Date {
    fn format(self, calendar: &Calendar, locale: &CStr) -> Option<String> {
        match self {
            Self::Styled(style) => {
                DateFormat::with_styles(locale, style, Style::None)?.format(calendar)
            }
            Self::Pattern(pattern) => DateFormat::with_pattern(locale, pattern)?.format(calendar),
            Self::ColloquialWeekday => DateFormat::with_pattern(locale, WEEKDAY)?
                .format(calendar)
                .map(|weekday| weekday.replacen("星期", "禮拜", 1)),
        }
    }
}

impl Year {
    fn evaluate(self, now: Timestamp, years: i32) -> Option<String> {
        let cycle = |first, second| {
            let year = Calendar::at(now, TAIWAN, CalendarKind::Gregorian)?.get(Field::Year)?;
            Some(sexagenary(year + years, first, second))
        };
        match self {
            Self::Pattern(locale, pattern) => {
                let mut calendar = Calendar::at(now, locale, CalendarKind::Default)?;
                calendar.add(Field::Year, years)?;
                DateFormat::with_pattern(locale, pattern)?.format(&calendar)
            }
            Self::Ganzhi => cycle(&STEMS, &BRANCHES),
            Self::Zodiac => cycle(&ELEMENTS, &ANIMALS),
        }
    }
}

/// Names a year of the 60-year cycle, in which 4 CE is the first year.
fn sexagenary(year: i32, first: &[&str; 10], second: &[&str; 12]) -> String {
    let position = usize::try_from((year - 3).rem_euclid(60)).unwrap_or_default();
    [first[position % 10], second[position % 12]].concat()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Once;

    use super::*;
    use crate::icu::set_default_zone_to_utc;

    /// Monday, 15 June 2026, 11:30 UTC.
    const NOW: Timestamp = Timestamp::from_millis(1_781_523_000_000.0);

    /// Expands a dictionary value at `NOW` in UTC.
    fn expand(value: &str) -> String {
        static UTC: Once = Once::new();
        UTC.call_once(set_default_zone_to_utc);
        Macro::parse(value)
            .unwrap_or_else(|| panic!("unknown macro {value}"))
            .expand(NOW)
    }

    fn expanded(name: &str) -> String {
        expand(&format!("{PREFIX}{name}"))
    }

    #[test]
    fn every_macro_of_the_shipped_dictionary_expands() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/data.txt");
        let dictionary = std::fs::read_to_string(path).unwrap();
        let macros: BTreeSet<&str> = dictionary
            .lines()
            .filter_map(|line| line.split_whitespace().nth(1))
            .filter(|value| value.starts_with(PREFIX))
            .collect();
        assert_eq!(macros.len(), 49);
        for name in macros {
            let result = expand(name);
            assert_ne!(result, "", "{name}");
            if name.contains("_YEAR_") {
                assert!(
                    result.len() > "年".len() && result.ends_with('年'),
                    "{name}"
                );
            }
            // Dates come without a time, and times without a date.
            if name.contains("DATE_") {
                assert!(!result.contains(':'), "{name}: {result}");
            }
            if name.contains("TIME_NOW") {
                assert!(
                    result.contains("11:30") && !result.contains(['月', '/']),
                    "{name}: {result}"
                );
            }
        }
        assert_ne!(
            expanded("TIMEZONE_STANDARD"),
            expanded("TIMEZONE_GENERIC_SHORT")
        );
    }

    /// Only the numbers and lunar months are compared: the rest of a pattern
    /// may differ between the ICU versions of Linux and Windows.
    #[test]
    fn dates_of_the_given_moment() {
        for (day, date, short, lunar_month) in [
            ("YESTERDAY", "6月14日", "6/14", "四月"),
            ("TODAY", "6月15日", "6/15", "五月"),
            ("TOMORROW", "6月16日", "6/16", "五月"),
        ] {
            for (kind, parts) in [
                ("SHORT", ["2026", short]),
                ("MEDIUM", ["2026年", date]),
                ("MEDIUM_ROC", ["民國115年", date]),
                ("MEDIUM_JAPANESE", ["令和8年", date]),
                ("MEDIUM_CHINESE", ["年", lunar_month]),
            ] {
                let result = expanded(&format!("DATE_{day}_{kind}"));
                for part in parts {
                    assert!(result.contains(part), "{day}_{kind}: {result}");
                }
            }
        }
    }

    #[test]
    fn weekdays_of_the_given_moment() {
        for (day, weekday, short, japanese) in [
            ("YESTERDAY", "日", "週日", "日曜日"),
            ("TODAY", "一", "週一", "月曜日"),
            ("TOMORROW", "二", "週二", "火曜日"),
        ] {
            let name = |kind: &str| expanded(&format!("DATE_{day}{kind}"));
            assert_eq!(name("_WEEKDAY"), format!("星期{weekday}"));
            assert_eq!(name("2_WEEKDAY"), format!("禮拜{weekday}"));
            assert_eq!(name("_WEEKDAY_SHORT"), short);
            assert_eq!(name("_WEEKDAY_JAPANESE"), japanese);
        }
    }

    #[test]
    fn years_of_the_given_moment() {
        for (year, expected) in [
            (
                "LAST",
                [
                    "2025年",
                    "西元2025年",
                    "民國114年",
                    "令和7年",
                    "乙巳年",
                    "木蛇年",
                ],
            ),
            (
                "THIS",
                [
                    "2026年",
                    "西元2026年",
                    "民國115年",
                    "令和8年",
                    "丙午年",
                    "火馬年",
                ],
            ),
            (
                "NEXT",
                [
                    "2027年",
                    "西元2027年",
                    "民國116年",
                    "令和9年",
                    "丁未年",
                    "火羊年",
                ],
            ),
        ] {
            let actual = [
                "PLAIN",
                "PLAIN_WITH_ERA",
                "ROC",
                "JAPANESE",
                "GANZHI",
                "CHINESE_ZODIAC",
            ]
            .map(|kind| expanded(&format!("{year}_YEAR_{kind}")));
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn other_text_is_not_a_macro() {
        for text in [
            "",
            "是",
            "MACRO@",
            "MACRO@UNKNOWN",
            "MACRO@DATE_TODAY",
            "MACRO@DATE_TODAY2_SHORT",
            "MACRO@DATE_TODAY22_WEEKDAY",
            "MACRO@THIS_YEAR_",
            "DATE_TODAY_SHORT",
        ] {
            assert!(Macro::parse(text).is_none(), "{text}");
        }
    }

    #[test]
    fn sexagenary_years() {
        for (year, stem_branch, zodiac) in [
            (1984, "甲子", "木鼠"),
            (2023, "癸卯", "水兔"),
            (2026, "丙午", "火馬"),
            (2043, "癸亥", "水豬"),
        ] {
            assert_eq!(sexagenary(year, &STEMS, &BRANCHES), stem_branch);
            assert_eq!(sexagenary(year, &ELEMENTS, &ANIMALS), zodiac);
        }
    }
}
