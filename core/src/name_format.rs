//! The format of the name a capture is saved under (doc/scap_core.md#the-file-name-format): a text of
//! tokens, read at the time the capture was taken in the zone the person chose.
//!
//! ```text
//! YYYY  year            mm  month          dd  day
//! YY    year, 2 digits  HH  hour (00-23)   MM  minute        SS  second
//! ff    hundredths of a second             fff milliseconds
//! ZZ    the zone as +09 (+0530 where it has minutes)         ZZZZ  the zone as +0900
//! {n}   the number of the capture ({n:4}: at least 4 digits)
//! {w} {h}   its width and height in pixels      {mode}   region, screen, window, record
//! [text]    text as it is (a word holding letters of a token: [off], [summary])
//! ```
//!
//! `YYYYmmdd_HHMMSSffZZ` gives `20261212_02252200+09`. Everything else stands as it is written; what
//! a file name cannot hold (`\ / : * ? " < > |`) becomes `_`.

use chrono::{DateTime, Datelike, FixedOffset, Local, Offset, Timelike, Utc};
use serde_json::{Value, json};

use crate::error::{Result, invalid};

pub const FORMAT_DEFAULT: &str = "YYYYmmdd_HHMMSSffZZ";

/// the zone a time is written in
#[derive(Debug, Clone, PartialEq)]
pub enum Zone {
    /// the zone of the machine, as it is at that time
    Local,
    Utc,
    /// a fixed distance from UTC, in seconds
    Fixed(i32),
    /// a zone by its name (Asia/Tokyo): its distance from UTC as it is at that time
    Named(chrono_tz::Tz),
}

impl Zone {
    /// `local`, `UTC`, `+09`, `+09:00`, `-0530`, `Asia/Tokyo`
    pub fn parse(text: &str) -> Result<Zone> {
        let said = text.trim();
        if said.is_empty() || said.eq_ignore_ascii_case("local") {
            return Ok(Zone::Local);
        }
        if said.eq_ignore_ascii_case("utc") || said == "Z" {
            return Ok(Zone::Utc);
        }
        if let Some(sign) = said.chars().next().filter(|first| *first == '+' || *first == '-') {
            let digits: String = said[1..].chars().filter(|one| *one != ':').collect();
            if !digits.is_empty() && digits.len() <= 4 && digits.chars().all(|one| one.is_ascii_digit()) {
                let (hour, minute) = if digits.len() <= 2 { (digits.parse::<i32>().unwrap_or(0), 0) } else { (digits[..digits.len() - 2].parse::<i32>().unwrap_or(0), digits[digits.len() - 2..].parse::<i32>().unwrap_or(0)) };
                if hour <= 14 && minute < 60 {
                    let seconds = hour * 3600 + minute * 60;
                    return Ok(Zone::Fixed(if sign == '-' { -seconds } else { seconds }));
                }
            }
            return Err(invalid(format!("\"{said}\" is no distance from UTC: +09, +09:00, -0530")));
        }
        said.parse::<chrono_tz::Tz>().map(Zone::Named).map_err(|_| invalid(format!("\"{said}\" is no zone: local, UTC, a distance from UTC (+09:00) or a name (Asia/Tokyo)")))
    }

    /// the time in this zone, with its distance from UTC
    pub fn at(&self, time: DateTime<Utc>) -> DateTime<FixedOffset> {
        match self {
            Zone::Local => time.with_timezone(&Local).fixed_offset(),
            Zone::Utc => time.fixed_offset(),
            Zone::Fixed(seconds) => time.with_timezone(&FixedOffset::east_opt(*seconds).unwrap_or_else(|| Utc.fix())),
            Zone::Named(zone) => time.with_timezone(zone).fixed_offset(),
        }
    }
}

