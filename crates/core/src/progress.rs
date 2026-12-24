// SPDX-License-Identifier: Apache-2.0
//! XP, levels and the weekly streak.

use crate::{achievements, store::State, week_of, Analysis};
use chrono::{Days, NaiveDate};

pub const XP_SWING: u64 = 1;
pub const XP_CLEAN: u64 = 2;
pub const XP_MINUTE: u64 = 1;
pub const XP_RING: u64 = 25;
pub const XP_WEEK: u64 = 50;
pub const XP_CHALLENGE: u64 = 100;
const LEVEL_STEP: u64 = 150;
/// Goal weeks in a row that earn a streak freeze. Only one can be held.
pub const FREEZE_WEEKS: u32 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Xp {
    pub swings: u64,
    pub clean: u64,
    pub minutes: u64,
    pub rings: u64,
    pub weeks: u64,
    pub challenges: u64,
    pub awards: u64,
}

impl Xp {
    pub fn total(&self) -> u64 {
        self.swings + self.clean + self.minutes + self.rings + self.weeks + self.challenges + self.awards
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level {
    pub number: u32,
    pub title: &'static str,
    /// XP earned since this level began.
    pub into: u64,
    /// XP between this level and the next.
    pub span: u64,
}

/// Total XP needed to reach a level: 150 × level × (level − 1).
pub fn xp_to_reach(level: u32) -> u64 {
    LEVEL_STEP * u64::from(level) * u64::from(level.saturating_sub(1))
}

pub fn level(xp: u64) -> Level {
    let mut number = 1;
    while xp_to_reach(number + 1) <= xp {
        number += 1;
    }
    let title = match number {
        1 => "First Tee",
        2..=3 => "Bucket Regular",
        4..=6 => "Steady Swinger",
        7..=9 => "Pin Seeker",
        10..=13 => "Shot Shaper",
        14..=18 => "Course Reader",
        19..=25 => "Ball Striker",
        _ => "Clubhouse Legend",
    };
    let base = xp_to_reach(number);
    Level { number, title, into: xp - base, span: xp_to_reach(number + 1) - base }
}

pub fn xp_between(a: &Analysis, state: &State, from: NaiveDate, to: NaiveDate) -> Xp {
    let mut xp = Xp::default();
    for (day, stats) in a.days.range(from..=to) {
        xp.swings += u64::from(stats.swings) * XP_SWING;
        xp.clean += u64::from(stats.clean) * XP_CLEAN;
        xp.minutes += u64::from(stats.minutes()) * XP_MINUTE;
        xp.rings += u64::from(stats.closed(&state.settings.goals_on(*day))) * XP_RING;
    }
    let mut week = week_of(from);
    while week <= to {
        if let Some(met) = goal_met_on(a, state, week) {
            if (from..=to).contains(&met) {
                xp.weeks += XP_WEEK;
            }
        }
        week = week + Days::new(7);
    }
    xp.challenges =
        state.challenges.values().flatten().filter(|c| c.done.is_some_and(|d| (from..=to).contains(&d))).count() as u64
            * XP_CHALLENGE;
    xp.awards = state
        .awards
        .iter()
        .filter(|(_, award)| (from..=to).contains(&award.on))
        .filter_map(|(id, _)| achievements::find(id))
        .map(|d| d.tier.xp())
        .sum();
    xp
}

pub fn xp_total(a: &Analysis, state: &State) -> Xp {
    match (a.first_day(), a.days.keys().next_back()) {
        (Some(first), Some(last)) => {
            let first = first.min(*a.days.keys().next().unwrap_or(&first));
            let last = state
                .awards
                .values()
                .map(|w| w.on)
                .chain(state.challenges.values().flatten().filter_map(|c| c.done))
                .fold(*last, NaiveDate::max);
            xp_between(a, state, first, last)
        }
        _ => Xp::default(),
    }
}

/// The day a week's active-days goal was reached.
pub fn goal_met_on(a: &Analysis, state: &State, week: NaiveDate) -> Option<NaiveDate> {
    let week = week_of(week);
    let goal = state.settings.goals_on(week + Days::new(6)).days_per_week.max(1);
    a.days_in_week(week).filter(|(_, d)| d.swings > 0).nth(goal as usize - 1).map(|(day, _)| day)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Streak {
    pub weeks: u32,
    pub best: u32,
    pub freeze: bool,
    /// Goal weeks counted towards the next freeze.
    pub towards_freeze: u32,
    pub active_days: u32,
    pub goal_days: u32,
    pub frozen_weeks: Vec<NaiveDate>,
    /// Every week from the first with swings to this one, oldest first.
    pub weeks_played: Vec<(NaiveDate, Week)>,
    /// Streak length on each day it grew.
    pub history: Vec<(NaiveDate, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Week {
    Met,
    Frozen,
    Missed,
    /// This week, not met yet.
    Open,
}

impl Streak {
    pub fn this_week_met(&self) -> bool {
        self.active_days >= self.goal_days
    }
}

pub fn streak(a: &Analysis, state: &State, today: NaiveDate) -> Streak {
    let this_week = week_of(today);
    let mut s = Streak {
        active_days: a.active_days_in_week(this_week),
        goal_days: state.settings.goals_on(this_week + Days::new(6)).days_per_week.max(1),
        ..Default::default()
    };
    let Some(first) = a.first_day() else { return s };
    let mut week = week_of(first);
    while week <= this_week {
        match goal_met_on(a, state, week) {
            Some(day) => {
                s.weeks += 1;
                s.weeks_played.push((week, Week::Met));
                s.best = s.best.max(s.weeks);
                s.history.push((day, s.weeks));
                if !s.freeze {
                    s.towards_freeze += 1;
                    if s.towards_freeze == FREEZE_WEEKS {
                        s.freeze = true;
                        s.towards_freeze = 0;
                    }
                }
            }
            // The current week still has time left.
            None if week == this_week => s.weeks_played.push((week, Week::Open)),
            None if s.freeze && s.weeks > 0 => {
                s.freeze = false;
                s.frozen_weeks.push(week);
                s.weeks_played.push((week, Week::Frozen));
            }
            None => {
                s.weeks_played.push((week, Week::Missed));
                s.weeks = 0;
                s.towards_freeze = 0;
            }
        }
        week = week + Days::new(7);
    }
    s
}
