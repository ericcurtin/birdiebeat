// SPDX-License-Identifier: Apache-2.0
use crate::{Analysis, Measure};
use chrono::NaiveDate;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordKind {
    LongestCarry,
    LongestTotal,
    BallSpeed,
    ClubSpeed,
    MostSwings,
    CleanRun,
    BestStrikeDay,
    LongestDay,
}

impl RecordKind {
    pub fn name(self) -> &'static str {
        match self {
            RecordKind::LongestCarry => "Longest carry",
            RecordKind::LongestTotal => "Longest shot",
            RecordKind::BallSpeed => "Fastest ball",
            RecordKind::ClubSpeed => "Fastest swing",
            RecordKind::MostSwings => "Most swings in a day",
            RecordKind::CleanRun => "Clean strikes in a row",
            RecordKind::BestStrikeDay => "Best strike day",
            RecordKind::LongestDay => "Longest practice day",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub kind: RecordKind,
    /// Yards, mph, a count, minutes or a share from 0 to 1, depending on the kind.
    pub value: f64,
    pub day: NaiveDate,
    pub club: Option<String>,
}

/// The first shot or day to reach each best value.
pub fn records(a: &Analysis) -> Vec<Record> {
    let mut out = Vec::new();
    for (kind, measure, limit) in [
        (RecordKind::LongestCarry, Measure::Carry, 450.0),
        (RecordKind::LongestTotal, Measure::Total, 550.0),
        (RecordKind::BallSpeed, Measure::BallSpeed, 240.0),
        (RecordKind::ClubSpeed, Measure::ClubSpeed, 170.0),
    ] {
        let mut best: Option<Record> = None;
        for (_, shot, _) in a.counted() {
            let Some(value) = shot.get(measure).filter(|v| *v < limit) else { continue };
            if best.as_ref().is_none_or(|b| value > b.value) {
                best = Some(Record { kind, value, day: shot.day(), club: Some(shot.club.clone()) });
            }
        }
        out.extend(best);
    }

    let mut run = 0;
    let mut best = (0, None);
    for (_, shot, flags) in a.counted() {
        match flags.clean {
            Some(true) => run += 1,
            Some(false) => run = 0,
            None => {}
        }
        if run > best.0 {
            best = (run, Some(shot.day()));
        }
    }
    if let (n, Some(day)) = best {
        out.push(Record { kind: RecordKind::CleanRun, value: f64::from(n), day, club: None });
    }

    let mut day_best = |kind, value: &dyn Fn(&crate::analysis::Day) -> Option<f64>| {
        let mut best: Option<Record> = None;
        for (day, stats) in &a.days {
            let Some(v) = value(stats).filter(|v| *v > 0.0) else { continue };
            if best.as_ref().is_none_or(|b| v > b.value) {
                best = Some(Record { kind, value: v, day: *day, club: None });
            }
        }
        out.extend(best);
    };
    day_best(RecordKind::BestStrikeDay, &|d| (d.judged >= 30).then(|| d.clean_rate()).flatten());
    day_best(RecordKind::MostSwings, &|d| Some(f64::from(d.swings)));
    day_best(RecordKind::LongestDay, &|d| Some(f64::from(d.minutes())));
    out
}
