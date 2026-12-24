// SPDX-License-Identifier: Apache-2.0
//! The award list and the rules behind it. Each award compares one metric with a target. A metric
//! is a series of (day, best value so far), so the day an award was earned follows from the data.

use crate::{
    analysis::{quantile, SOLID_SAMPLE},
    progress,
    store::State,
    Analysis, ClubKind, Measure,
};
use chrono::NaiveDate;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Bronze,
    Silver,
    Gold,
    Platinum,
}

impl Tier {
    pub fn xp(self) -> u64 {
        match self {
            Tier::Bronze => 50,
            Tier::Silver => 100,
            Tier::Gold => 200,
            Tier::Platinum => 400,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Tier::Bronze => "Bronze",
            Tier::Silver => "Silver",
            Tier::Gold => "Gold",
            Tier::Platinum => "Platinum",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Family {
    Volume,
    Strike,
    Distance,
    Accuracy,
    Consistency,
    Streaks,
    Courses,
    Improvement,
    Scoring,
}

impl Family {
    pub const ALL: [Family; 9] = [
        Family::Volume,
        Family::Strike,
        Family::Distance,
        Family::Accuracy,
        Family::Consistency,
        Family::Streaks,
        Family::Courses,
        Family::Improvement,
        Family::Scoring,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Family::Volume => "Volume",
            Family::Strike => "Strike",
            Family::Distance => "Distance",
            Family::Accuracy => "Accuracy",
            Family::Consistency => "Consistency",
            Family::Streaks => "Streaks",
            Family::Courses => "Courses",
            Family::Improvement => "Improvement",
            Family::Scoring => "Scoring",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Metric {
    TotalSwings,
    DaySwings,
    TotalMinutes,
    TotalClean,
    CleanRun,
    DayCleanPercent,
    LongestCarry,
    BallSpeed,
    StraightShots,
    DriverRun,
    TightestSpread,
    KnownClubs,
    StreakWeeks,
    DaysInWeek,
    FullRingDays,
    Courses,
    Rounds,
    CarryGainPercent,
    CleanGainPoints,
    PersonalBests,
    Challenges,
    BestScore,
    Birdies,
    BirdiesInRound,
    Eagles,
    FewestPutts,
    GreensPercent,
    StrokesGained,
}

impl Metric {
    pub fn needs_scores(self) -> bool {
        matches!(
            self,
            Metric::BestScore
                | Metric::Birdies
                | Metric::BirdiesInRound
                | Metric::Eagles
                | Metric::FewestPutts
                | Metric::GreensPercent
                | Metric::StrokesGained
        )
    }

    fn lower_is_better(self) -> bool {
        matches!(self, Metric::TightestSpread | Metric::BestScore | Metric::FewestPutts)
    }

    pub fn is_distance(self) -> bool {
        matches!(self, Metric::LongestCarry | Metric::TightestSpread)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Def {
    pub id: &'static str,
    pub family: Family,
    pub tier: Tier,
    pub title: &'static str,
    pub text: &'static str,
    pub metric: Metric,
    pub target: f64,
}

const fn def(
    id: &'static str,
    family: Family,
    tier: Tier,
    title: &'static str,
    text: &'static str,
    metric: Metric,
    target: f64,
) -> Def {
    Def { id, family, tier, title, text, metric, target }
}

use Family as F;
use Metric as M;
use Tier::{Bronze, Gold, Platinum, Silver};

#[rustfmt::skip]
pub const ALL: &[Def] = &[
    def("swings-100", F::Volume, Bronze, "Warmed Up", "Hit 100 swings", M::TotalSwings, 100.0),
    def("swings-500", F::Volume, Bronze, "Grooving", "Hit 500 swings", M::TotalSwings, 500.0),
    def("swings-1000", F::Volume, Silver, "Four Figures", "Hit 1,000 swings", M::TotalSwings, 1000.0),
    def("swings-5000", F::Volume, Gold, "Range Rat", "Hit 5,000 swings", M::TotalSwings, 5000.0),
    def("swings-10000", F::Volume, Platinum, "Ten Thousand", "Hit 10,000 swings", M::TotalSwings, 10000.0),
    def("day-75", F::Volume, Bronze, "Big Bucket", "Hit 75 swings in one day", M::DaySwings, 75.0),
    def("day-150", F::Volume, Silver, "Two Buckets", "Hit 150 swings in one day", M::DaySwings, 150.0),
    def("minutes-300", F::Volume, Bronze, "Five Hours In", "Practise for 300 minutes in total", M::TotalMinutes, 300.0),
    def("minutes-1500", F::Volume, Silver, "Working Week", "Practise for 1,500 minutes in total", M::TotalMinutes, 1500.0),
    def("minutes-6000", F::Volume, Gold, "Hundred Hours", "Practise for 6,000 minutes in total", M::TotalMinutes, 6000.0),

    def("clean-50", F::Strike, Bronze, "Middle of the Face", "Make 50 clean strikes", M::TotalClean, 50.0),
    def("clean-500", F::Strike, Silver, "Sweet Spot", "Make 500 clean strikes", M::TotalClean, 500.0),
    def("clean-2500", F::Strike, Gold, "Pure", "Make 2,500 clean strikes", M::TotalClean, 2500.0),
    def("run-5", F::Strike, Bronze, "Five Alive", "Make 5 clean strikes in a row", M::CleanRun, 5.0),
    def("run-10", F::Strike, Silver, "Perfect Ten", "Make 10 clean strikes in a row", M::CleanRun, 10.0),
    def("run-20", F::Strike, Gold, "Unmissable", "Make 20 clean strikes in a row", M::CleanRun, 20.0),
    def("rate-60", F::Strike, Silver, "Solid Day", "Strike 60% clean in a day of 30 or more judged swings", M::DayCleanPercent, 60.0),
    def("rate-75", F::Strike, Gold, "Flushed", "Strike 75% clean in a day of 30 or more judged swings", M::DayCleanPercent, 75.0),

    def("carry-150", F::Distance, Bronze, "Over the Bunker", "Carry a shot 150 yards", M::LongestCarry, 150.0),
    def("carry-200", F::Distance, Bronze, "Two Hundred Club", "Carry a shot 200 yards", M::LongestCarry, 200.0),
    def("carry-250", F::Distance, Silver, "Big Dog", "Carry a shot 250 yards", M::LongestCarry, 250.0),
    def("carry-280", F::Distance, Gold, "Launch Window", "Carry a shot 280 yards", M::LongestCarry, 280.0),
    def("carry-300", F::Distance, Platinum, "Three Hundred", "Carry a shot 300 yards", M::LongestCarry, 300.0),
    def("ball-130", F::Distance, Bronze, "Quick Off the Face", "Reach 130 mph ball speed", M::BallSpeed, 130.0),
    def("ball-150", F::Distance, Silver, "Fast Lane", "Reach 150 mph ball speed", M::BallSpeed, 150.0),
    def("ball-170", F::Distance, Gold, "Tour Speed", "Reach 170 mph ball speed", M::BallSpeed, 170.0),

    def("straight-25", F::Accuracy, Bronze, "On a String", "Finish 25 shots of 100 yards or more within 5 yards of the line", M::StraightShots, 25.0),
    def("straight-150", F::Accuracy, Silver, "Laser", "Finish 150 shots of 100 yards or more within 5 yards of the line", M::StraightShots, 150.0),
    def("straight-600", F::Accuracy, Gold, "Straight Shooter", "Finish 600 shots of 100 yards or more within 5 yards of the line", M::StraightShots, 600.0),
    def("driver-3", F::Accuracy, Bronze, "Short Grass", "Hit 3 drives in a row within 20 yards of the line", M::DriverRun, 3.0),
    def("driver-7", F::Accuracy, Silver, "Fairway Finder", "Hit 7 drives in a row within 20 yards of the line", M::DriverRun, 7.0),
    def("driver-14", F::Accuracy, Gold, "All Fourteen", "Hit 14 drives in a row within 20 yards of the line", M::DriverRun, 14.0),

    def("bag-3", F::Consistency, Bronze, "Trusted Trio", "Log 20 full shots with 3 clubs", M::KnownClubs, 3.0),
    def("bag-7", F::Consistency, Silver, "Half Set", "Log 20 full shots with 7 clubs", M::KnownClubs, 7.0),
    def("bag-12", F::Consistency, Gold, "Know Your Bag", "Log 20 full shots with 12 clubs", M::KnownClubs, 12.0),
    def("spread-10", F::Consistency, Bronze, "Same Again", "Land the middle half of 20 straight shots with a club inside 10 yards", M::TightestSpread, 10.0),
    def("spread-6", F::Consistency, Silver, "Dialled In", "Land the middle half of 20 straight shots with a club inside 6 yards", M::TightestSpread, 6.0),
    def("spread-4", F::Consistency, Gold, "Metronome", "Land the middle half of 20 straight shots with a club inside 4 yards", M::TightestSpread, 4.0),

    def("streak-2", F::Streaks, Bronze, "Back Again", "Meet your weekly goal 2 weeks running", M::StreakWeeks, 2.0),
    def("streak-4", F::Streaks, Silver, "Month Maker", "Meet your weekly goal 4 weeks running", M::StreakWeeks, 4.0),
    def("streak-12", F::Streaks, Gold, "Whole Season", "Meet your weekly goal 12 weeks running", M::StreakWeeks, 12.0),
    def("streak-26", F::Streaks, Platinum, "Half-Year Habit", "Meet your weekly goal 26 weeks running", M::StreakWeeks, 26.0),
    def("week-3", F::Streaks, Bronze, "Three-Day Week", "Play on 3 days in one week", M::DaysInWeek, 3.0),
    def("week-5", F::Streaks, Gold, "Season Ticket", "Play on 5 days in one week", M::DaysInWeek, 5.0),
    def("rings-1", F::Streaks, Bronze, "Full Circle", "Close all three rings in a day", M::FullRingDays, 1.0),
    def("rings-10", F::Streaks, Silver, "Ring Bearer", "Close all three rings on 10 days", M::FullRingDays, 10.0),
    def("rings-50", F::Streaks, Gold, "Closing Time", "Close all three rings on 50 days", M::FullRingDays, 50.0),

    def("courses-1", F::Courses, Bronze, "Opening Hole", "Play a round on a course", M::Courses, 1.0),
    def("courses-5", F::Courses, Silver, "Well Travelled", "Play 5 different courses", M::Courses, 5.0),
    def("courses-20", F::Courses, Gold, "World Tour", "Play 20 different courses", M::Courses, 20.0),
    def("rounds-10", F::Courses, Bronze, "Regular", "Play 10 rounds of 9 holes or more", M::Rounds, 10.0),
    def("rounds-50", F::Courses, Silver, "Member", "Play 50 rounds of 9 holes or more", M::Rounds, 50.0),
    def("rounds-150", F::Courses, Gold, "Course Record", "Play 150 rounds of 9 holes or more", M::Rounds, 150.0),

    def("gain-3", F::Improvement, Bronze, "Finding Yards", "Raise a club's usual carry by 3% from its first 20 full shots", M::CarryGainPercent, 3.0),
    def("gain-8", F::Improvement, Gold, "New Engine", "Raise a club's usual carry by 8% from its first 20 full shots", M::CarryGainPercent, 8.0),
    def("strike-up-5", F::Improvement, Silver, "Better Contact", "Lift your clean-strike rate 5 points above your first 100 judged swings", M::CleanGainPoints, 5.0),
    def("strike-up-15", F::Improvement, Platinum, "Night and Day", "Lift your clean-strike rate 15 points above your first 100 judged swings", M::CleanGainPoints, 15.0),
    def("bests-5", F::Improvement, Bronze, "New Heights", "Beat a club's longest carry 5 times", M::PersonalBests, 5.0),
    def("bests-30", F::Improvement, Silver, "Record Breaker", "Beat a club's longest carry 30 times", M::PersonalBests, 30.0),
    def("challenge-1", F::Improvement, Bronze, "Game On", "Finish a weekly challenge", M::Challenges, 1.0),
    def("challenge-15", F::Improvement, Gold, "Challenger", "Finish 15 weekly challenges", M::Challenges, 15.0),

    def("score-100", F::Scoring, Bronze, "Double Digits", "Score under 100 over 18 holes", M::BestScore, 99.0),
    def("score-90", F::Scoring, Silver, "Into the Eighties", "Score under 90 over 18 holes", M::BestScore, 89.0),
    def("score-80", F::Scoring, Gold, "In the Seventies", "Score under 80 over 18 holes", M::BestScore, 79.0),
    def("birdie-1", F::Scoring, Bronze, "First Birdie", "Make a birdie", M::Birdies, 1.0),
    def("birdie-round-3", F::Scoring, Silver, "Flock", "Make 3 birdies in a round", M::BirdiesInRound, 3.0),
    def("eagle-1", F::Scoring, Gold, "Eagle Eye", "Make an eagle or better", M::Eagles, 1.0),
    def("putts-30", F::Scoring, Silver, "Hot Putter", "Take 30 putts or fewer over 18 holes", M::FewestPutts, 30.0),
    def("greens-50", F::Scoring, Silver, "Green Light", "Hit half the greens in a round", M::GreensPercent, 50.0),
    def("gained-0", F::Scoring, Gold, "In the Black", "Gain 1 stroke or more in a round", M::StrokesGained, 1.0),
];

pub fn find(id: &str) -> Option<&'static Def> {
    ALL.iter().find(|d| d.id == id)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub def: &'static Def,
    pub earned: Option<NaiveDate>,
    pub value: Option<f64>,
    /// 0 to 1.
    pub progress: f64,
    /// Needs scores, and none are stored.
    pub locked: bool,
}

type Series = Vec<(NaiveDate, f64)>;

pub struct Evaluator<'a> {
    a: &'a Analysis,
    state: &'a State,
    today: NaiveDate,
    cache: HashMap<Metric, Series>,
}

impl<'a> Evaluator<'a> {
    pub fn new(a: &'a Analysis, state: &'a State, today: NaiveDate) -> Self {
        Evaluator { a, state, today, cache: HashMap::new() }
    }

    /// First day the data meets the rule.
    pub fn earned_on(&mut self, d: &Def) -> Option<NaiveDate> {
        let lower = d.metric.lower_is_better();
        let hit = |v: f64| if lower { v <= d.target + 1e-9 } else { v >= d.target - 1e-9 };
        self.series(d.metric).iter().find(|(_, v)| hit(*v)).map(|(day, _)| *day)
    }

    pub fn status(&mut self, d: &'static Def) -> Status {
        let earned = self.state.awards.get(d.id).map(|a| a.on);
        let lower = d.metric.lower_is_better();
        let value = self.series(d.metric).iter().map(|(_, v)| *v).reduce(if lower { f64::min } else { f64::max });
        let progress = match value {
            _ if earned.is_some() => 1.0,
            Some(v) if lower && v > 0.0 => (d.target / v).clamp(0.0, 1.0),
            Some(v) if !lower => (v / d.target).clamp(0.0, 1.0),
            _ => 0.0,
        };
        Status {
            def: d,
            earned,
            value,
            progress,
            locked: earned.is_none() && d.metric.needs_scores() && !self.a.has_scores(),
        }
    }

    fn series(&mut self, metric: Metric) -> &Series {
        if !self.cache.contains_key(&metric) {
            let series = compute(metric, self.a, self.state, self.today);
            self.cache.insert(metric, series);
        }
        &self.cache[&metric]
    }
}

fn running(items: impl Iterator<Item = (NaiveDate, f64)>) -> Series {
    let mut total = 0.0;
    items
        .map(|(day, v)| {
            total += v;
            (day, total)
        })
        .collect()
}

fn compute(metric: Metric, a: &Analysis, state: &State, today: NaiveDate) -> Series {
    let days = || a.days.iter().filter(|(_, d)| d.swings > 0);
    let scores = || a.library.scores.iter();
    let full_round = |holes: Option<u16>| holes == Some(18);
    match metric {
        M::TotalSwings => running(days().map(|(d, s)| (*d, f64::from(s.swings)))),
        M::DaySwings => days().map(|(d, s)| (*d, f64::from(s.swings))).collect(),
        M::TotalMinutes => running(days().map(|(d, s)| (*d, s.seconds as f64 / 60.0))),
        M::TotalClean => running(days().map(|(d, s)| (*d, f64::from(s.clean)))),
        M::DayCleanPercent => {
            days().filter(|(_, s)| s.judged >= 30).filter_map(|(d, s)| Some((*d, s.clean_rate()? * 100.0))).collect()
        }
        M::CleanRun => {
            let mut run = 0.0;
            a.counted()
                .filter_map(|(_, s, f)| {
                    run = if f.clean? { run + 1.0 } else { 0.0 };
                    Some((s.day(), run))
                })
                .collect()
        }
        M::LongestCarry => {
            a.counted().filter_map(|(_, s, _)| Some((s.day(), s.get(Measure::Carry).filter(|c| *c < 450.0)?))).collect()
        }
        M::BallSpeed => a
            .counted()
            .filter_map(|(_, s, _)| Some((s.day(), s.get(Measure::BallSpeed).filter(|v| *v < 240.0)?)))
            .collect(),
        M::StraightShots => running(a.counted().filter_map(|(_, s, _)| {
            let straight = s.get(Measure::Carry)? >= 100.0 && s.get(Measure::Offline)?.abs() <= 5.0;
            straight.then_some((s.day(), 1.0))
        })),
        M::DriverRun => {
            let drivers: BTreeSet<&str> =
                a.clubs.iter().filter(|c| c.club.kind == ClubKind::Driver).map(|c| c.club.name.as_str()).collect();
            let mut run = 0.0;
            a.counted()
                .filter(|(_, s, _)| drivers.contains(s.club.as_str()))
                .map(|(_, s, f)| {
                    let good = f.full && s.get(Measure::Offline).is_some_and(|o| o.abs() <= 20.0);
                    run = if good { run + 1.0 } else { 0.0 };
                    (s.day(), run)
                })
                .collect()
        }
        M::TightestSpread => by_day(a.clubs.iter().flat_map(|c| {
            c.landings.windows(SOLID_SAMPLE).filter_map(|w| {
                let mut v: Vec<f64> = w.iter().map(|l| l.carry).collect();
                v.sort_by(f64::total_cmp);
                let day = a.library.shots[w[w.len() - 1].shot].day();
                Some((day, quantile(&v, 0.75)? - quantile(&v, 0.25)?))
            })
        })),
        M::KnownClubs => running(
            by_day(a.clubs.iter().filter_map(|c| {
                let l = c.landings.get(SOLID_SAMPLE - 1)?;
                Some((a.library.shots[l.shot].day(), 1.0))
            }))
            .into_iter(),
        ),
        M::StreakWeeks => {
            progress::streak(a, state, today).history.into_iter().map(|(d, n)| (d, f64::from(n))).collect()
        }
        M::DaysInWeek => {
            let mut counts: BTreeMap<NaiveDate, f64> = BTreeMap::new();
            days()
                .map(|(d, _)| {
                    let n = counts.entry(crate::week_of(*d)).or_default();
                    *n += 1.0;
                    (*d, *n)
                })
                .collect()
        }
        M::FullRingDays => {
            running(days().filter(|(d, s)| s.closed(&state.settings.goals_on(**d)) == 3).map(|(d, _)| (*d, 1.0)))
        }
        M::Courses => {
            let mut seen = BTreeSet::new();
            running(
                a.sessions
                    .iter()
                    .filter(|s| s.course.as_deref().is_some_and(|c| seen.insert(c)))
                    .map(|s| (s.start.date(), 1.0)),
            )
        }
        M::Rounds => running(a.sessions.iter().filter(|s| s.is_round() && s.holes >= 9).map(|s| (s.start.date(), 1.0))),
        M::CarryGainPercent => by_day(a.clubs.iter().flat_map(|c| {
            let carry: Vec<f64> = c.landings.iter().map(|l| l.carry).collect();
            let mid = |v: &[f64]| {
                let mut v = v.to_vec();
                v.sort_by(f64::total_cmp);
                quantile(&v, 0.5)
            };
            let first = carry.get(..SOLID_SAMPLE).and_then(mid);
            // Whole windows after the first one, so the two samples never overlap.
            (SOLID_SAMPLE * 2..=carry.len())
                .filter_map(|end| {
                    let now = mid(&carry[end - SOLID_SAMPLE..end])?;
                    let day = a.library.shots[c.landings[end - 1].shot].day();
                    Some((day, (now / first? - 1.0) * 100.0))
                })
                .collect::<Vec<_>>()
        })),
        M::CleanGainPoints => {
            let judged: Vec<(NaiveDate, f64)> =
                a.counted().filter_map(|(_, s, f)| Some((s.day(), if f.clean? { 1.0 } else { 0.0 }))).collect();
            let rate = |w: &[(NaiveDate, f64)]| w.iter().map(|(_, v)| v).sum::<f64>();
            match judged.get(..100) {
                Some(first) => {
                    let first = rate(first);
                    (200..=judged.len()).map(|end| (judged[end - 1].0, rate(&judged[end - 100..end]) - first)).collect()
                }
                None => Vec::new(),
            }
        }
        M::PersonalBests => {
            let mut best: HashMap<&str, (usize, f64)> = HashMap::new();
            running(a.counted().filter_map(|(_, s, _)| {
                let carry = s.get(Measure::Carry)?;
                let (n, top) = best.entry(s.club.as_str()).or_insert((0, 0.0));
                *n += 1;
                let beaten = carry > *top;
                *top = top.max(carry);
                // The first shots with a club set the mark; they do not beat it.
                (beaten && *n > SOLID_SAMPLE).then_some((s.day(), 1.0))
            }))
        }
        M::Challenges => {
            let mut done: Vec<NaiveDate> = state.challenges.values().flatten().filter_map(|c| c.done).collect();
            done.sort();
            running(done.into_iter().map(|d| (d, 1.0)))
        }
        M::BestScore => scores()
            .filter(|s| full_round(s.holes))
            .filter_map(|s| Some((s.start.date(), f64::from(s.total.filter(|t| *t > 40)?))))
            .collect(),
        M::Birdies => running(scores().map(|s| (s.start.date(), f64::from(s.birdies)))),
        M::BirdiesInRound => scores().map(|s| (s.start.date(), f64::from(s.birdies))).collect(),
        M::Eagles => running(scores().map(|s| (s.start.date(), f64::from(s.eagles)))),
        M::FewestPutts => scores()
            .filter(|s| full_round(s.holes))
            .filter_map(|s| Some((s.start.date(), s.putts.filter(|p| *p > 0.0)?)))
            .collect(),
        M::GreensPercent => scores().filter_map(|s| Some((s.start.date(), s.greens_pct?))).collect(),
        M::StrokesGained => scores().filter_map(|s| Some((s.start.date(), s.gained?.total))).collect(),
    }
}

fn by_day(items: impl Iterator<Item = (NaiveDate, f64)>) -> Series {
    let mut v: Series = items.collect();
    v.sort_by_key(|item| item.0);
    v
}
