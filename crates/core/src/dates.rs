// SPDX-License-Identifier: Apache-2.0
//! Reads the round date, which is printed in the language of the browser that saved the file:
//! `Wednesday, 05 Mar 2025 (18:32)`, `Wednesday, Mar 05, 2025 (18:32)` and so on.

use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime};

const MONTHS: [&[&str]; 12] = [
    &["jan", "ene", "gen", "sty", "tammi", "led"],
    &["feb", "fev", "fév", "lut", "helmi", "úno"],
    &["mar", "mär", "mrz", "mrt", "maalis", "bře"],
    &["apr", "avr", "abr", "kwi", "huhti", "dub"],
    &["may", "mai", "maj", "mei", "mag", "touko", "kvě"],
    &["juin", "jun", "giu", "cze", "kesä", "čvn"],
    &["juil", "jul", "lug", "lip", "heinä", "čvc"],
    &["aug", "aoû", "ago", "sie", "elo", "srp"],
    &["sep", "set", "wrz", "syys", "zář"],
    &["oct", "okt", "out", "ott", "paź", "loka", "říj"],
    &["nov", "lis", "marras"],
    &["dec", "déc", "dez", "dic", "des", "gru", "joulu", "pro"],
];

fn month_from_word(word: &str) -> Option<u32> {
    let word = word.to_lowercase();
    // "marras" (Finnish November) must win over "mar".
    let mut best: Option<(usize, u32)> = None;
    for (i, names) in MONTHS.iter().enumerate() {
        for name in *names {
            if word.starts_with(name) && best.is_none_or(|(len, _)| name.len() > len) {
                best = Some((name.len(), i as u32 + 1));
            }
        }
    }
    best.map(|(_, m)| m)
}

pub fn parse_round_date(text: &str) -> Option<NaiveDateTime> {
    let text = text.trim().trim_start_matches('\'').trim();
    if let Some(iso) = parse_iso(text) {
        return Some(iso);
    }
    let (date_part, time) = match text.rfind('(') {
        Some(open) => {
            let inner = text[open + 1..].trim_end_matches(|c: char| c != ')');
            (&text[..open], parse_clock(inner)?)
        }
        None => (text, NaiveTime::MIN),
    };
    // The weekday comes first and can look like a month ("mardi"), so drop it.
    let date_part = match date_part.split_once([',', '、']) {
        Some((head, rest)) if !head.contains(|c: char| c.is_ascii_digit()) => rest,
        _ => date_part,
    };
    let mut year = None;
    let mut small = Vec::new();
    let mut month = None;
    let mut token = String::new();
    let flush = |t: &mut String, year: &mut Option<i32>, small: &mut Vec<u32>, month: &mut Option<u32>| {
        if let Ok(n) = t.parse::<u32>() {
            match t.len() {
                4 => *year = Some(n as i32),
                1 | 2 => small.push(n),
                _ => {}
            }
        } else if month.is_none() {
            *month = month_from_word(t);
        }
        t.clear();
    };
    for c in date_part.chars() {
        let same_kind = token.chars().last().is_none_or(|p| p.is_ascii_digit() == c.is_ascii_digit());
        if !same_kind || !(c.is_alphabetic() || c.is_ascii_digit()) {
            flush(&mut token, &mut year, &mut small, &mut month);
        }
        if c.is_alphabetic() || c.is_ascii_digit() {
            token.push(c);
        }
    }
    flush(&mut token, &mut year, &mut small, &mut month);
    let (month, day) = match (month, small.as_slice()) {
        (Some(m), [d, ..]) => (m, *d),
        // Numeric months are only unambiguous in year-first order, as in Japanese or Chinese.
        (None, [m, d]) if date_part.trim_start().starts_with(|c: char| c.is_ascii_digit()) => (*m, *d),
        _ => return None,
    };
    Some(NaiveDate::from_ymd_opt(year?, month, day)?.and_time(time))
}

