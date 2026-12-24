// SPDX-License-Identifier: Apache-2.0
//! Three challenges a week, built from the player's own weak spots.

use crate::{
    analysis::{SMALL_SAMPLE, SOLID_SAMPLE},
    week_of, Analysis, ClubKind, LengthUnit, Library, Measure, Settings,
};
use chrono::{Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum Kind {
    CleanWith { club: String },
    StraightWith { club: String, within: f64 },
    NearUsual { club: String, usual: f64, within: f64 },
    Swings,
    ClubsUsed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Challenge {
    #[serde(flatten)]
    pub kind: Kind,
    pub target: u32,
    /// Why this one was chosen.
    pub reason: String,
    pub done: Option<NaiveDate>,
}

impl Challenge {
    pub fn title(&self, unit: LengthUnit) -> String {
        let len = |yards: f64| format!("{:.0} {}", unit.from_yards(yards), unit.short());
        let n = self.target;
        match &self.kind {
            Kind::CleanWith { club } => format!("{club}: {n} clean strikes"),
            Kind::StraightWith { club, within } => {
                format!("{club}: {n} shots within {} of the line", len(*within))
            }
            Kind::NearUsual { club, usual, within } => {
                format!("{club}: {n} shots within {} of {}", len(*within), len(*usual))
            }
            Kind::Swings => format!("{n} swings this week"),
            Kind::ClubsUsed => format!("Hit {n} different clubs"),
        }
    }

    /// Counts towards the target, and the day the target was reached.
    pub fn progress(&self, a: &Analysis, week: NaiveDate) -> (u32, Option<NaiveDate>) {
        let week = week_of(week);
        let end = week + Days::new(7);
        let mut count = 0;
        let mut clubs = BTreeSet::new();
        for (_, shot, flags) in a.counted().filter(|(_, s, _)| (week..end).contains(&s.day())) {
            let hit = match &self.kind {
                Kind::CleanWith { club } => &shot.club == club && flags.clean == Some(true),
                Kind::StraightWith { club, within } => {
                    &shot.club == club && flags.full && shot.get(Measure::Offline).is_some_and(|o| o.abs() <= *within)
                }
                Kind::NearUsual { club, usual, within } => {
                    &shot.club == club && shot.get(Measure::Carry).is_some_and(|c| (c - usual).abs() <= *within)
                }
                Kind::Swings => true,
                Kind::ClubsUsed => clubs.insert(shot.club.as_str()),
            };
            count += u32::from(hit);
            if count >= self.target {
                return (self.target, Some(shot.day()));
            }
        }
        (count, None)
    }
}

/// Picks the week's challenges from data recorded before the week began, so the same history
/// always gives the same set.
pub fn generate(library: &Library, settings: &Settings, week: NaiveDate) -> Vec<Challenge> {
    let week = week_of(week);
    let before =
        Library { shots: library.shots.iter().filter(|s| s.day() < week).cloned().collect(), scores: Vec::new() };
    let before = if before.is_empty() { library.clone() } else { before };
    let a = Analysis::new(&before);
    let turn = (week.num_days_from_ce() / 7) as usize;
    let regular: Vec<_> = a.clubs.iter().filter(|c| c.full >= SOLID_SAMPLE).collect();
    let mut out: Vec<Challenge> = Vec::new();
    let mut used = BTreeSet::new();

    let mut weakest: Vec<_> = regular.iter().filter(|c| c.judged >= SOLID_SAMPLE).collect();
    weakest.sort_by(|x, y| x.clean_rate().partial_cmp(&y.clean_rate()).unwrap());
    // Alternate between the two weakest so weeks differ.
    if let Some(c) = weakest.get(turn % weakest.len().clamp(1, 2)) {
        let rate = c.clean_rate().unwrap_or(0.0);
        used.insert(c.club.name.clone());
        out.push(Challenge {
            target: ((20.0 * (rate + 0.1)).round() as u32).clamp(5, 18),
            reason: format!("{} clean so far, among the lowest in your bag", percent(rate)),
            kind: Kind::CleanWith { club: c.club.name.clone() },
            done: None,
        });
    }

    let mut second: Vec<(f64, Challenge)> = Vec::new();
    for c in regular.iter().filter(|c| !used.contains(&c.club.name)) {
        let (Some(carry), Some(offline)) = (c.carry, c.offline) else { continue };
        let lean = offline.mid.abs() / carry.mid.max(1.0);
        let within = (carry.mid * 0.06).clamp(5.0, 20.0).round();
        second.push((
            lean * 3.0,
            Challenge {
                kind: Kind::StraightWith { club: c.club.name.clone(), within },
                target: 8,
                reason: format!("Usually finishes {} of the line", if offline.mid < 0.0 { "left" } else { "right" }),
                done: None,
            },
        ));
        if c.club.kind != ClubKind::Driver {
            second.push((
                carry.width() / carry.mid.max(1.0),
                Challenge {
                    kind: Kind::NearUsual {
                        club: c.club.name.clone(),
                        usual: carry.mid.round(),
                        within: (carry.mid * 0.04).clamp(3.0, 8.0).round(),
                    },
                    target: 8,
                    reason: "One of your widest carry spreads".into(),
                    done: None,
                },
            ));
        }
    }
    second.sort_by(|x, y| y.0.total_cmp(&x.0));
    if !second.is_empty() {
        out.push(second.swap_remove(turn % second.len().min(3)).1);
    }

    let goals = settings.goals_on(week);
    let known = a.clubs.iter().filter(|c| c.full >= SMALL_SAMPLE).count() as u32;
    if known >= 5 && turn % 2 == 0 {
        out.push(Challenge {
            kind: Kind::ClubsUsed,
            target: known.min(8),
            reason: "Keeps the whole bag familiar".into(),
            done: None,
        });
    }
    if out.len() < 3 {
        out.push(Challenge {
            kind: Kind::Swings,
            target: (goals.swings * goals.days_per_week).max(20),
            reason: "Your swing goal on every planned day".into(),
            done: None,
        });
    }
    out
}

fn percent(rate: f64) -> String {
    format!("{:.0}%", rate * 100.0)
}
