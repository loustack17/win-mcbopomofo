//! Expands dictionary entries such as `MACRO@DATE_TODAY_SHORT` into the date,
//! time or year of a given moment.

use std::ffi::CStr;

use crate::icu::{
    Calendar, CalendarField, CalendarKind, DateFormat, DateTimeStyle, Timestamp, ZoneNameStyle,
};

pub const PREFIX: &str = "MACRO@";
const WEEKDAY: &str = "EEEE";

// The locale decides both the calendar and the language.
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

#[derive(Clone, Copy, Debug)]
pub enum Macro {
    Time(DateTimeStyle),
    Zone(ZoneNameStyle),
    Date {
        days_from_today: i32,
        locale: &'static CStr,
        text: DateText,
    },
    Year {
        years_from_now: i32,
        name: YearName,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum DateText {
    Styled(DateTimeStyle),
    Pattern(&'static str),
    /// The weekday with 禮拜 instead of 星期.
    ColloquialWeekday,
}

#[derive(Clone, Copy, Debug)]
pub enum YearName {
    Pattern {
        locale: &'static CStr,
        pattern: &'static str,
    },
    Ganzhi,
    Zodiac,
}

impl Macro {
    pub fn parse(text: &str) -> Option<Self> {
        let name = text.strip_prefix(PREFIX)?;
        Some(match name {
            "TIME_NOW_SHORT" => Self::Time(DateTimeStyle::Short),
            "TIME_NOW_MEDIUM" => Self::Time(DateTimeStyle::Medium),
            "TIMEZONE_STANDARD" => Self::Zone(ZoneNameStyle::Standard),
            "TIMEZONE_GENERIC_SHORT" => Self::Zone(ZoneNameStyle::ShortStandard),
            _ => match name.strip_prefix("DATE_") {
                Some(date_name) => Self::parse_date(date_name)?,
                None => Self::parse_year(name)?,
            },
        })
    }

    fn parse_date(name: &str) -> Option<Self> {
        let (day, format_name) = name.split_once('_')?;
        // The names ending in 2 are the colloquial ones.
        let (day, (locale, text)) = match day.strip_suffix('2') {
            Some(day) if format_name == "WEEKDAY" => (day, (TAIWAN, DateText::ColloquialWeekday)),
            Some(_) => return None,
            None => (day, parse_date_format(format_name)?),
        };
        Some(Self::Date {
            days_from_today: offset_from_present(day, ["YESTERDAY", "TODAY", "TOMORROW"])?,
            locale,
            text,
        })
    }

    fn parse_year(name: &str) -> Option<Self> {
        let (year, format_name) = name.split_once("_YEAR_")?;
        Some(Self::Year {
            years_from_now: offset_from_present(year, ["LAST", "THIS", "NEXT"])?,
            name: parse_year_format(format_name)?,
        })
    }

    /// The text is empty if ICU fails, except that a year keeps its 年.
    pub fn expand(self, now: Timestamp) -> String {
        let mut expansion = self.icu_text(now).unwrap_or_default();
        if matches!(self, Self::Year { .. }) {
            expansion.push('年');
        }
        expansion
    }

    fn icu_text(self, now: Timestamp) -> Option<String> {
        let calendar_in = |locale| Calendar::at(now, locale, CalendarKind::OfLocale);
        match self {
            Self::Time(style) => {
                let format = DateFormat::with_styles(TAIWAN, DateTimeStyle::None, style)?;
                format.format(&calendar_in(TAIWAN)?)
            }
            Self::Zone(style) => calendar_in(TAIWAN)?.zone_name(style, TAIWAN),
            Self::Date {
                days_from_today,
                locale,
                text,
            } => {
                let mut calendar = calendar_in(locale)?;
                calendar.add(CalendarField::Date, days_from_today)?;
                text.format(&calendar, locale)
            }
            Self::Year {
                years_from_now,
                name,
            } => name.format(now, years_from_now),
        }
    }
}

fn parse_date_format(format_name: &str) -> Option<(&'static CStr, DateText)> {
    let medium = DateText::Styled(DateTimeStyle::Medium);
    Some(match format_name {
        "SHORT" => (TAIWAN, DateText::Styled(DateTimeStyle::Short)),
        "MEDIUM" => (TAIWAN, medium),
        "MEDIUM_ROC" => (ROC, medium),
        "MEDIUM_CHINESE" => (CHINESE, medium),
        "MEDIUM_JAPANESE" => (JAPANESE, medium),
        "WEEKDAY" => (TAIWAN, DateText::Pattern(WEEKDAY)),
        "WEEKDAY_SHORT" => (TAIWAN, DateText::Pattern("E")),
        "WEEKDAY_JAPANESE" => (JAPANESE, DateText::Pattern(WEEKDAY)),
        _ => return None,
    })
}

fn parse_year_format(format_name: &str) -> Option<YearName> {
    let era_year = |locale| YearName::Pattern {
        locale,
        pattern: "Gy",
    };
    Some(match format_name {
        "PLAIN" => YearName::Pattern {
            locale: TAIWAN,
            pattern: "y",
        },
        "PLAIN_WITH_ERA" => era_year(TAIWAN),
        "ROC" => era_year(ROC),
        "JAPANESE" => era_year(JAPANESE),
        "GANZHI" => YearName::Ganzhi,
        "CHINESE_ZODIAC" => YearName::Zodiac,
        _ => return None,
    })
}

/// `names` are for the previous, the present and the next one.
fn offset_from_present(name: &str, names: [&str; 3]) -> Option<i32> {
    (-1..)
        .zip(names)
        .find_map(|(offset, candidate)| (candidate == name).then_some(offset))
}

impl DateText {
    fn format(self, calendar: &Calendar, locale: &CStr) -> Option<String> {
        match self {
            Self::Styled(style) => {
                DateFormat::with_styles(locale, style, DateTimeStyle::None)?.format(calendar)
            }
            Self::Pattern(pattern) => DateFormat::with_pattern(locale, pattern)?.format(calendar),
            Self::ColloquialWeekday => DateFormat::with_pattern(locale, WEEKDAY)?
                .format(calendar)
                .map(|weekday| weekday.replacen("星期", "禮拜", 1)),
        }
    }
}

impl YearName {
    fn format(self, now: Timestamp, years_from_now: i32) -> Option<String> {
        let cycle_year = || Some(gregorian_year(now)? + years_from_now);
        match self {
            Self::Pattern { locale, pattern } => {
                let mut calendar = Calendar::at(now, locale, CalendarKind::OfLocale)?;
                calendar.add(CalendarField::Year, years_from_now)?;
                DateFormat::with_pattern(locale, pattern)?.format(&calendar)
            }
            Self::Ganzhi => Some(sexagenary_name(cycle_year()?, &STEMS, &BRANCHES)),
            Self::Zodiac => Some(sexagenary_name(cycle_year()?, &ELEMENTS, &ANIMALS)),
        }
    }
}

fn gregorian_year(now: Timestamp) -> Option<i32> {
    Calendar::at(now, TAIWAN, CalendarKind::Gregorian)?.get(CalendarField::Year)
}

/// 4 CE is the first year of the 60-year cycle.
fn sexagenary_name(year: i32, stems: &[&str; 10], branches: &[&str; 12]) -> String {
    let position = usize::try_from((year - 3).rem_euclid(60)).unwrap_or_default();
    [stems[position % 10], branches[position % 12]].concat()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Once;

    use super::*;
    use crate::icu::set_default_zone_to_utc;

    /// 15 June 2026, 11:30 UTC.
    const NOW: Timestamp = Timestamp::from_millis(1_781_523_000_000.0);

    fn expand_at_now_in_utc(value: &str) -> String {
        static UTC: Once = Once::new();
        UTC.call_once(set_default_zone_to_utc);
        Macro::parse(value)
            .unwrap_or_else(|| panic!("unknown macro {value}"))
            .expand(NOW)
    }

    fn expand_macro_named(name: &str) -> String {
        expand_at_now_in_utc(&format!("{PREFIX}{name}"))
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
            let result = expand_at_now_in_utc(name);
            assert_ne!(result, "", "{name}");
            if name.contains("_YEAR_") {
                assert!(
                    result.len() > "年".len() && result.ends_with('年'),
                    "{name}"
                );
            }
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
            expand_macro_named("TIMEZONE_STANDARD"),
            expand_macro_named("TIMEZONE_GENERIC_SHORT")
        );
    }

    /// Only the numbers and lunar months are compared: the rest of a pattern
    /// may differ between the ICU versions of Linux and Windows.
    #[test]
    fn dates_are_relative_to_the_given_moment() {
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
                let result = expand_macro_named(&format!("DATE_{day}_{kind}"));
                for part in parts {
                    assert!(result.contains(part), "{day}_{kind}: {result}");
                }
            }
        }
    }

