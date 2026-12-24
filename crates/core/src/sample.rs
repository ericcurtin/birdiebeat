// SPDX-License-Identifier: Apache-2.0
//! Made-up rounds for trying the app. The same day always gives the same data.

use crate::{week_of, Library, Measure, RoundScore, Shot, StrokesGained};
use chrono::{Days, Duration, NaiveDate, NaiveDateTime};
use std::collections::BTreeMap;

const COURSES: [&str; 6] = [
    "Larkmoor Links",
    "Cedar Hollow",
    "Saltmarsh Dunes",
    "Old Quarry at Kestrel Ridge Championship Course",
    "Tannery Park",
    "Brackenfell",
];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }

    fn normal(&mut self) -> f64 {
        let u = self.next().max(1e-12);
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * self.next()).cos()
    }

    fn pick(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n - 1)
    }
}

struct Bag {
    name: &'static str,
    speed: f64,
    smash: f64,
    carry: f64,
    /// Share of centred strikes, usual miss in yards, and how far shots scatter sideways.
    centred: f64,
    lean: f64,
    wide: f64,
}

const fn bag(name: &'static str, speed: f64, smash: f64, carry: f64, centred: f64, lean: f64, wide: f64) -> Bag {
    Bag { name, speed, smash, carry, centred, lean, wide }
}

const BAG: [Bag; 12] = [
    bag("Driver", 97.0, 1.46, 228.0, 0.60, 11.0, 13.0),
    bag("3 Wood", 93.0, 1.43, 207.0, 0.58, 4.0, 12.0),
    bag("4 Hybrid", 89.0, 1.40, 188.0, 0.60, -2.0, 10.0),
    bag("5 Iron", 85.0, 1.345, 170.0, 0.36, 5.0, 11.0),
    bag("6 Iron", 83.0, 1.32, 160.0, 0.56, 1.0, 8.5),
    bag("7 Iron", 81.0, 1.295, 149.0, 0.70, -1.0, 7.0),
    bag("8 Iron", 79.0, 1.27, 138.0, 0.66, -1.0, 6.5),
    bag("9 Iron", 77.0, 1.245, 127.0, 0.64, -4.0, 5.5),
    bag("Pitching Wedge", 75.0, 1.195, 115.0, 0.68, 0.5, 4.5),
    bag("Gap Wedge", 73.0, 1.165, 101.0, 0.62, 0.0, 4.5),
    bag("Sand Wedge", 71.0, 1.115, 84.0, 0.60, -0.5, 4.0),
    bag("Lob Wedge", 69.0, 1.083, 68.0, 0.52, 0.0, 4.0),
];

struct Maker {
    rng: Rng,
    shots: Vec<Shot>,
    number: u32,
}

impl Maker {
    /// `form` runs from 0 at the start of the sample to 1 today.
    fn swing(&mut self, club: usize, form: f64, power: f64) -> BTreeMap<Measure, f64> {
        let c = &BAG[club];
        let r = &mut self.rng;
        let speed = c.speed * power * (0.975 + 0.03 * form) * (1.0 + 0.012 * r.normal());
        let clean = r.next() < c.centred - 0.09 + 0.16 * form;
        let smash =
            if clean { c.smash * (1.0 + 0.006 * r.normal()) } else { c.smash * (0.955 - 0.03 * r.normal().abs()) };
        let ratio = (speed * smash) / (c.speed * c.smash);
        let carry = c.carry * ratio.powf(1.25) * (1.0 + 0.012 * r.normal());
        let offline = power * (c.lean + c.wide * (1.15 - 0.25 * form) * r.normal());
        let height = carry * 0.13 + 6.0 + 1.5 * r.normal();
        let spin = 2300.0 + 620.0 * club as f64 + 220.0 * r.normal();
        let path = 1.2 + 1.6 * r.normal();
        let face = offline / carry * 45.0 + 0.6 * r.normal();
        let roll = 16.0 - 1.35 * club as f64;
        [
            (Measure::ClubSpeed, speed),
            (Measure::BallSpeed, speed * smash),
            (Measure::Smash, smash),
            (Measure::Carry, carry),
            (Measure::Total, carry + roll.max(1.0) + r.normal()),
            (Measure::Offline, offline),
            (Measure::PeakHeight, height),
            (Measure::BackSpin, spin),
            (Measure::LaunchAngle, 11.0 + 1.7 * club as f64 + r.normal()),
            (Measure::AttackAngle, if club == 0 { 1.4 } else { -3.6 } + 0.9 * r.normal()),
            (Measure::ClubPath, path),
            (Measure::FaceToPath, face - path * 0.4),
        ]
        .into_iter()
        .map(|(m, v)| (m, (v * 100.0).round() / 100.0))
        .collect()
    }

