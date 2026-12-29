//! Expands dictionary entries such as `MACRO@DATE_TODAY_SHORT` into the current
//! date, time or year.

use std::ffi::CStr;

use crate::icu::{Calendar, CalendarKind, DateFormat, Field, Style, ZoneName};

const PREFIX: &str = "MACRO@";

/// The locale decides both the calendar and the language.
const TAIWAN: &CStr = c"zh_Hant_TW";
const ROC: &CStr = c"zh_Hant_TW@calendar=roc";
const CHINESE: &CStr = c"zh_Hant_TW@calendar=chinese";
const JAPANESE: &CStr = c"ja_JP@calendar=japanese";

const YEAR: &str = "y";
const ERA_YEAR: &str = "Gy";
const WEEKDAY: &str = "EEEE";
const WEEKDAY_SHORT: &str = "E";

const STEMS: [&str; 10] = ["癸", "甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬"];
const BRANCHES: [&str; 12] = [
    "亥", "子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌",
];
const ELEMENTS: [&str; 10] = ["水", "木", "木", "火", "火", "土", "土", "金", "金", "水"];
const ANIMALS: [&str; 12] = [
    "豬", "鼠", "牛", "虎", "兔", "龍", "蛇", "馬", "羊", "猴", "雞", "狗",
];

/// Returns `None` if the text is not a known macro. A macro expands to an empty
/// text if ICU fails.
pub fn expand(text: &str) -> Option<String> {
    let name = text.strip_prefix(PREFIX)?;
    let result = match name {
        "TIME_NOW_SHORT" => time(Style::Short),
        "TIME_NOW_MEDIUM" => time(Style::Medium),
        "TIMEZONE_STANDARD" => zone(ZoneName::Standard),
        "TIMEZONE_GENERIC_SHORT" => zone(ZoneName::ShortStandard),
        _ => return expand_date(name).or_else(|| expand_year(name)),
    };
    Some(result.unwrap_or_default())
}

fn expand_date(name: &str) -> Option<String> {
    let (day, kind) = name.strip_prefix("DATE_")?.split_once('_')?;
    // The names ending in 2 use 禮拜 instead of 星期.
    let (day, colloquial) = match day.strip_suffix('2') {
        Some(day) => (day, true),
        None => (day, false),
    };
    let offset = match day {
        "YESTERDAY" => -1,
        "TODAY" => 0,
        "TOMORROW" => 1,
        _ => return None,
    };
    let result = match (kind, colloquial) {
        ("SHORT", false) => date(TAIWAN, offset, Style::Short),
        ("MEDIUM", false) => date(TAIWAN, offset, Style::Medium),
        ("MEDIUM_ROC", false) => date(ROC, offset, Style::Medium),
        ("MEDIUM_CHINESE", false) => date(CHINESE, offset, Style::Medium),
        ("MEDIUM_JAPANESE", false) => date(JAPANESE, offset, Style::Medium),
        ("WEEKDAY", false) => pattern(TAIWAN, Field::Date, offset, WEEKDAY),
        ("WEEKDAY", true) => pattern(TAIWAN, Field::Date, offset, WEEKDAY)
            .map(|weekday| weekday.replacen("星期", "禮拜", 1)),
        ("WEEKDAY_SHORT", false) => pattern(TAIWAN, Field::Date, offset, WEEKDAY_SHORT),
        ("WEEKDAY_JAPANESE", false) => pattern(JAPANESE, Field::Date, offset, WEEKDAY),
        _ => return None,
    };
    Some(result.unwrap_or_default())
}

