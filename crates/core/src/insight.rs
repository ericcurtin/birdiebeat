// SPDX-License-Identifier: Apache-2.0
//! The plain sentence above the strike chart.

use crate::{
    analysis::{Range, TrendPoint, SMALL_SAMPLE},
    Analysis,
};
use chrono::NaiveDate;

const DAYS_SHOWN: usize = 10;
const DAYS_NEEDED: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Above,
    Within,
    Below,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StrikeInsight {
    pub title: String,
    pub text: String,
    /// `None` when there is not enough to compare with.
    pub standing: Option<Standing>,
    pub usual: Option<Range>,
    /// Ends with the day in question when that day has enough swings.
    pub points: Vec<TrendPoint>,
}

/// Compares a day's clean-strike rate with the days before it.
pub fn strike(a: &Analysis, day: NaiveDate) -> StrikeInsight {
    let mut points: Vec<TrendPoint> = a.strike_history().into_iter().filter(|p| p.day <= day).collect();
    let on_day = points.last().copied().filter(|p| p.day == day);
    let earlier: Vec<f64> =
        points.iter().rev().skip(usize::from(on_day.is_some())).take(DAYS_SHOWN).map(|p| p.value).collect();
    points.drain(..points.len().saturating_sub(DAYS_SHOWN));
    let usual = Range::of(&earlier).filter(|_| earlier.len() >= DAYS_NEEDED);
    let pc = |v: f64| format!("{:.0}%", v * 100.0);

    let (title, text, standing) = match (on_day, usual) {
        (None, _) if a.day(day).swings == 0 => (
            "No swings on this day".to_string(),
            "Rest counts too. Your streak only looks at the week.".to_string(),
            None,
        ),
        (None, _) => (
            "Too few swings to judge your strike".to_string(),
            format!("BirdieBeat needs {SMALL_SAMPLE} judged swings in a day."),
            None,
        ),
        (Some(p), None) => (
            format!("{} of your strikes were clean", pc(p.value)),
            format!("Your usual range appears after {DAYS_NEEDED} earlier days with {SMALL_SAMPLE} or more swings."),
            None,
        ),
        (Some(p), Some(r)) => {
            let range = format!("{} to {}", pc(r.low), pc(r.high));
            if p.value > r.high {
                (
                    "Cleaner contact than usual".into(),
                    format!("Above your usual range of {range} clean."),
                    Some(Standing::Above),
                )
            } else if p.value < r.low {
                (
                    "Contact was below your usual".into(),
                    format!("Below your usual range of {range} clean."),
                    Some(Standing::Below),
                )
            } else {
                (
                    "Contact is right where it usually is".into(),
                    format!("Inside your usual range of {range} clean."),
                    Some(Standing::Within),
                )
            }
        }
    };
    StrikeInsight { title, text, standing, usual, points }
}
