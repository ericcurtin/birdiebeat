// SPDX-License-Identifier: Apache-2.0
//! Ranks what to work on. Every line carries the numbers behind it, and a gap that could easily be
//! chance is either marked as an early sign or not shown.

use crate::{
    analysis::{ClubStats, SMALL_SAMPLE, SOLID_SAMPLE},
    Analysis, ClubKind, LengthUnit,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Strike,
    Direction,
    Spread,
    Gained,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    Clear,
    Early,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Advice {
    pub area: Area,
    pub club: Option<String>,
    pub title: String,
    pub because: String,
    /// The player's number and what it is compared with, each from 0 to 1 on the same scale.
    pub bars: Option<Bars>,
    pub sample: usize,
    pub sample_unit: &'static str,
    pub practise: &'static str,
    pub confidence: Confidence,
    weight: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bars {
    pub mine: (String, f64),
    pub other: (String, f64),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub advice: Vec<Advice>,
    /// Clubs with too few full shots to judge, and how many there are.
    pub too_few: Vec<(String, usize)>,
    pub strength: Option<String>,
    pub rounds_with_gained: usize,
}

const MIN_GAINED_ROUNDS: usize = 3;

pub fn plan(a: &Analysis, unit: LengthUnit) -> Plan {
    let mut plan = Plan::default();
    let judged: usize = a.clubs.iter().map(|c| c.judged).sum();
    let clean: usize = a.clubs.iter().map(|c| c.clean).sum();
    let bag_rate = clean as f64 / judged.max(1) as f64;
    let mut spreads: Vec<f64> = a.clubs.iter().filter(|c| c.full >= SOLID_SAMPLE).filter_map(relative_spread).collect();
    spreads.sort_by(f64::total_cmp);
    let bag_spread = crate::analysis::quantile(&spreads, 0.5);

    for club in &a.clubs {
        if club.full < SMALL_SAMPLE {
            plan.too_few.push((club.club.name.clone(), club.full));
            continue;
        }
        plan.advice.extend(strike(club, bag_rate));
        plan.advice.extend(direction(club, unit));
        plan.advice.extend(spread(club, bag_spread, unit));
    }
    plan.advice.sort_by(|x, y| {
        (y.confidence == Confidence::Clear)
            .cmp(&(x.confidence == Confidence::Clear))
            .then(y.weight.total_cmp(&x.weight))
    });

    let gained: Vec<_> = a.library.scores.iter().rev().filter_map(|s| s.gained).take(10).collect();
    plan.rounds_with_gained = gained.len();
    if gained.len() >= MIN_GAINED_ROUNDS {
        if let Some(first) = strokes_gained(&gained) {
            plan.advice.insert(0, first);
        }
    }
    plan.advice.truncate(5);

    plan.strength = a
        .clubs
        .iter()
        .filter(|c| c.judged >= SOLID_SAMPLE)
        .filter_map(|c| Some((c, c.clean_rate()?)))
        .filter(|(c, rate)| rate - bag_rate > 1.64 * chance(bag_rate, c.judged))
        .max_by(|x, y| x.1.total_cmp(&y.1))
        .map(|(c, rate)| {
            format!(
                "{} is your most dependable strike: {:.0}% clean over {} swings.",
                c.club.name,
                rate * 100.0,
                c.judged
            )
        });
    plan
}

/// Standard error of a rate over `n` swings.
fn chance(rate: f64, n: usize) -> f64 {
    (rate * (1.0 - rate) / n.max(1) as f64).sqrt()
}

fn relative_spread(c: &ClubStats) -> Option<f64> {
    c.carry.filter(|r| r.mid > 0.0).map(|r| r.width() / r.mid)
}

fn confidence(clear: bool, n: usize) -> Confidence {
    if clear && n >= SOLID_SAMPLE {
        Confidence::Clear
    } else {
        Confidence::Early
    }
}

fn strike(c: &ClubStats, bag: f64) -> Option<Advice> {
    let rate = c.clean_rate().filter(|_| c.judged >= SMALL_SAMPLE)?;
    let gap = bag - rate;
    let noise = chance(bag, c.judged);
    if gap < 0.08 || gap < noise {
        return None;
    }
    Some(Advice {
        area: Area::Strike,
        club: Some(c.club.name.clone()),
        title: format!("Strike your {} more cleanly", c.club.name),
        because: format!(
            "{:.0}% of your {} swings are clean strikes. Across the bag it is {:.0}%.",
            rate * 100.0,
            c.club.name,
            bag * 100.0
        ),
        bars: Some(Bars {
            mine: (format!("{} {:.0}%", c.club.name, rate * 100.0), rate),
            other: (format!("Whole bag {:.0}%", bag * 100.0), bag),
        }),
        sample: c.judged,
        sample_unit: "judged swings",
        practise:
            "Hit ten at three-quarter pace and count only centred strikes. Add speed when seven of ten are clean.",
        confidence: confidence(gap > 1.64 * noise, c.judged),
        weight: gap * 2.0 + (c.judged as f64).sqrt() * 0.005,
    })
}

fn direction(c: &ClubStats, unit: LengthUnit) -> Option<Advice> {
    let (carry, offline) = (c.carry?, c.offline?);
    let sided = c.left + c.right;
    if sided < SMALL_SAMPLE || carry.mid <= 0.0 {
        return None;
    }
    let (side, many) = if offline.mid < 0.0 { ("left", c.left) } else { ("right", c.right) };
    let share = many as f64 / sided as f64;
    let lean = offline.mid.abs() / carry.mid;
    if share < 0.62 || lean < 0.02 {
        return None;
    }
    Some(Advice {
        area: Area::Direction,
        club: Some(c.club.name.clone()),
        title: format!("Straighten your {}", c.club.name),
        because: format!(
            "{:.0}% of your off-line {} shots finish {side}, typically {:.0} {} from the line.",
            share * 100.0,
            c.club.name,
            unit.from_yards(offline.mid.abs()),
            unit.short()
        ),
        bars: Some(Bars {
            mine: (format!("Misses {side} {:.0}%", share * 100.0), share),
            other: (format!("Other side {:.0}%", (1.0 - share) * 100.0), 1.0 - share),
        }),
        sample: sided,
        sample_unit: "off-line shots",
        practise: "Lay a club on the ground to check your aim, then hit two sets of ten to a single target.",
        confidence: confidence(share - 0.5 > 1.64 * chance(0.5, sided), sided),
        weight: lean * 4.0 + (share - 0.5) * 0.3,
    })
}

fn spread(c: &ClubStats, bag: Option<f64>, unit: LengthUnit) -> Option<Advice> {
    // Wedge distances vary on purpose.
    if c.club.kind == ClubKind::Wedge {
        return None;
    }
    let (carry, bag) = (c.carry?, bag?);
    let mine = relative_spread(c)?;
    if mine < bag * 1.3 || carry.width() < 8.0 {
        return None;
    }
    let scale = (mine * 1.25).max(0.01);
    Some(Advice {
        area: Area::Spread,
        club: Some(c.club.name.clone()),
        title: format!("Tighten your {} distances", c.club.name),
        because: format!(
            "The middle half of your {} shots carry {:.0} to {:.0} {}. For its length that is wider than the rest of your bag.",
            c.club.name, unit.from_yards(carry.low), unit.from_yards(carry.high), unit.short()
        ),
        bars: Some(Bars {
            mine: (format!("{} {:.0}% of carry", c.club.name, mine * 100.0), mine / scale),
            other: (format!("Typical club {:.0}%", bag * 100.0), bag / scale),
        }),
        sample: c.full,
        sample_unit: "full shots",
        practise: "Pick one carry number and hit ten to it. Note how many land within five yards.",
        confidence: confidence(mine > bag * 1.5, c.full),
        weight: (mine / bag - 1.0) * 0.25,
    })
}

fn strokes_gained(rounds: &[crate::StrokesGained]) -> Option<Advice> {
    let n = rounds.len() as f64;
    let mean = |f: fn(&crate::StrokesGained) -> f64| rounds.iter().map(f).sum::<f64>() / n;
    let mut areas = [
        (
            "off the tee",
            mean(|g| g.tee),
            "Play your first ten practice balls as tee shots, with a fairway in mind and one ball for each.",
        ),
        (
            "on approach",
            mean(|g| g.approach),
            "Practise the approach distance you face most, changing club every shot.",
        ),
        ("around the green", mean(|g| g.around), "Drop balls at 10, 20 and 30 yards and play one from each in turn."),
        ("putting", mean(|g| g.putting), "Putt ten from six feet and ten from thirty, and note your makes and leaves."),
    ];
    areas.sort_by(|x, y| x.1.total_cmp(&y.1));
    let (worst, best) = (areas[0], areas[3]);
    if worst.1 >= 0.0 {
        return None;
    }
    let scale = worst.1.abs().max(best.1.abs()).max(0.1);
    Some(Advice {
        area: Area::Gained,
        club: None,
        title: format!("Win back strokes {}", worst.0),
        because: format!(
            "You lose {:.1} strokes a round {} over your last {} synced rounds, more than in any other area.",
            worst.1.abs(),
            worst.0,
            rounds.len()
        ),
        bars: Some(Bars {
            mine: (format!("{} \u{2212}{:.1}", capital(worst.0), worst.1.abs()), worst.1.abs() / scale),
            other: (
                format!("{} {}{:.1}", capital(best.0), if best.1 < 0.0 { "\u{2212}" } else { "+" }, best.1.abs()),
                best.1.abs() / scale,
            ),
        }),
        sample: rounds.len(),
        sample_unit: "rounds",
        practise: worst.2,
        confidence: if rounds.len() >= 5 { Confidence::Clear } else { Confidence::Early },
        weight: 1.0,
    })
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}