    fn add(
        &mut self,
        start: NaiveDateTime,
        at: NaiveDateTime,
        course: Option<&str>,
        hole: Option<(u16, u16)>,
        club: &str,
        values: BTreeMap<Measure, f64>,
    ) {
        self.number += 1;
        self.shots.push(Shot {
            key: format!("sample-{:06}", self.number),
            session: Shot::session_id(start, course),
            start,
            course: course.map(str::to_string),
            at,
            hole: hole.map(|h| h.0),
            hole_shot: hole.map(|h| h.1),
            number: Some(self.number),
            club: club.to_string(),
            values,
        });
    }

    fn practice(&mut self, start: NaiveDateTime, form: f64, balls: usize, focus: &[usize]) {
        let mut at = start;
        for n in 0..balls {
            let club = focus[n * focus.len() / balls];
            at += Duration::milliseconds(self.rng.between(24_000.0, 46_000.0) as i64);
            let values = self.swing(club, form, 1.0);
            self.add(start, at, None, None, BAG[club].name, values);
        }
    }

    fn round(&mut self, start: NaiveDateTime, form: f64, course: &str) {
        let mut at = start;
        for hole in 1..=18u16 {
            let length = match self.rng.pick(9) {
                0 | 1 => self.rng.between(135.0, 195.0),
                2 | 3 => self.rng.between(480.0, 545.0),
                _ => self.rng.between(330.0, 425.0),
            };
            let mut left: f64 = length;
            let mut shot = 0;
            let mut last_total = 0.0;
            while left > 25.0 && shot < 6 {
                shot += 1;
                at += Duration::milliseconds(self.rng.between(38_000.0, 82_000.0) as i64);
                let club = if shot == 1 && length > 300.0 {
                    0
                } else {
                    (1..BAG.len()).find(|i| BAG[*i].carry <= left + 6.0).unwrap_or(BAG.len() - 1)
                };
                let power = if club == BAG.len() - 1 { (left / BAG[club].carry).clamp(0.45, 1.0) } else { 1.0 };
                let values = self.swing(club, form, power);
                last_total = values[&Measure::Total];
                left = (left - last_total).abs();
                self.add(start, at, Some(course), Some((hole, shot)), BAG[club].name, values);
            }
            // Real files often end a hole with a wedge row that repeats the last total.
            if self.rng.next() < 0.6 {
                at += Duration::milliseconds(self.rng.between(15_000.0, 30_000.0) as i64);
                let values = [(Measure::Total, last_total)].into_iter().collect();
                self.add(start, at, Some(course), Some((hole, shot + 1)), "Lob Wedge", values);
            }
            at += Duration::seconds(20);
        }
    }
}

const WEEKS: u64 = 17;

/// Sessions ending on `today`, without scores, as a file import would give.
pub fn library(today: NaiveDate) -> Library {
    let mut maker = Maker { rng: Rng(0xB12D_1EBE), shots: Vec::new(), number: 0 };
    let first = week_of(today) - Days::new(7 * (WEEKS - 1));
    let span = (today - first).num_days().max(1) as f64;
    let mut played = 0;
    for week in 0..WEEKS {
        // One quiet week, so the sample shows a streak freeze at work.
        let days: &[u64] = match week {
            9 => &[3],
            w if w % 3 == 0 => &[1, 3, 5],
            _ => &[1, 5],
        };
        for d in days {
            let day = first + Days::new(week * 7 + d);
            if day >= today {
                continue;
            }
            let form = (day - first).num_days() as f64 / span;
            let minute = maker.rng.pick(50) as u32;
            let start = day.and_hms_opt(18, minute, 0).unwrap();
            if *d == 5 || (*d == 3 && week % 2 == 0) {
                maker.round(start, form, COURSES[played % COURSES.len()]);
                played += 1;
            } else {
                let from = maker.rng.pick(4);
                let focus = [from + 7, from + 4, from + 2, from];
                let balls = 56 + maker.rng.pick(36);
                maker.practice(start, form, balls, &focus);
            }
        }
    }
    let start = today.and_hms_opt(9, 12, 0).unwrap();
    maker.practice(start, 1.0, 78, &[9, 7, 5, 3, 0]);
    let mut library = Library::default();
    library.merge(maker.shots);
    library
}