fn parse_iso(text: &str) -> Option<NaiveDateTime> {
    let clean = text.trim_end_matches('Z').replace(' ', "T");
    for format in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"] {
        if let Ok(t) = NaiveDateTime::parse_from_str(&clean, format) {
            return Some(t);
        }
    }
    NaiveDate::parse_from_str(&clean, "%Y-%m-%d").ok().map(|d| d.and_time(NaiveTime::MIN))
}

/// Reads `18:32`, `18:32:05.123` or the spreadsheet-safe `'="18:32:05.123"`.
pub fn parse_clock(text: &str) -> Option<NaiveTime> {
    let clean: String = text.chars().filter(|c| c.is_ascii_digit() || matches!(c, ':' | '.')).collect();
    let mut parts = clean.split(':');
    let hour: u32 = parts.next()?.parse().ok()?;
    let minute: u32 = parts.next()?.parse().ok()?;
    let seconds: f64 = match parts.next() {
        Some(s) => s.parse().ok()?,
        None => 0.0,
    };
    // Some browsers print midnight as 24:00.
    let millis = (seconds * 1000.0).round() as u32;
    NaiveTime::from_hms_milli_opt(hour % 24, minute, (millis / 1000).min(59), millis % 1000)
}

/// The file gives a round start with a date, and shots with only a clock time.
/// A shot well before the start clock belongs to the next day.
pub fn shot_moment(start: NaiveDateTime, clock: Option<NaiveTime>) -> NaiveDateTime {
    let Some(clock) = clock else { return start };
    let same_day = start.date().and_time(clock);
    if same_day + chrono::Duration::hours(2) < start {
        same_day.checked_add_days(Days::new(1)).unwrap_or(same_day)
    } else {
        same_day
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, min, 0).unwrap()
    }

    #[test]
    fn reads_dates_from_many_browser_languages() {
        let want = at(2025, 3, 5, 18, 32);
        for text in [
            "Wednesday, 05 Mar 2025 (18:32)",
            "Wednesday, Mar 05, 2025 (18:32)",
            "Mittwoch, 05. März 2025 (18:32)",
            "mercredi, 05 mars 2025 (18:32)",
            "miércoles, 05 mar 2025 (18:32)",
            "mercoledì, 05 mar 2025 (18:32)",
            "woensdag, 05 mrt 2025 (18:32)",
            "水曜日, 2025年3月05日 (18:32)",
            "2025-03-05 18:32",
        ] {
            assert_eq!(parse_round_date(text), Some(want), "{text}");
        }
        assert_eq!(parse_round_date("mardi, 04 févr. 2025 (07:05)"), Some(at(2025, 2, 4, 7, 5)));
        assert_eq!(parse_round_date("lauantai, 08. marrask. 2025 (09:00)"), Some(at(2025, 11, 8, 9, 0)));
        assert_eq!(parse_round_date("Sunday, 01 Jun 2025 (24:10)"), Some(at(2025, 6, 1, 0, 10)));
        assert_eq!(parse_round_date("yesterday"), None);
        assert_eq!(parse_round_date("Friday, 31 Feb 2025 (10:00)"), None);
    }

    #[test]
    fn reads_spreadsheet_safe_clock() {
        let want = NaiveTime::from_hms_milli_opt(18, 32, 5, 123).unwrap();
        assert_eq!(parse_clock("'=\"18:32:05.123\""), Some(want));
        assert_eq!(parse_clock("18:32:05.123"), Some(want));
        assert_eq!(parse_clock(""), None);
    }

    #[test]
    fn a_round_can_cross_midnight() {
        let start = at(2025, 3, 5, 23, 30);
        let t = |h, m| NaiveTime::from_hms_opt(h, m, 0);
        assert_eq!(shot_moment(start, t(0, 10)), at(2025, 3, 6, 0, 10));
        assert_eq!(shot_moment(start, t(23, 29)), at(2025, 3, 5, 23, 29));
        assert_eq!(shot_moment(start, None), start);
    }
}
