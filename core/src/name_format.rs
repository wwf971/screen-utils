//! The pattern of the name a capture is saved under (doc/scap_core.md#the-file-name-pattern): a text
//! with values in `${…}`, read at the time the capture was taken in the zone the person chose. The time,
//! its tokens and the zone are rust-common's `common-time-pattern`; the values of a capture are here:
//!
//! ```text
//! ${date:YYYYMMDD_HHmmss}   the time (YYYY MM DD HH mm ss SSS SS Z ZZ, … : common-time-pattern)
//! ${zone}                   the zone, short: +09 (+0530 where it has minutes)
//! ${n}  ${n:4}              the number of the capture (at least 4 digits)
//! ${width}  ${height}       its size in pixels
//! ${mode}                   region, screen, window, record, file, paste
//! $$                        a $
//! ```
//!
//! Everything outside `${…}` stands as it is written. `${date:YYYYMMDD_HHmmssSS}${zone}` gives
//! `20261212_02252200+09`. What a file name cannot hold (`\ / : * ? " < > |`) becomes `_`.
//!
//! A format of the first versions (bare tokens: `YYYYmmdd_HHMMSSffZZ`, `{n}`, `[text]`) is read once
//! and written in this syntax (`format_upgrade`).

use chrono::{DateTime, Utc};
use serde_json::{Value, json};

use common_time_pattern::{Part, part_text, pattern_parse};
pub use common_time_pattern::{Zone, time_parse, time_text, zone_name_list};

use crate::error::Result;

pub const FORMAT_DEFAULT: &str = "${date:YYYYMMDD_HHmmssSS}${zone}";

/// the values of a capture a pattern may name, besides the time
fn value_check(name: &str, spec: Option<&str>) -> common_error::Result<()> {
    let spec = spec.map(str::trim).filter(|spec| !spec.is_empty());
    match name {
        "n" | "number" => match spec {
            None => Ok(()),
            Some(digits) => digits.parse::<usize>().ok().filter(|width| (1..=9).contains(width)).map(|_| ()).ok_or_else(|| common_error::invalid(format!("${{{name}:{digits}}}: the digits of a number are 1 to 9"))),
        },
        "width" | "w" | "height" | "h" | "mode" if spec.is_none() => Ok(()),
        _ => Err(common_error::invalid(format!("${{{name}{}}} is not known: ${{date:YYYYMMDD_HHmmss}}, ${{zone}}, ${{n}}, ${{n:4}}, ${{width}}, ${{height}}, ${{mode}}", spec.map(|spec| format!(":{spec}")).unwrap_or_default()))),
    }
}

/// what a pattern says, part by part; a `${` left open or a value not known is refused
pub fn format_parse(format: &str) -> Result<Vec<Part>> {
    Ok(pattern_parse(format, value_check)?)
}

/// what the values other than the time stand for
#[derive(Debug, Clone, Default)]
pub struct NameVars {
    pub number: u64,
    pub width: u32,
    pub height: u32,
    pub mode: String,
}

fn value_text(vars: &NameVars) -> impl Fn(&str, Option<&str>) -> String + '_ {
    move |name, spec| match name {
        "n" | "number" => format!("{:0width$}", vars.number, width = spec.and_then(|spec| spec.trim().parse().ok()).unwrap_or(1)),
        "width" | "w" => vars.width.to_string(),
        "height" | "h" => vars.height.to_string(),
        _ => vars.mode.clone(),
    }
}

/// a text made a file name: what a file system refuses becomes `_`, no dot or space at its end
pub fn name_clean(text: &str) -> String {
    common_time_pattern::file_name_clean(text, "capture")
}

/// the name (without its extension) a capture taken at `time` is saved under
pub fn name_of(format: &str, zone: &Zone, time: DateTime<Utc>, vars: &NameVars) -> Result<String> {
    let part_list = format_parse(format)?;
    Ok(name_clean(&common_time_pattern::pattern_text(&part_list, zone, time, &value_text(vars))))
}