/// the zones a person may choose by name
pub fn zone_name_list() -> Vec<&'static str> {
    chrono_tz::TZ_VARIANTS.iter().map(|zone| zone.name()).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text(String),
    /// a token of the time: its letters as written
    Time(&'static str),
    /// `{n}`, `{n:4}`
    Number(usize),
    /// `{w}`, `{h}`, `{mode}`
    Var(&'static str),
}

const TIME_TOKEN_LIST: [&str; 11] = ["YYYY", "ZZZZ", "fff", "YY", "mm", "dd", "HH", "MM", "SS", "ff", "ZZ"];

/// what a format says, part by part; a brace or a bracket left open is refused
pub fn format_parse(format: &str) -> Result<Vec<Part>> {
    let mut part_list: Vec<Part> = Vec::new();
    let text_push = |part_list: &mut Vec<Part>, text: &str| {
        if let Some(Part::Text(last)) = part_list.last_mut() {
            last.push_str(text);
        } else {
            part_list.push(Part::Text(text.to_string()));
        }
    };
    let mut rest = format;
    'scan: while let Some(first) = rest.chars().next() {
        if first == '[' {
            let Some(end) = rest.find(']') else { return Err(invalid("a \"[\" of the format is not closed by \"]\"")) };
            text_push(&mut part_list, &rest[1..end]);
            rest = &rest[end + 1..];
            continue;
        }
        if first == '{' {
            let Some(end) = rest.find('}') else { return Err(invalid("a \"{\" of the format is not closed by \"}\"")) };
            let said = rest[1..end].trim();
            let (name, width) = said.split_once(':').map(|(name, width)| (name.trim(), width.trim())).unwrap_or((said, ""));
            let part = match name {
                "n" => Part::Number(if width.is_empty() { 1 } else { width.parse::<usize>().ok().filter(|width| (1..=9).contains(width)).ok_or_else(|| invalid(format!("{{n:{width}}}: the digits of a number are 1 to 9")))? }),
                "w" => Part::Var("w"),
                "h" => Part::Var("h"),
                "mode" => Part::Var("mode"),
                _ => return Err(invalid(format!("{{{said}}} is not known: {{n}}, {{n:4}}, {{w}}, {{h}}, {{mode}}"))),
            };
            part_list.push(part);
            rest = &rest[end + 1..];
            continue;
        }
        for token in TIME_TOKEN_LIST {
            if rest.starts_with(token) {
                part_list.push(Part::Time(token));
                rest = &rest[token.len()..];
                continue 'scan;
            }
        }
        text_push(&mut part_list, &rest[..first.len_utf8()]);
        rest = &rest[first.len_utf8()..];
    }
    Ok(part_list)
}

/// what the tokens other than the time stand for
#[derive(Debug, Clone, Default)]
pub struct NameVars {
    pub number: u64,
    pub width: u32,
    pub height: u32,
    pub mode: String,
}

fn zone_text(offset_seconds: i32, is_long: bool) -> String {
    let sign = if offset_seconds < 0 { '-' } else { '+' };
    let minutes_all = offset_seconds.abs() / 60;
    let (hour, minute) = (minutes_all / 60, minutes_all % 60);
    if is_long || minute != 0 { format!("{sign}{hour:02}{minute:02}") } else { format!("{sign}{hour:02}") }
}

fn part_text(part: &Part, time: &DateTime<FixedOffset>, vars: &NameVars) -> String {
    match part {
        Part::Text(text) => text.clone(),
        Part::Time(token) => match *token {
            "YYYY" => format!("{:04}", time.year()),
            "YY" => format!("{:02}", time.year().rem_euclid(100)),
            "mm" => format!("{:02}", time.month()),
            "dd" => format!("{:02}", time.day()),
            "HH" => format!("{:02}", time.hour()),
            "MM" => format!("{:02}", time.minute()),
            "SS" => format!("{:02}", time.second()),
            // a leap second is written as the last instant of its second
            "ff" => format!("{:02}", (time.timestamp_subsec_millis().min(999)) / 10),
            "fff" => format!("{:03}", time.timestamp_subsec_millis().min(999)),
            "ZZ" => zone_text(time.offset().local_minus_utc(), false),
            "ZZZZ" => zone_text(time.offset().local_minus_utc(), true),
            _ => String::new(),
        },
        Part::Number(width) => format!("{:0width$}", vars.number, width = *width),
        Part::Var("w") => vars.width.to_string(),
        Part::Var("h") => vars.height.to_string(),
        Part::Var(_) => vars.mode.clone(),
    }
}

