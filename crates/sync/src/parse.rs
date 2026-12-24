// SPDX-License-Identifier: Apache-2.0
//! Reads the portal's replies. Fields can be missing, or numbers can arrive as text.

use crate::SyncError;
use birdiebeat_core::{import::conversion, Club, Library, Measure, RoundScore, Shot, StrokesGained};
use chrono::{Local, NaiveDateTime, TimeZone, Timelike, Utc};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Round {
    pub score: RoundScore,
}

impl Round {
    /// The id this round has when it came from a file.
    pub fn session(&self) -> String {
        Shot::session_id(self.score.start, Some(&self.score.course))
    }

    /// Already fetched, or imported from a file. A stored score counts too, because practice shots
    /// carry no course name and some rounds have no shots at all.
    pub fn is_stored(&self, library: &Library) -> bool {
        let session = self.session();
        library.scores.iter().any(|s| s.key == self.score.key) || library.shots.iter().any(|s| s.session == session)
    }
}

pub fn form_token(html: &str) -> Option<String> {
    let at = html.find("name=\"__RequestVerificationToken\"")?;
    let tag = &html[html[..at].rfind('<')?..];
    attribute(&tag[..tag.find('>')?], "value")
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let rest = &tag[tag.find(&format!("{name}=\""))? + name.len() + 2..];
    Some(rest[..rest.find('"')?].replace("&amp;", "&"))
}

pub fn selected_player(html: &str) -> Option<String> {
    let rest = &html[html.find("selectedPlayer =")? + 16..];
    let rest = &rest[rest.find(['"', '\''])? + 1..];
    let id = &rest[..rest.find(['"', '\''])?];
    (id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')).then(|| id.to_string())
}

fn number(row: &Value, key: &str) -> Option<f64> {
    match row.get(key)? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
    .filter(|v| v.is_finite())
}

fn string(row: &Value, key: &str) -> Option<String> {
    match row.get(key)? {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn rows<'a>(reply: &'a Value, key: &str) -> &'a [Value] {
    reply.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

/// Portal times are UTC, with or without a zone. The app keeps local time, as the file does.
fn moment(row: &Value, key: &str) -> Option<NaiveDateTime> {
    let text = string(row, key)?;
    let utc = match chrono::DateTime::parse_from_rfc3339(&text) {
        Ok(t) => t.naive_utc(),
        Err(_) => NaiveDateTime::parse_from_str(&text.replace(' ', "T"), "%Y-%m-%dT%H:%M:%S%.f").ok()?,
    };
    Some(Utc.from_utc_datetime(&utc).with_timezone(&Local).naive_local())
}

fn to_minute(t: NaiveDateTime) -> NaiveDateTime {
    t.with_second(0).and_then(|t| t.with_nanosecond(0)).unwrap_or(t)
}

pub fn rounds(reply: &Value) -> Result<Vec<Round>, SyncError> {
    let list = reply.get("Rounds_Rounds").and_then(Value::as_array).ok_or(SyncError::Unexpected)?;
    let find = |table: &str, key: &str| {
        rows(reply, table).iter().find(|r| string(r, "roundKeyPlayerKey").as_deref() == Some(key))
    };
    let mut out = Vec::new();
    for row in list {
        let (Some(key), Some(start)) = (string(row, "roundKeyPlayerKey"), moment(row, "roundBegin")) else { continue };
        let stats = find("RoundScores", &key);
        let tally = |name: &str| stats.and_then(|s| number(s, name)).unwrap_or(0.0).max(0.0) as u32;
        let share = |name: &str| stats.and_then(|s| number(s, name)).map(|p| p.clamp(0.0, 100.0));
        let whole = |name: &str| number(row, name).map(|v| v as i32);
        let gained = find("RoundStrokesGained", &key).map(|g| {
            let v = |name: &str| number(g, name).unwrap_or(0.0);
            StrokesGained {
                tee: v("tee"),
                approach: v("approach"),
                around: v("around"),
                putting: v("putting"),
                total: v("total"),
            }
        });
        out.push(Round {
            score: RoundScore {
                start: to_minute(start),
                course: string(row, "courseName").unwrap_or_else(|| "Unnamed course".into()),
                round_type: string(row, "roundType").unwrap_or_default(),
                holes: number(row, "holeCount").map(|n| n as u16),
                par: whole("par"),
                total: whole("total").filter(|t| *t > 0),
                net: whole("net"),
                putts: stats.and_then(|s| number(s, "puttsValue")).filter(|p| *p > 0.0),
                fairways_pct: share("fairwaysValuePercent"),
                greens_pct: share("greensValuePercent"),
                eagles: tally("eagle") + tally("albatross"),
                birdies: tally("birdie"),
                pars: tally("par"),
                bogeys: tally("bogey"),
                doubles: tally("doubleBogey"),
                others: tally("other"),
                // All zeros is how the portal shows "not calculated".
                gained: gained.filter(|g| *g != StrokesGained::default()),
                handicap: find("PlayerHandicaps", &key).and_then(|h| number(h, "postRoundHandicap")),
                key,
            },
        });
    }
    Ok(out)
}

/// Each row holds one measure of one shot. Values are already in the player's display units.
pub fn shots(reply: &Value) -> Result<Vec<Shot>, SyncError> {
    let list = reply.get("PlayerShotMeasures").and_then(Value::as_array).ok_or(SyncError::Unexpected)?;
    let units = reply.get("Units").cloned().unwrap_or_default();
    let unit = |m: Measure| match m.dimension() {
        birdiebeat_core::Dimension::Speed => string(&units, "speedUoM").unwrap_or_default(),
        birdiebeat_core::Dimension::Distance => string(&units, "distanceUoM").unwrap_or_default(),
        birdiebeat_core::Dimension::Other => String::new(),
    };
    let mut shots: BTreeMap<String, Shot> = BTreeMap::new();
    for row in list {
        let (Some(key), Some(start)) = (string(row, "shotKey"), moment(row, "roundBegin")) else { continue };
        let shot = shots.entry(key.clone()).or_insert_with(|| {
            let on_course = row.get("isRoundTypeRound").and_then(Value::as_bool).unwrap_or(false);
            let start = to_minute(start);
            let course = string(row, "courseName").filter(|_| on_course);
            let whole = |name: &str| number(row, name).filter(|v| *v > 0.0);
            Shot {
                key,
                session: Shot::session_id(start, course.as_deref()),
                start,
                at: moment(row, "dateCreated").unwrap_or(start),
                hole: whole("hole").filter(|_| on_course).map(|v| v as u16),
                hole_shot: whole("holeShot").filter(|_| on_course).map(|v| v as u16),
                number: whole("globalShotNumber").map(|v| v as u32),
                club: Club::parse(&string(row, "clubName").unwrap_or_default()).name,
                values: BTreeMap::new(),
                course,
            }
        });
        let measure = string(row, "measure").and_then(|m| Measure::from_name(&m));
        if let (Some(measure), Some(value)) = (measure, number(row, "value")) {
            if value != 0.0 || !measure.zero_means_missing() {
                shot.values.insert(measure, value * conversion(measure, &unit(measure)));
            }
        }
    }
    Ok(shots.into_values().collect())
}