/// a pattern explained to whoever types it: its parts with what each gives now, and the whole name
pub fn format_explain(format: &str, zone: &Zone, time: DateTime<Utc>, vars: &NameVars) -> Result<Value> {
    let part_list = format_parse(format)?;
    let at = zone.at(time);
    let value = value_text(vars);
    let part_view: Vec<Value> = part_list
        .iter()
        .map(|part| {
            let (kind, written) = match part {
                Part::Text(text) => ("text", text.clone()),
                Part::Date { written, .. } | Part::Zone { written } => ("time", written.clone()),
                Part::Value { written, name, .. } => (if name == "n" || name == "number" { "number" } else { "var" }, written.clone()),
            };
            json!({ "kind": kind, "written": written, "text": part_text(part, &at, &value) })
        })
        .collect();
    let whole: String = part_list.iter().map(|part| part_text(part, &at, &value)).collect();
    Ok(json!({ "partList": part_view, "name": name_clean(&whole), "time": time_text(&at) }))
}

// ---- the format of the first versions ------------------------------------------------------------

/// a part of a format of the first versions: a token of the time, `{n}`, `{w}`, `{h}`, `{mode}`, text
#[derive(Debug, Clone, PartialEq)]
enum LegacyPart {
    Text(String),
    Time(&'static str),
    Number(usize),
    Var(&'static str),
}

const LEGACY_TIME_TOKEN_LIST: [&str; 11] = ["YYYY", "ZZZZ", "fff", "YY", "mm", "dd", "HH", "MM", "SS", "ff", "ZZ"];

fn legacy_parse(format: &str) -> Option<Vec<LegacyPart>> {
    let mut part_list: Vec<LegacyPart> = Vec::new();
    let text_push = |part_list: &mut Vec<LegacyPart>, text: &str| {
        if let Some(LegacyPart::Text(last)) = part_list.last_mut() {
            last.push_str(text);
        } else {
            part_list.push(LegacyPart::Text(text.to_string()));
        }
    };
    let mut rest = format;
    'scan: while let Some(first) = rest.chars().next() {
        if first == '[' {
            let end = rest.find(']')?;
            text_push(&mut part_list, &rest[1..end]);
            rest = &rest[end + 1..];
            continue;
        }
        if first == '{' {
            let end = rest.find('}')?;
            let said = rest[1..end].trim();
            let (name, width) = said.split_once(':').map(|(name, width)| (name.trim(), width.trim())).unwrap_or((said, ""));
            part_list.push(match name {
                "n" => LegacyPart::Number(if width.is_empty() { 1 } else { width.parse::<usize>().ok().filter(|width| (1..=9).contains(width))? }),
                "w" => LegacyPart::Var("width"),
                "h" => LegacyPart::Var("height"),
                "mode" => LegacyPart::Var("mode"),
                _ => return None,
            });
            rest = &rest[end + 1..];
            continue;
        }
        for token in LEGACY_TIME_TOKEN_LIST {
            if rest.starts_with(token) {
                part_list.push(LegacyPart::Time(token));
                rest = &rest[token.len()..];
                continue 'scan;
            }
        }
        text_push(&mut part_list, &rest[..first.len_utf8()]);
        rest = &rest[first.len_utf8()..];
    }
    Some(part_list)
}

/// A format of the first versions (bare tokens, `YYYYmmdd_HHMMSSffZZ`) written in this syntax
/// (`${date:YYYYMMDD_HHmmssSS}${zone}`); None when it is one of this syntax already (it holds `${`), holds
/// no token of the old one, or cannot be read. The tokens of the time side by side, with what stands
/// between them that is no letter, become one `${date:…}`; `ZZ` becomes `${zone}`.
pub fn format_upgrade(format: &str) -> Option<String> {
    if format.contains("${") {
        return None;
    }
    let part_list = legacy_parse(format)?;
    if !part_list.iter().any(|part| !matches!(part, LegacyPart::Text(_))) {
        return None;
    }
    fn date_token(token: &str) -> &str {
        match token {
        "mm" => "MM",
        "dd" => "DD",
        "MM" => "mm",
        "SS" => "ss",
        "ff" => "SS",
        "fff" => "SSS",
        "ZZZZ" => "ZZ",
        other => other,
        }
    }
    let escape = |text: &str| text.replace('$', "$$");
    let mut out = String::new();
    let mut date = String::new();
    // the text after a token of the time, held until it is known whether another token follows
    let mut held = String::new();
    let date_close = |out: &mut String, date: &mut String, held: &mut String| {
        if !date.is_empty() {
            out.push_str(&format!("${{date:{date}}}"));
            date.clear();
        }
        out.push_str(&escape(held));
        held.clear();
    };
    for part in &part_list {
        match part {
            LegacyPart::Time("ZZ") => {
                date_close(&mut out, &mut date, &mut held);
                out.push_str("${zone}");
            }
            LegacyPart::Time(token) => {
                if !date.is_empty() {
                    date.push_str(&held);
                    held.clear();
                } else {
                    out.push_str(&escape(&held));
                    held.clear();
                }
                date.push_str(date_token(token));
            }
            LegacyPart::Text(text) => {
                // what is no letter stays inside the time; a word ends it
                if !date.is_empty() && held.is_empty() && !text.chars().any(|one| one.is_alphabetic() || one == '[' || one == ']') {
                    held.push_str(text);
                } else {
                    date_close(&mut out, &mut date, &mut held);
                    out.push_str(&escape(text));
                }
            }
            LegacyPart::Number(width) => {
                date_close(&mut out, &mut date, &mut held);
                out.push_str(&if *width == 1 { "${n}".to_string() } else { format!("${{n:{width}}}") });
            }
            LegacyPart::Var(name) => {
                date_close(&mut out, &mut date, &mut held);
                out.push_str(&format!("${{{name}}}"));
            }
        }
    }
    date_close(&mut out, &mut date, &mut held);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use common_time_pattern::{date_text, zone_text};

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
        assert_eq!(name_of("${date:YYYY-MM-DD HH.mm.ss.SSS ZZ}", &Zone::Utc, time, &NameVars::default()).unwrap(), "2026-12-11 17.25.22.119 +0000");
        assert_eq!(name_of("${date:YYMMDD_HHmm}${zone}", &Zone::parse("+05:30").unwrap(), time, &NameVars::default()).unwrap(), "261211_2255+0530");
        assert_eq!(name_of("${date:HH} ${zone}", &Zone::parse("America/New_York").unwrap(), time, &NameVars::default()).unwrap(), "12 -05");
        // a named zone follows its summer time
        assert_eq!(name_of("${date:HH} ${zone}", &Zone::parse("America/New_York").unwrap(), at("2026-07-01T12:00:00+00:00"), &NameVars::default()).unwrap(), "08 -04");
        // Z as +09:00 (its colon made _ in a file name)
        assert_eq!(name_of("${date:Z}", &Zone::Fixed(9 * 3600), time, &NameVars::default()).unwrap(), "+09_00");
    }