/// a text made a file name: what a file system refuses becomes `_`, no dot or space at its end
pub fn name_clean(text: &str) -> String {
    let cleaned: String = text.chars().map(|one| if matches!(one, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || one.is_control() { '_' } else { one }).collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    if trimmed.is_empty() { "capture".to_string() } else { trimmed }
}

/// the name (without its extension) a capture taken at `time` is saved under
pub fn name_of(format: &str, zone: &Zone, time: DateTime<Utc>, vars: &NameVars) -> Result<String> {
    let part_list = format_parse(format)?;
    let at = zone.at(time);
    Ok(name_clean(&part_list.iter().map(|part| part_text(part, &at, vars)).collect::<String>()))
}

/// a format explained to whoever types it: its parts with what each gives now, and the whole name
pub fn format_explain(format: &str, zone: &Zone, time: DateTime<Utc>, vars: &NameVars) -> Result<Value> {
    let part_list = format_parse(format)?;
    let at = zone.at(time);
    let part_view: Vec<Value> = part_list
        .iter()
        .map(|part| {
            let (kind, written) = match part {
                Part::Text(text) => ("text", text.clone()),
                Part::Time(token) => ("time", token.to_string()),
                Part::Number(width) => ("number", if *width == 1 { "{n}".to_string() } else { format!("{{n:{width}}}") }),
                Part::Var(name) => ("var", format!("{{{name}}}")),
            };
            json!({ "kind": kind, "written": written, "text": part_text(part, &at, vars) })
        })
        .collect();
    Ok(json!({ "partList": part_view, "name": name_clean(&part_list.iter().map(|part| part_text(part, &at, vars)).collect::<String>()), "time": time_text(&at) }))
}

/// a time written with its zone, as every time the app keeps or shows: 2026-12-12T02:25:22.004+09:00
pub fn time_text(time: &DateTime<FixedOffset>) -> String {
    time.to_rfc3339_opts(chrono::SecondsFormat::Millis, false)
}

pub fn time_parse(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text).ok().map(|time| time.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        time_parse(text).unwrap()
    }

    #[test]
    fn the_default_format_gives_date_time_hundredths_and_zone() {
        let time = at("2026-12-12T02:25:22.004+09:00");
        let name = name_of(FORMAT_DEFAULT, &Zone::Fixed(9 * 3600), time, &NameVars::default()).unwrap();
        assert_eq!(name, "20261212_02252200+09");
    }

    #[test]
    fn a_zone_changes_the_date_and_its_own_text() {
        let time = at("2026-12-12T02:25:22.119+09:00");
        assert_eq!(name_of("YYYY-mm-dd HH.MM.SS.fff ZZZZ", &Zone::Utc, time, &NameVars::default()).unwrap(), "2026-12-11 17.25.22.119 +0000");
        assert_eq!(name_of("YYmmdd_HHMMZZ", &Zone::parse("+05:30").unwrap(), time, &NameVars::default()).unwrap(), "261211_2255+0530");
        assert_eq!(name_of("HH ZZ", &Zone::parse("America/New_York").unwrap(), time, &NameVars::default()).unwrap(), "12 -05");
        // a named zone follows its summer time
        assert_eq!(name_of("HH ZZ", &Zone::parse("America/New_York").unwrap(), at("2026-07-01T12:00:00+00:00"), &NameVars::default()).unwrap(), "08 -04");
    }

    #[test]
    fn brackets_keep_words_and_braces_name_values() {
        let time = at("2026-01-02T03:04:05.670+00:00");
        let vars = NameVars { number: 7, width: 800, height: 600, mode: "region".to_string() };
        assert_eq!(name_of("[off]_{n:4}_{w}x{h}_{mode}_ff", &Zone::Utc, time, &vars).unwrap(), "off_0007_800x600_region_67");
        assert_eq!(name_of("Shot {n}", &Zone::Utc, time, &vars).unwrap(), "Shot 7");
    }

    #[test]
    fn what_a_file_name_cannot_hold_is_replaced() {
        let time = at("2026-01-02T03:04:05+00:00");
        assert_eq!(name_of("HH:MM/SS?", &Zone::Utc, time, &NameVars::default()).unwrap(), "03_04_05_");
        assert_eq!(name_of("", &Zone::Utc, time, &NameVars::default()).unwrap(), "capture");
    }

    #[test]
    fn a_wrong_format_or_zone_is_refused() {
        assert!(format_parse("YYYY{x}").is_err());
        assert!(format_parse("YYYY[abc").is_err());
        assert!(format_parse("{n:0}").is_err());
        assert!(Zone::parse("+25").is_err());
        assert!(Zone::parse("Nowhere/City").is_err());
        assert_eq!(Zone::parse("-0530").unwrap(), Zone::Fixed(-(5 * 3600 + 30 * 60)));
        assert_eq!(Zone::parse("+9").unwrap(), Zone::Fixed(9 * 3600));
        assert_eq!(Zone::parse("").unwrap(), Zone::Local);
    }
}
