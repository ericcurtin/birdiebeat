// SPDX-License-Identifier: Apache-2.0
use crate::{analysis::Day, progress, store::State, week_of, Analysis, Measure, Shot};
use chrono::{Days, NaiveDate};

#[derive(Clone, Debug)]
pub struct Recap<'a> {
    pub week: NaiveDate,
    pub total: Day,
    pub before: Day,
    pub active_days: u32,
    pub goal_days: u32,
    pub per_day: [u32; 7],
    pub rounds: usize,
    pub best: Option<&'a Shot>,
    pub xp: u64,
    pub awards: Vec<&'static crate::achievements::Def>,
    pub challenges_done: usize,
    pub challenges: usize,
}

pub fn recap<'a>(a: &'a Analysis, state: &State, week: NaiveDate) -> Recap<'a> {
    let week = week_of(week);
    let end = week + Days::new(6);
    let in_week = |d: NaiveDate| (week..=end).contains(&d);
    let mut per_day = [0; 7];
    for (day, stats) in a.days_in_week(week) {
        per_day[(day - week).num_days() as usize] = stats.swings;
    }
    let set = state.challenges.get(&week).map(Vec::as_slice).unwrap_or_default();
    Recap {
        week,
        total: a.week_total(week),
        before: a.week_total(week - Days::new(7)),
        active_days: a.active_days_in_week(week),
        goal_days: state.settings.goals_on(end).days_per_week,
        per_day,
        rounds: a.sessions.iter().filter(|s| s.is_round() && in_week(s.start.date())).count(),
        best: a
            .counted()
            .filter(|(_, s, _)| in_week(s.day()) && s.get(Measure::Carry).is_some_and(|c| c < 450.0))
            .max_by(|x, y| x.1.get(Measure::Carry).partial_cmp(&y.1.get(Measure::Carry)).unwrap())
            .map(|(_, s, _)| s),
        xp: progress::xp_between(a, state, week, end).total(),
        awards: state
            .awards
            .iter()
            .filter(|(_, w)| in_week(w.on))
            .filter_map(|(id, _)| crate::achievements::find(id))
            .collect(),
        challenges_done: set.iter().filter(|c| c.done.is_some()).count(),
        challenges: set.len(),
    }
}