    #[test]
    fn values_stand_in_dollar_braces_and_the_rest_as_written() {
        let time = at("2026-01-02T15:04:05.670+00:00");
        let vars = NameVars { number: 7, width: 800, height: 600, mode: "region".to_string() };
        assert_eq!(name_of("off_${n:4}_${width}x${height}_${mode}_${date:SS}", &Zone::Utc, time, &vars).unwrap(), "off_0007_800x600_region_67");
        assert_eq!(name_of("Shot ${n} YYYY", &Zone::Utc, time, &vars).unwrap(), "Shot 7 YYYY");
        assert_eq!(name_of("${date}", &Zone::Utc, time, &vars).unwrap(), "20260102_150405");
        assert_eq!(name_of("${date:D.M.YY h A [at] m}", &Zone::Utc, time, &vars).unwrap(), "2.1.26 3 PM at 4");
        assert_eq!(name_of("cost $$5 $x", &Zone::Utc, time, &vars).unwrap(), "cost $5 $x");
    }

    #[test]
    fn a_format_of_the_first_versions_is_written_in_this_syntax() {
        assert_eq!(format_upgrade("YYYYmmdd_HHMMSSffZZ").as_deref(), Some(FORMAT_DEFAULT));
        assert_eq!(format_upgrade("[off]_{n:4}_{w}x{h}_{mode}_ff").as_deref(), Some("off_${n:4}_${width}x${height}_${mode}_${date:SS}"));
        assert_eq!(format_upgrade("YYYY-mm-dd HH.MM.SS.fff ZZZZ").as_deref(), Some("${date:YYYY-MM-DD HH.mm.ss.SSS ZZ}"));
        assert_eq!(format_upgrade("Shot {n} at HH").as_deref(), Some("Shot ${n} at ${date:HH}"));
        // one of this syntax, or one with no token, is left as it is
        assert_eq!(format_upgrade(FORMAT_DEFAULT), None);
        assert_eq!(format_upgrade("notes"), None);
        // the same name either way
        let time = at("2026-12-12T02:25:22.004+09:00");
        for old in ["YYYYmmdd_HHMMSSffZZ", "YYYY-mm-dd HH.MM.SS.fff ZZZZ", "[off]_{n:4}_{w}x{h}_{mode}_ff"] {
            let vars = NameVars { number: 7, width: 800, height: 600, mode: "region".to_string() };
            let upgraded = format_upgrade(old).unwrap();
            assert_eq!(name_of(&upgraded, &Zone::Fixed(9 * 3600), time, &vars).unwrap(), legacy_name(old, time, &vars), "{old} -> {upgraded}");
        }
    }