/// The same sessions with made-up scores, as a sync would give.
pub fn library_with_scores(today: NaiveDate) -> Library {
    let mut library = library(today);
    let mut rng = Rng(77);
    let mut rounds: Vec<(NaiveDateTime, String)> =
        library.shots.iter().filter_map(|s| Some((s.start, s.course.clone()?))).collect();
    rounds.dedup();
    let count = rounds.len().max(1) as f64;
    let scores = rounds
        .into_iter()
        .enumerate()
        .map(|(i, (start, course))| {
            let form = i as f64 / count;
            let birdies = rng.pick(4) as u32;
            let doubles = 1 + rng.pick(4) as u32;
            let bogeys = 5 + rng.pick(5) as u32;
            let over = (bogeys + 2 * doubles) as i32 - birdies as i32;
            let mut part = |mean: f64| ((mean + 0.7 * rng.normal()) * 10.0).round() / 10.0;
            let (tee, approach, around, putting) = (part(-0.6 + form), part(-2.2 + 0.8 * form), part(-0.4), part(0.3));
            RoundScore {
                key: format!("sample-round-{i}"),
                start,
                course,
                round_type: "Stroke Play".into(),
                holes: Some(18),
                par: Some(72),
                total: Some(72 + over),
                net: None,
                putts: Some(29.0 + rng.pick(7) as f64),
                fairways_pct: Some(rng.between(35.0, 70.0).round()),
                greens_pct: Some(rng.between(28.0, 60.0).round()),
                eagles: 0,
                birdies,
                pars: 18 - birdies - bogeys - doubles,
                bogeys,
                doubles,
                others: 0,
                gained: Some(StrokesGained {
                    tee,
                    approach,
                    around,
                    putting,
                    total: ((tee + approach + around + putting) * 10.0).round() / 10.0,
                }),
                handicap: Some(((15.0 - 4.0 * form) * 10.0).round() / 10.0),
            }
        })
        .collect();
    library.merge_scores(scores);
    library
}

/// Writes shots in the layout of the portal's shots file.
pub fn to_csv(library: &Library) -> String {
    let columns: [(&str, Measure, &str); 12] = [
        ("Club Speed (mph)", Measure::ClubSpeed, ""),
        ("Ball Speed (mph)", Measure::BallSpeed, ""),
        ("Smash Factor", Measure::Smash, ""),
        ("Carry Dist (yd)", Measure::Carry, ""),
        ("Total Dist (yd)", Measure::Total, ""),
        ("Offline (yd)", Measure::Offline, "RL"),
        ("Peak Height (yd)", Measure::PeakHeight, ""),
        ("Back Spin", Measure::BackSpin, ""),
        ("VLA", Measure::LaunchAngle, ""),
        ("Club AoA", Measure::AttackAngle, ""),
        ("Club Path", Measure::ClubPath, ""),
        ("Face to Path", Measure::FaceToPath, "RL"),
    ];
    let quote = |s: String| {
        if s.contains([',', '"', '\n']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s
        }
    };
    let mut rows = vec![[
        "Shot Key",
        "Course Name",
        "Round Date",
        "Shot Time",
        "Hole",
        "Shot Number",
        "Global Shot Number",
        "Club Name",
    ]
    .into_iter()
    .chain(columns.iter().map(|c| c.0))
    .collect::<Vec<_>>()
    .join(",")];
    for s in library.shots.iter().rev() {
        let number = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
        let mut row = vec![
            s.key.clone(),
            s.course.clone().unwrap_or_default(),
            s.start.format("%A, %d %b %Y (%H:%M)").to_string(),
            s.at.format("'=\"%H:%M:%S%.3f\"").to_string(),
            number(s.hole.map(u32::from)),
            number(s.hole_shot.map(u32::from)),
            number(s.number),
            s.club.clone(),
        ];
        for (_, measure, sides) in &columns {
            let v = s.get(*measure).unwrap_or(0.0);
            row.push(match (*sides, v) {
                ("RL", v) if v > 0.0 => format!("{v:.2} R"),
                ("RL", v) if v < 0.0 => format!("{:.2} L", v.abs()),
                _ => format!("{v:.2}"),
            });
        }
        rows.push(row.into_iter().map(quote).collect::<Vec<_>>().join(","));
    }
    format!("\u{feff}{}", rows.join("\r\n"))
}
