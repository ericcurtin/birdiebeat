// SPDX-License-Identifier: Apache-2.0
//! Reads the shots file a player downloads from the GSPro portal.

use crate::{
    dates::{parse_clock, parse_round_date, shot_moment},
    number::parse_measure,
    Club, Dimension, Measure, Shot,
};
use std::collections::{BTreeMap, HashSet};

const MAX_BYTES: usize = 200 * 1024 * 1024;
const YARDS_PER_METRE: f64 = 1.0 / 0.9144;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ImportError {
    #[error("This file is empty.")]
    Empty,
    #[error("This file is too large to be a shots export.")]
    TooLarge,
    #[error("This is not a text file. Choose the CSV file you downloaded, not a spreadsheet or archive.")]
    NotText,
    #[error("This does not look like a shots export. It has no \"{0}\" column.")]
    MissingColumn(&'static str),
    #[error("The file has the right columns but no shots.")]
    NoShots,
    #[error("None of the {0} rows could be read. Their dates or keys are in a form BirdieBeat does not know.")]
    AllRowsBad(usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parsed {
    pub shots: Vec<Shot>,
    /// Rows left out because they had no key or no readable date.
    pub skipped: usize,
    pub unknown_columns: Vec<String>,
}

#[derive(Clone, Copy)]
struct Column {
    measure: Measure,
    factor: f64,
}

/// Works out what a measure column holds and how to convert it to yards or mph.
pub fn conversion(measure: Measure, unit: &str) -> f64 {
    let unit: String = unit.chars().filter(|c| !c.is_whitespace() && *c != '.').flat_map(char::to_lowercase).collect();
    match measure.dimension() {
        Dimension::Distance => match unit.as_str() {
            "m" | "metres" | "meters" | "metre" | "meter" => YARDS_PER_METRE,
            "ft" | "feet" => 1.0 / 3.0,
            _ => 1.0,
        },
        Dimension::Speed => match unit.as_str() {
            "kph" | "km/h" | "kmh" => 0.621_371,
            "m/s" | "mps" | "ms" => 2.236_936,
            _ => 1.0,
        },
        Dimension::Other => 1.0,
    }
}

fn split_header(header: &str) -> (&str, &str) {
    match header.rsplit_once('(') {
        Some((name, unit)) => (name.trim(), unit.trim().trim_end_matches(')')),
        None => (header.trim(), ""),
    }
}

fn plain(cell: &str) -> &str {
    let cell = cell.trim();
    match cell.strip_prefix('\'') {
        Some(rest) if rest.starts_with(['=', '+', '-', '@', '\t', '\r']) => rest.trim(),
        _ => cell,
    }
}

pub fn parse_csv(bytes: &[u8]) -> Result<Parsed, ImportError> {
    if bytes.len() > MAX_BYTES {
        return Err(ImportError::TooLarge);
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    if bytes.contains(&0) {
        return Err(ImportError::NotText);
    }
    let text = String::from_utf8_lossy(bytes);
    let Some(first_line) = text.lines().find(|l| !l.trim().is_empty()) else {
        return Err(ImportError::Empty);
    };
    // Spreadsheets in some countries save with semicolons and decimal commas.
    let count = |c: char| first_line.matches(c).count();
    let delimiter = if count(';') > count(',') {
        b';'
    } else if count('\t') > count(',') {
        b'\t'
    } else {
        b','
    };
    let decimal_comma = delimiter == b';';

    let mut reader =
        csv::ReaderBuilder::new().delimiter(delimiter).flexible(true).has_headers(true).from_reader(text.as_bytes());
    let headers = reader.headers().map_err(|_| ImportError::NotText)?.clone();

    let find = |name: &str| headers.iter().position(|h| split_header(h).0.eq_ignore_ascii_case(name));
    let key_col = find("Shot Key").ok_or(ImportError::MissingColumn("Shot Key"))?;
    let date_col = find("Round Date").ok_or(ImportError::MissingColumn("Round Date"))?;
    let club_col = find("Club Name").ok_or(ImportError::MissingColumn("Club Name"))?;
    let course_col = find("Course Name");
    let time_col = find("Shot Time");
    let hole_col = find("Hole");
    let hole_shot_col = find("Shot Number");
    let number_col = find("Global Shot Number");

    let fixed: HashSet<usize> =
        [Some(key_col), Some(date_col), Some(club_col), course_col, time_col, hole_col, hole_shot_col, number_col]
            .into_iter()
            .flatten()
            .collect();
    let mut columns: Vec<(usize, Column)> = Vec::new();
    let mut unknown_columns = Vec::new();
    for (i, header) in headers.iter().enumerate().filter(|(i, _)| !fixed.contains(i)) {
        let (name, unit) = split_header(header);
        match Measure::from_name(name) {
            Some(measure) => columns.push((i, Column { measure, factor: conversion(measure, unit) })),
            None if !header.trim().is_empty() => unknown_columns.push(header.trim().to_string()),
            None => {}
        }
    }

    let mut parsed = Parsed { unknown_columns, ..Default::default() };
    let mut seen = HashSet::new();
    let mut rows = 0;
    for record in reader.records() {
        rows += 1;
        let Ok(record) = record else {
            parsed.skipped += 1;
            continue;
        };
        let cell = |col: Option<usize>| col.and_then(|c| record.get(c)).map(plain).filter(|s| !s.is_empty());
        let (Some(key), Some(start)) = (cell(Some(key_col)), cell(Some(date_col)).and_then(parse_round_date)) else {
            parsed.skipped += 1;
            continue;
        };
        if !seen.insert(key.to_string()) {
            continue;
        }
        let course = cell(course_col).map(str::to_string);
        let mut values = BTreeMap::new();
        for (i, column) in &columns {
            let Some(value) = record.get(*i).and_then(|c| parse_measure(c, decimal_comma)) else { continue };
            if value == 0.0 && column.measure.zero_means_missing() {
                continue;
            }
            values.insert(column.measure, value * column.factor);
        }
        parsed.shots.push(Shot {
            key: key.to_string(),
            session: Shot::session_id(start, course.as_deref()),
            start,
            course,
            at: shot_moment(start, cell(time_col).and_then(parse_clock)),
            hole: cell(hole_col).and_then(|c| c.parse().ok()),
            hole_shot: cell(hole_shot_col).and_then(|c| c.parse().ok()),
            number: cell(number_col).and_then(|c| c.parse().ok()),
            club: Club::parse(cell(Some(club_col)).unwrap_or("")).name,
            values,
        });
    }
    if rows == 0 {
        return Err(ImportError::NoShots);
    }
    if parsed.shots.is_empty() {
        return Err(ImportError::AllRowsBad(rows));
    }
    Ok(parsed)
}