    /// a name as the first versions made it, for the test above
    fn legacy_name(format: &str, time: DateTime<Utc>, vars: &NameVars) -> String {
        let at = Zone::Fixed(9 * 3600).at(time);
        let text: String = legacy_parse(format).unwrap().iter().map(|part| match part {
            LegacyPart::Text(text) => text.clone(),
            LegacyPart::Time(token) => match *token {
                "YYYY" => date_text("YYYY", &at), "YY" => date_text("YY", &at), "mm" => date_text("MM", &at), "dd" => date_text("DD", &at),
                "HH" => date_text("HH", &at), "MM" => date_text("mm", &at), "SS" => date_text("ss", &at), "ff" => date_text("SS", &at),
                "fff" => date_text("SSS", &at), "ZZ" => zone_text(at.offset().local_minus_utc(), false), _ => date_text("ZZ", &at),
            },
            LegacyPart::Number(width) => format!("{:0width$}", vars.number, width = *width),
            LegacyPart::Var("width") => vars.width.to_string(),
            LegacyPart::Var("height") => vars.height.to_string(),
            LegacyPart::Var(_) => vars.mode.clone(),
        }).collect();
        name_clean(&text)
    }

    #[test]
    fn what_a_file_name_cannot_hold_is_replaced() {
        let time = at("2026-01-02T03:04:05+00:00");
        assert_eq!(name_of("${date:HH:mm/ss?}", &Zone::Utc, time, &NameVars::default()).unwrap(), "03_04_05_");
        assert_eq!(name_of("", &Zone::Utc, time, &NameVars::default()).unwrap(), "capture");
    }

    #[test]
    fn a_wrong_format_or_zone_is_refused() {
        assert!(format_parse("${x}").is_err());
        assert!(format_parse("${date:YYYY").is_err());
        assert!(format_parse("${date:[abc}").is_err());
        assert!(format_parse("${n:0}").is_err());
        assert!(Zone::parse("+25").is_err());
        assert!(Zone::parse("Nowhere/City").is_err());
        assert_eq!(Zone::parse("-0530").unwrap(), Zone::Fixed(-(5 * 3600 + 30 * 60)));
        assert_eq!(Zone::parse("+9").unwrap(), Zone::Fixed(9 * 3600));
        assert_eq!(Zone::parse("").unwrap(), Zone::Local);
    }
}
