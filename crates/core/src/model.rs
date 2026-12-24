// SPDX-License-Identifier: Apache-2.0
use chrono::{Datelike, Days, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// A measured value. Distances are stored in yards, speeds in mph, angles in degrees.
/// Signed values are positive to the right, open, in-to-out and upwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    ClubSpeed,
    BallSpeed,
    Smash,
    Carry,
    Total,
    Offline,
    PeakHeight,
    BackSpin,
    SideSpin,
    SpinAxis,
    LaunchAngle,
    LaunchDirection,
    DescentAngle,
    AttackAngle,
    ClubPath,
    FaceToPath,
    FaceToTarget,
    DynamicLoft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    Distance,
    Speed,
    Other,
}

impl Measure {
    /// Matches a column or portal measure name, ignoring case, spaces and punctuation.
    pub fn from_name(name: &str) -> Option<Measure> {
        let key: String = name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        Some(match key.as_str() {
            "clubspeed" | "clubheadspeed" | "speedatimpact" => Measure::ClubSpeed,
            "ballspeed" => Measure::BallSpeed,
            "smash" | "smashfactor" => Measure::Smash,
            "carry" | "carrydist" | "carrydistance" => Measure::Carry,
            "total" | "totaldist" | "totaldistance" => Measure::Total,
            "offline" | "offlinedist" | "offlinedistance" => Measure::Offline,
            "peakheight" | "apex" | "maxheight" => Measure::PeakHeight,
            "backspin" => Measure::BackSpin,
            "sidespin" => Measure::SideSpin,
            "spinaxis" | "rawspinaxis" => Measure::SpinAxis,
            "vla" | "launchangle" | "verticallaunchangle" => Measure::LaunchAngle,
            "hla" | "launchdirection" | "horizontallaunchangle" => Measure::LaunchDirection,
            "descentangle" | "decent" | "descent" => Measure::DescentAngle,
            "clubaoa" | "aoa" | "attackangle" | "angleofattack" => Measure::AttackAngle,
            "clubpath" | "path" | "swingpath" => Measure::ClubPath,
            "facetopath" => Measure::FaceToPath,
            "facetotarget" | "faceangle" => Measure::FaceToTarget,
            "dynamicloft" | "loftatimpact" => Measure::DynamicLoft,
            _ => return None,
        })
    }

    pub fn dimension(self) -> Dimension {
        match self {
            Measure::Carry | Measure::Total | Measure::Offline | Measure::PeakHeight => Dimension::Distance,
            Measure::ClubSpeed | Measure::BallSpeed => Dimension::Speed,
            _ => Dimension::Other,
        }
    }

    /// The file prints a missing value as zero. For these measures zero cannot be a real reading,
    /// or is far more likely to mean "not measured", so it is dropped.
    pub fn zero_means_missing(self) -> bool {
        !matches!(self, Measure::Offline | Measure::SideSpin | Measure::SpinAxis | Measure::LaunchDirection)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub key: String,
    /// Local start time and course of the round, or of the practice session.
    pub session: String,
    pub start: NaiveDateTime,
    pub course: Option<String>,
    pub at: NaiveDateTime,
    pub hole: Option<u16>,
    pub hole_shot: Option<u16>,
    pub number: Option<u32>,
    pub club: String,
    pub values: BTreeMap<Measure, f64>,
}

impl Shot {
    pub fn get(&self, m: Measure) -> Option<f64> {
        self.values.get(&m).copied()
    }

    pub fn day(&self) -> NaiveDate {
        self.at.date()
    }

    pub fn smash(&self) -> Option<f64> {
        self.get(Measure::Smash).or_else(|| {
            let club = self.get(Measure::ClubSpeed)?;
            let ball = self.get(Measure::BallSpeed)?;
            (club > 0.0).then_some(ball / club)
        })
    }

    pub fn session_id(start: NaiveDateTime, course: Option<&str>) -> String {
        format!("{}|{}", start.format("%Y-%m-%dT%H:%M"), course.unwrap_or(""))
    }
}

/// Strokes gained for one round, as reported by the portal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StrokesGained {
    pub tee: f64,
    pub approach: f64,
    pub around: f64,
    pub putting: f64,
    pub total: f64,
}