fn expand_year(name: &str) -> Option<String> {
    let (year, kind) = name.split_once("_YEAR_")?;
    let offset = match year {
        "LAST" => -1,
        "THIS" => 0,
        "NEXT" => 1,
        _ => return None,
    };
    let result = match kind {
        "PLAIN" => pattern(TAIWAN, Field::Year, offset, YEAR),
        "PLAIN_WITH_ERA" => pattern(TAIWAN, Field::Year, offset, ERA_YEAR),
        "ROC" => pattern(ROC, Field::Year, offset, ERA_YEAR),
        "JAPANESE" => pattern(JAPANESE, Field::Year, offset, ERA_YEAR),
        "GANZHI" => current_year().map(|year| sexagenary(year + offset, &STEMS, &BRANCHES)),
        "CHINESE_ZODIAC" => {
            current_year().map(|year| sexagenary(year + offset, &ELEMENTS, &ANIMALS))
        }
        _ => return None,
    };
    Some(result.unwrap_or_default() + "年")
}

fn date(locale: &CStr, days: i32, style: Style) -> Option<String> {
    let mut calendar = Calendar::now(locale, CalendarKind::Default)?;
    calendar.add(Field::Date, days)?;
    DateFormat::with_styles(locale, style, Style::None)?.format(&calendar)
}

fn time(style: Style) -> Option<String> {
    let calendar = Calendar::now(TAIWAN, CalendarKind::Default)?;
    DateFormat::with_styles(TAIWAN, Style::None, style)?.format(&calendar)
}

fn pattern(locale: &CStr, field: Field, amount: i32, pattern: &str) -> Option<String> {
    let mut calendar = Calendar::now(locale, CalendarKind::Default)?;
    calendar.add(field, amount)?;
    DateFormat::with_pattern(locale, pattern)?.format(&calendar)
}

fn zone(kind: ZoneName) -> Option<String> {
    Calendar::now(TAIWAN, CalendarKind::Default)?.zone_name(kind, TAIWAN)
}

fn current_year() -> Option<i32> {
    Calendar::now(TAIWAN, CalendarKind::Gregorian)?.get(Field::Year)
}

/// Names a year of the 60-year cycle, in which 4 CE is the first year.
fn sexagenary(year: i32, first: &[&str; 10], second: &[&str; 12]) -> String {
    let position = (year - 3).rem_euclid(60) as usize;
    [first[position % 10], second[position % 12]].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAYS: [&str; 3] = ["YESTERDAY", "TODAY", "TOMORROW"];
    const YEARS: [&str; 3] = ["LAST", "THIS", "NEXT"];

    fn expanded(name: &str) -> String {
        expand(&format!("{PREFIX}{name}")).unwrap_or_else(|| panic!("unknown macro {name}"))
    }

    #[test]
    fn every_macro_expands() {
        for day in DAYS {
            for kind in [
                "_SHORT",
                "_MEDIUM",
                "_MEDIUM_ROC",
                "_MEDIUM_CHINESE",
                "_MEDIUM_JAPANESE",
                "_WEEKDAY",
                "2_WEEKDAY",
                "_WEEKDAY_SHORT",
                "_WEEKDAY_JAPANESE",
            ] {
                assert!(!expanded(&format!("DATE_{day}{kind}")).is_empty());
            }
            assert!(expanded(&format!("DATE_{day}_WEEKDAY")).starts_with("星期"));
            assert!(expanded(&format!("DATE_{day}2_WEEKDAY")).starts_with("禮拜"));
        }
        for year in YEARS {
            for kind in [
                "PLAIN",
                "PLAIN_WITH_ERA",
                "ROC",
                "JAPANESE",
                "GANZHI",
                "CHINESE_ZODIAC",
            ] {
                let result = expanded(&format!("{year}_YEAR_{kind}"));
                assert!(result.len() > "年".len() && result.ends_with('年'));
            }
            assert!(expanded(&format!("{year}_YEAR_ROC")).starts_with("民國"));
        }
        for name in [
            "TIME_NOW_SHORT",
            "TIME_NOW_MEDIUM",
            "TIMEZONE_STANDARD",
            "TIMEZONE_GENERIC_SHORT",
        ] {
            assert!(!expanded(name).is_empty());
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
            assert_eq!(expand(text), None, "{text}");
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