    #[test]
    fn weekdays_are_relative_to_the_given_moment() {
        for (day, weekday, short, japanese) in [
            ("YESTERDAY", "日", "週日", "日曜日"),
            ("TODAY", "一", "週一", "月曜日"),
            ("TOMORROW", "二", "週二", "火曜日"),
        ] {
            let name = |kind: &str| expand_macro_named(&format!("DATE_{day}{kind}"));
            assert_eq!(name("_WEEKDAY"), format!("星期{weekday}"));
            assert_eq!(name("2_WEEKDAY"), format!("禮拜{weekday}"));
            assert_eq!(name("_WEEKDAY_SHORT"), short);
            assert_eq!(name("_WEEKDAY_JAPANESE"), japanese);
        }
    }

    #[test]
    fn years_are_relative_to_the_given_moment() {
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
            .map(|kind| expand_macro_named(&format!("{year}_YEAR_{kind}")));
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn unknown_text_is_not_parsed_as_a_macro() {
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
    fn years_are_named_by_the_sexagenary_cycle() {
        for (year, stem_branch, zodiac) in [
            (1984, "甲子", "木鼠"),
            (2023, "癸卯", "水兔"),
            (2026, "丙午", "火馬"),
            (2043, "癸亥", "水豬"),
        ] {
            assert_eq!(sexagenary_name(year, &STEMS, &BRANCHES), stem_branch);
            assert_eq!(sexagenary_name(year, &ELEMENTS, &ANIMALS), zodiac);
        }
    }
}