/// Score data for one round. Only a sync can supply this; files never contain it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoundScore {
    pub key: String,
    pub start: NaiveDateTime,
    pub course: String,
    pub round_type: String,
    pub holes: Option<u16>,
    pub par: Option<i32>,
    pub total: Option<i32>,
    pub net: Option<i32>,
    pub putts: Option<f64>,
    pub fairways_pct: Option<f64>,
    pub greens_pct: Option<f64>,
    pub eagles: u32,
    pub birdies: u32,
    pub pars: u32,
    pub bogeys: u32,
    pub doubles: u32,
    pub others: u32,
    pub gained: Option<StrokesGained>,
    pub handicap: Option<f64>,
}

/// All imported data, sorted by time, one entry per shot key.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Library {
    pub shots: Vec<Shot>,
    pub scores: Vec<RoundScore>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MergeReport {
    pub added: usize,
    pub already_had: usize,
}

impl Library {
    pub fn is_empty(&self) -> bool {
        self.shots.is_empty()
    }

    /// Adds shots that are not stored yet. A shot key is never stored twice.
    pub fn merge(&mut self, incoming: Vec<Shot>) -> MergeReport {
        let mut index: HashMap<String, usize> =
            self.shots.iter().enumerate().map(|(i, s)| (s.key.clone(), i)).collect();
        let mut report = MergeReport::default();
        for shot in incoming {
            match index.get(&shot.key) {
                Some(&i) => {
                    report.already_had += 1;
                    // A later export can carry more columns; fill gaps, never overwrite.
                    for (m, v) in shot.values {
                        self.shots[i].values.entry(m).or_insert(v);
                    }
                }
                None => {
                    index.insert(shot.key.clone(), self.shots.len());
                    self.shots.push(shot);
                    report.added += 1;
                }
            }
        }
        self.shots.sort_by(|a, b| (a.at, a.number, &a.key).cmp(&(b.at, b.number, &b.key)));
        report
    }

    pub fn merge_scores(&mut self, incoming: Vec<RoundScore>) -> usize {
        let mut added = 0;
        for score in incoming {
            match self.scores.iter_mut().find(|s| s.key == score.key) {
                Some(old) => *old = score,
                None => {
                    self.scores.push(score);
                    added += 1;
                }
            }
        }
        self.scores.sort_by(|a, b| (a.start, &a.key).cmp(&(b.start, &b.key)));
        added
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goals {
    pub swings: u32,
    pub clean: u32,
    pub minutes: u32,
    pub days_per_week: u32,
}

impl Default for Goals {
    fn default() -> Self {
        Goals { swings: 60, clean: 30, minutes: 40, days_per_week: 2 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LengthUnit {
    #[default]
    Yards,
    Metres,
}

impl LengthUnit {
    pub fn from_yards(self, yards: f64) -> f64 {
        match self {
            LengthUnit::Yards => yards,
            LengthUnit::Metres => yards * 0.9144,
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            LengthUnit::Yards => "yd",
            LengthUnit::Metres => "m",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Goals and the day each set took effect, so changing a goal never rewrites the past.
    pub goals: BTreeMap<NaiveDate, Goals>,
    pub unit: LengthUnit,
    pub theme: Theme,
    pub sync_enabled: bool,
    pub sync_email: Option<String>,
    pub last_sync: Option<chrono::DateTime<chrono::Utc>>,
    /// Set when the portal asked for a longer break.
    pub sync_not_before: Option<chrono::DateTime<chrono::Utc>>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            goals: BTreeMap::new(),
            unit: LengthUnit::Yards,
            theme: Theme::System,
            sync_enabled: false,
            sync_email: None,
            last_sync: None,
            sync_not_before: None,
        }
    }
}

impl Settings {
    /// The goals in force on a day. Days before the first change use the first set.
    pub fn goals_on(&self, day: NaiveDate) -> Goals {
        self.goals.range(..=day).next_back().or_else(|| self.goals.iter().next()).map(|(_, g)| *g).unwrap_or_default()
    }

    pub fn set_goals(&mut self, today: NaiveDate, goals: Goals) {
        if self.goals.is_empty() {
            self.goals.insert(NaiveDate::MIN, Goals::default());
        }
        self.goals.insert(today, goals);
    }
}

/// Monday of the week a day belongs to.
pub fn week_of(day: NaiveDate) -> NaiveDate {
    day.checked_sub_days(Days::new(day.weekday().num_days_from_monday() as u64)).unwrap_or(day)
}
