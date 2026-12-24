// SPDX-License-Identifier: Apache-2.0
//! Statistics derived from the library. Nothing here is stored.

use crate::{week_of, Club, ClubKind, Goals, Library, Measure, RoundScore, Settings, Shot};
use chrono::{NaiveDate, NaiveDateTime};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

/// Fewer full shots than this and a club's numbers are shown as an early sign only.
pub const SMALL_SAMPLE: usize = 10;
pub const SOLID_SAMPLE: usize = 20;
/// A carry under this share of the club's strong carry is treated as a part swing.
const FULL_SWING_SHARE: f64 = 0.6;
/// Without club speed, a strike is clean when it carries this share of the club's usual carry.
const CLEAN_CARRY_SHARE: f64 = 0.92;
const MAX_GAP_SECONDS: i64 = 180;
const FIRST_SHOT_SECONDS: i64 = 60;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    /// Repeats the shot before it; left out of every statistic.
    pub duplicate: bool,
    pub putt: bool,
    /// Long enough to count towards distance and spread.
    pub full: bool,
    /// `None` when there is not enough data to judge the strike.
    pub clean: Option<bool>,
}

impl Flags {
    pub fn counts(self) -> bool {
        !self.duplicate && !self.putt
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Day {
    pub swings: u32,
    pub clean: u32,
    pub judged: u32,
    pub seconds: i64,
}

impl Day {
    pub fn minutes(&self) -> u32 {
        (self.seconds / 60) as u32
    }

    pub fn clean_rate(&self) -> Option<f64> {
        (self.judged > 0).then(|| f64::from(self.clean) / f64::from(self.judged))
    }

    /// Progress of the swings, clean strikes and minutes rings; 1.0 is closed.
    pub fn rings(&self, goals: &Goals) -> [f64; 3] {
        let part = |have: u32, goal: u32| f64::from(have) / f64::from(goal.max(1));
        [part(self.swings, goals.swings), part(self.clean, goals.clean), part(self.minutes(), goals.minutes)]
    }

    pub fn closed(&self, goals: &Goals) -> u32 {
        self.rings(goals).iter().filter(|p| **p >= 1.0).count() as u32
    }

    pub fn add(&mut self, other: &Day) {
        self.swings += other.swings;
        self.clean += other.clean;
        self.judged += other.judged;
        self.seconds += other.seconds;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub id: String,
    pub start: NaiveDateTime,
    pub course: Option<String>,
    /// Indexes into the library, in playing order.
    pub shots: Vec<usize>,
    pub stats: Day,
    pub holes: usize,
    pub duplicates: usize,
}

impl Session {
    pub fn is_round(&self) -> bool {
        self.course.is_some()
    }

    pub fn title(&self) -> &str {
        self.course.as_deref().unwrap_or("Practice")
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
}

impl Range {
    /// Middle half of the values, with the median.
    pub fn of(values: &[f64]) -> Option<Range> {
        let mut v = values.to_vec();
        v.sort_by(f64::total_cmp);
        Some(Range { low: quantile(&v, 0.25)?, mid: quantile(&v, 0.5)?, high: quantile(&v, 0.75)? })
    }

    pub fn width(&self) -> f64 {
        self.high - self.low
    }
}

/// Linear-interpolated quantile of sorted values.
pub fn quantile(sorted: &[f64], q: f64) -> Option<f64> {
    let last = sorted.len().checked_sub(1)?;
    let pos = q.clamp(0.0, 1.0) * last as f64;
    let (i, f) = (pos.floor() as usize, pos.fract());
    Some(sorted[i] + (sorted[(i + 1).min(last)] - sorted[i]) * f)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrendPoint {
    pub day: NaiveDate,
    pub value: f64,
    pub shots: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub shot: usize,
    pub carry: f64,
    pub offline: f64,
    pub clean: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClubStats {
    pub club: Club,
    pub swings: usize,
    pub full: usize,
    pub judged: usize,
    pub clean: usize,
    pub carry: Option<Range>,
    pub offline: Option<Range>,
    pub left: usize,
    pub right: usize,
    pub ball_speed: Option<f64>,
    pub club_speed: Option<f64>,
    pub smash: Option<f64>,
    pub landings: Vec<Landing>,
    pub trend: Vec<TrendPoint>,
    pub clean_trend: Vec<TrendPoint>,
    pub last_used: Option<NaiveDate>,
}

impl ClubStats {
    pub fn clean_rate(&self) -> Option<f64> {
        (self.judged > 0).then_some(self.clean as f64 / self.judged as f64)
    }

    pub fn small_sample(&self) -> bool {
        self.full < SMALL_SAMPLE
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Analysis {
    pub library: Arc<Library>,
    pub flags: Vec<Flags>,
    pub sessions: Vec<Session>,
    pub days: BTreeMap<NaiveDate, Day>,
    pub clubs: Vec<ClubStats>,
}

/// Many holes end with a wedge row that repeats the previous total and has no believable carry.
fn repeats_previous(prev: &Shot, shot: &Shot, last_of_hole: bool) -> bool {
    if !last_of_hole || shot.hole.is_none() || prev.hole != shot.hole {
        return false;
    }
    if Club::parse(&shot.club).kind != ClubKind::Wedge {
        return false;
    }
    let (Some(a), Some(b)) = (prev.get(Measure::Total), shot.get(Measure::Total)) else {
        return false;
    };
    let same_total = (a - b).abs() < 0.11;
    let odd_carry = match shot.get(Measure::Carry) {
        None => true,
        Some(c) => c < b * 0.5 || c > b * 1.15 + 3.0,
    };
    same_total && odd_carry
}

impl Analysis {
    pub fn new(library: &Library) -> Self {
        Self::shared(Arc::new(library.clone()))
    }

    pub fn shared(library: Arc<Library>) -> Self {
        let shots = &library.shots;
        let kinds: HashMap<&str, Club> = shots
            .iter()
            .map(|s| s.club.as_str())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .map(|name| (name, Club::parse(name)))
            .collect();

        let mut by_session: BTreeMap<(NaiveDateTime, &str), Vec<usize>> = BTreeMap::new();
        for (i, s) in shots.iter().enumerate() {
            by_session.entry((s.start, &s.session)).or_default().push(i);
        }

        let mut flags = vec![Flags::default(); shots.len()];
        for indexes in by_session.values() {
            for (n, &i) in indexes.iter().enumerate() {
                let last_of_hole = indexes.get(n + 1).is_none_or(|&next| shots[next].hole != shots[i].hole);
                flags[i].putt = kinds[shots[i].club.as_str()].kind == ClubKind::Putter;
                flags[i].duplicate = n > 0 && repeats_previous(&shots[indexes[n - 1]], &shots[i], last_of_hole);
            }
        }

        let mut by_club: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, s) in shots.iter().enumerate() {
            if flags[i].counts() {
                by_club.entry(s.club.as_str()).or_default().push(i);
            }
        }
        for (name, indexes) in &by_club {
            judge_club(shots, &kinds[name], indexes, &mut flags);
        }

        let mut days: BTreeMap<NaiveDate, Day> = BTreeMap::new();
        let mut sessions = Vec::with_capacity(by_session.len());
        for ((start, id), indexes) in by_session {
            let mut stats = Day::default();
            let mut previous: Option<NaiveDateTime> = None;
            let mut holes = std::collections::BTreeSet::new();
            for &i in &indexes {
                let shot = &shots[i];
                let gap =
                    previous.map_or(FIRST_SHOT_SECONDS, |p| (shot.at - p).num_seconds().clamp(0, MAX_GAP_SECONDS));
                previous = Some(shot.at);
                holes.extend(shot.hole);
                let one = Day {
                    swings: u32::from(flags[i].counts()),
                    clean: u32::from(flags[i].counts() && flags[i].clean == Some(true)),
                    judged: u32::from(flags[i].counts() && flags[i].clean.is_some()),
                    seconds: gap,
                };
                stats.add(&one);
                days.entry(shot.day()).or_default().add(&one);
            }
            sessions.push(Session {
                id: id.to_string(),
                start,
                course: shots[indexes[0]].course.clone(),
                duplicates: indexes.iter().filter(|&&i| flags[i].duplicate).count(),
                shots: indexes,
                stats,
                holes: holes.len(),
            });
        }

        let mut clubs: Vec<ClubStats> = by_club
            .into_iter()
            .map(|(name, indexes)| club_stats(shots, &flags, kinds[name].clone(), &indexes))
            .collect();
        clubs.sort_by(|a, b| a.club.order().cmp(&b.club.order()));

        Analysis { flags, sessions, days, clubs, library }
    }

    pub fn day(&self, day: NaiveDate) -> Day {
        self.days.get(&day).copied().unwrap_or_default()
    }

    pub fn active_days_in_week(&self, week: NaiveDate) -> u32 {
        self.days_in_week(week).filter(|(_, d)| d.swings > 0).count() as u32
    }

    pub fn days_in_week(&self, week: NaiveDate) -> impl Iterator<Item = (NaiveDate, &Day)> {
        let week = week_of(week);
        self.days.range(week..week + chrono::Days::new(7)).map(|(d, s)| (*d, s))
    }

    pub fn week_total(&self, week: NaiveDate) -> Day {
        let mut total = Day::default();
        for (_, day) in self.days_in_week(week) {
            total.add(day);
        }
        total
    }

    pub fn total(&self) -> Day {
        let mut total = Day::default();
        self.days.values().for_each(|d| total.add(d));
        total
    }

    pub fn club(&self, name: &str) -> Option<&ClubStats> {
        self.clubs.iter().find(|c| c.club.name == name)
    }

    pub fn session(&self, id: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }

    /// The synced score for a session, matched on start minute.
    pub fn score_for(&self, session: &Session) -> Option<&RoundScore> {
        let minute = |t: NaiveDateTime| t.and_utc().timestamp().div_euclid(60);
        self.library
            .scores
            .iter()
            .find(|s| minute(s.start) == minute(session.start) && Some(&s.course) == session.course.as_ref())
    }

    /// The days whose clean-strike rate is based on enough swings to compare.
    pub fn strike_history(&self) -> Vec<TrendPoint> {
        self.days
            .iter()
            .filter(|(_, d)| d.judged as usize >= SMALL_SAMPLE)
            .filter_map(|(day, d)| Some(TrendPoint { day: *day, value: d.clean_rate()?, shots: d.judged as usize }))
            .collect()
    }

    /// Counted shots with their flags, in time order.
    pub fn counted(&self) -> impl Iterator<Item = (usize, &Shot, Flags)> {
        self.flags.iter().enumerate().filter(|(_, f)| f.counts()).map(|(i, f)| (i, &self.library.shots[i], *f))
    }

    pub fn latest_day(&self) -> Option<NaiveDate> {
        self.days.iter().rev().find(|(_, d)| d.swings > 0).map(|(d, _)| *d)
    }

    pub fn first_day(&self) -> Option<NaiveDate> {
        self.days.iter().find(|(_, d)| d.swings > 0).map(|(d, _)| *d)
    }

    pub fn has_scores(&self) -> bool {
        !self.library.scores.is_empty()
    }

    pub fn closed_rings_on(&self, settings: &Settings, day: NaiveDate) -> u32 {
        self.day(day).closed(&settings.goals_on(day))
    }
}

fn judge_club(shots: &[Shot], club: &Club, indexes: &[usize], flags: &mut [Flags]) {
    let mut carries: Vec<f64> = indexes.iter().filter_map(|&i| shots[i].get(Measure::Carry)).collect();
    carries.sort_by(f64::total_cmp);
    let strong = quantile(&carries, 0.8).unwrap_or(0.0);
    for &i in indexes {
        flags[i].full = shots[i].get(Measure::Carry).is_some_and(|c| c > 0.0 && c >= strong * FULL_SWING_SHARE);
    }
    let full: Vec<f64> = carries.iter().copied().filter(|c| *c >= strong * FULL_SWING_SHARE).collect();
    let usual = (full.len() >= SMALL_SAMPLE).then(|| quantile(&full, 0.5)).flatten();
    for &i in indexes {
        // A short wedge is usually a choice, not a mishit.
        if club.kind == ClubKind::Wedge && !flags[i].full {
            continue;
        }
        let by_smash = shots[i].smash().zip(club.clean_smash()).map(|(have, want)| have >= want - 1e-9);
        flags[i].clean = by_smash.or_else(|| {
            let (usual, carry) = usual.zip(shots[i].get(Measure::Carry))?;
            Some(carry >= usual * CLEAN_CARRY_SHARE)
        });
    }
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    quantile(&v, 0.5)
}

fn club_stats(shots: &[Shot], flags: &[Flags], club: Club, indexes: &[usize]) -> ClubStats {
    let full: Vec<usize> = indexes.iter().copied().filter(|&i| flags[i].full).collect();
    let column = |m: Measure| -> Vec<f64> { full.iter().filter_map(|&i| shots[i].get(m)).collect() };
    let carries = column(Measure::Carry);
    let offline = column(Measure::Offline);

    let mut carry_days: BTreeMap<NaiveDate, Vec<f64>> = BTreeMap::new();
    for &i in &full {
        if let Some(c) = shots[i].get(Measure::Carry) {
            carry_days.entry(shots[i].day()).or_default().push(c);
        }
    }
    let mut clean_days: BTreeMap<NaiveDate, (usize, usize)> = BTreeMap::new();
    for &i in indexes {
        if let Some(clean) = flags[i].clean {
            let entry = clean_days.entry(shots[i].day()).or_default();
            entry.0 += usize::from(clean);
            entry.1 += 1;
        }
    }

    ClubStats {
        swings: indexes.len(),
        full: full.len(),
        judged: indexes.iter().filter(|&&i| flags[i].clean.is_some()).count(),
        clean: indexes.iter().filter(|&&i| flags[i].clean == Some(true)).count(),
        carry: Range::of(&carries),
        // Within a yard of the line is neither left nor right.
        left: offline.iter().filter(|o| **o < -1.0).count(),
        right: offline.iter().filter(|o| **o > 1.0).count(),
        offline: Range::of(&offline),
        ball_speed: median(column(Measure::BallSpeed)),
        club_speed: median(column(Measure::ClubSpeed)),
        smash: median(full.iter().filter_map(|&i| shots[i].smash()).collect()),
        landings: full
            .iter()
            .filter_map(|&i| {
                Some(Landing {
                    shot: i,
                    carry: shots[i].get(Measure::Carry)?,
                    offline: shots[i].get(Measure::Offline)?,
                    clean: flags[i].clean,
                })
            })
            .collect(),
        trend: carry_days
            .into_iter()
            .filter(|(_, v)| v.len() >= 3)
            .filter_map(|(day, v)| Some(TrendPoint { day, shots: v.len(), value: median(v)? }))
            .collect(),
        clean_trend: clean_days
            .into_iter()
            .filter(|(_, (_, n))| *n >= 3)
            .map(|(day, (c, n))| TrendPoint { day, value: c as f64 / n as f64, shots: n })
            .collect(),
        last_used: indexes.iter().map(|&i| shots[i].day()).max(),
        club,
    }
}
