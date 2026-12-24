// SPDX-License-Identifier: Apache-2.0
use birdiebeat_core::{
    achievements::{self, Evaluator, Family},
    challenges, coach, progress, recap, records, sample,
    store::{State, Store},
    week_of, Analysis, Goals, LengthUnit, Library, Measure, Shot,
};
use chrono::{Days, Duration, NaiveDate};
use std::collections::BTreeSet;

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn today() -> NaiveDate {
    day(2026, 6, 18)
}

/// `n` practice swings with one club on a day.
fn session(on: NaiveDate, n: u32, club: &str, carry: f64) -> Vec<Shot> {
    let start = on.and_hms_opt(18, 0, 0).unwrap();
    (0..n)
        .map(|i| Shot {
            key: format!("{on}-{club}-{i}"),
            session: Shot::session_id(start, None),
            start,
            course: None,
            at: start + Duration::seconds(30 * i64::from(i)),
            hole: None,
            hole_shot: None,
            number: Some(i),
            club: club.into(),
            values: [(Measure::Carry, carry), (Measure::Offline, 2.0)].into(),
        })
        .collect()
}

fn library_on(days: &[NaiveDate]) -> Library {
    let mut library = Library::default();
    for d in days {
        library.merge(session(*d, 5, "7 Iron", 150.0));
    }
    library
}

#[test]
fn there_are_enough_awards_and_ids_are_unique() {
    let ids: BTreeSet<_> = achievements::ALL.iter().map(|d| d.id).collect();
    assert_eq!(ids.len(), achievements::ALL.len());
    assert!(ids.len() >= 40);
    for family in Family::ALL {
        assert!(achievements::ALL.iter().filter(|d| d.family == family).count() >= 3);
    }
}

#[test]
fn refresh_is_idempotent_and_never_revokes() {
    let library = sample::library(today());
    let mut state = State::default();
    let first = state.refresh(&library, today());
    assert!(first.len() >= 15, "{}", first.len());
    let once = state.clone();
    assert!(state.refresh(&library, today()).is_empty());
    assert_eq!(state, once);
    // Even with less data than before, what was earned stays.
    state.refresh(&library_on(&[today()]), today());
    for (id, award) in &once.awards {
        assert_eq!(state.awards.get(id), Some(award));
    }
}

#[test]
fn awards_carry_the_day_the_data_met_them() {
    let days: Vec<_> = (0..30).map(|i| day(2026, 3, 2) + Days::new(i)).collect();
    let library = library_on(&days);
    let mut state = State::default();
    state.refresh(&library, today());
    // Five swings a day reach 100 on day twenty.
    assert_eq!(state.awards["swings-100"].on, days[19]);
}

#[test]
fn score_awards_are_locked_without_a_sync() {
    let library = sample::library(today());
    let state = State::default();
    let a = Analysis::new(&library);
    let mut rules = Evaluator::new(&a, &state, today());
    for d in achievements::ALL {
        let s = rules.status(d);
        assert_eq!(s.locked, d.family == Family::Scoring, "{}", d.id);
        assert!((0.0..=1.0).contains(&s.progress));
    }
    let mut state = State::default();
    state.refresh(&sample::library_with_scores(today()), today());
    assert!(state.awards.contains_key("birdie-1"));
}

#[test]
fn a_streak_needs_the_weekly_goal_and_survives_one_missed_week() {
    let monday = day(2026, 1, 5);
    let week = |n: u64| monday + Days::new(7 * n);
    let mut days = Vec::new();
    for w in [0, 1, 2, 3, 5] {
        days.extend([week(w), week(w) + Days::new(3)]);
    }
    let library = library_on(&days);
    let a = Analysis::new(&library);
    let state = State::default();
    let s = progress::streak(&a, &state, week(3) + Days::new(4));
    assert_eq!((s.weeks, s.freeze), (4, true));
    // Week four was missed; the freeze is spent and the count holds.
    let s = progress::streak(&a, &state, week(5) + Days::new(4));
    assert_eq!((s.weeks, s.freeze), (5, false));
    assert_eq!(s.frozen_weeks, [week(4)]);
    // An unfinished week does not break anything, two missed ones do.
    assert_eq!(progress::streak(&a, &state, week(6)).weeks, 5);
    assert_eq!(progress::streak(&a, &state, week(7)).weeks, 0);
}

#[test]
fn changing_a_goal_leaves_the_past_alone() {
    let mut state = State::default();
    let days = [day(2026, 1, 5), day(2026, 1, 6), day(2026, 1, 12), day(2026, 1, 13)];
    let library = library_on(&days);
    let a = Analysis::new(&library);
    assert_eq!(progress::streak(&a, &state, day(2026, 1, 14)).weeks, 2);
    state.settings.set_goals(day(2026, 1, 19), Goals { days_per_week: 5, ..Goals::default() });
    let s = progress::streak(&a, &state, day(2026, 1, 20));
    assert_eq!((s.weeks, s.goal_days), (2, 5));
}

#[test]
fn levels_follow_the_published_formula() {
    assert_eq!(progress::xp_to_reach(1), 0);
    assert_eq!(progress::xp_to_reach(2), 300);
    assert_eq!(progress::xp_to_reach(5), 3000);
    let l = progress::level(3100);
    assert_eq!((l.number, l.into, l.span), (5, 100, 1500));
}

#[test]
fn challenges_depend_only_on_earlier_data() {
    let library = sample::library(today());
    let settings = Default::default();
    let set = challenges::generate(&library, &settings, today());
    assert_eq!(set.len(), 3);
    assert_eq!(set, challenges::generate(&library, &settings, today()));
    let mut more = library.clone();
    more.merge(session(today(), 40, "Driver", 200.0));
    assert_eq!(set, challenges::generate(&more, &settings, today()));
}

#[test]
fn the_coach_admits_small_samples() {
    let mut library = Library::default();
    library.merge(session(today(), 6, "7 Iron", 150.0));
    let plan = coach::plan(&Analysis::new(&library), LengthUnit::Yards);
    assert!(plan.advice.is_empty());
    assert_eq!(plan.too_few, [("7 Iron".to_string(), 6)]);
}

#[test]
fn the_coach_finds_the_planted_weaknesses() {
    let library = sample::library(today());
    let plan = coach::plan(&Analysis::new(&library), LengthUnit::Yards);
    let titles: Vec<_> = plan.advice.iter().map(|a| a.title.as_str()).collect();
    assert!(titles.contains(&"Strike your 5 Iron more cleanly"), "{titles:?}");
    assert!(titles.contains(&"Straighten your Driver"), "{titles:?}");
    let synced = sample::library_with_scores(today());
    let plan = coach::plan(&Analysis::new(&synced), LengthUnit::Yards);
    assert_eq!(plan.advice[0].area, coach::Area::Gained);
}

#[test]
fn recap_and_records_agree_with_the_days() {
    let library = sample::library(today());
    let mut state = State::default();
    state.refresh(&library, today());
    let a = Analysis::new(&library);
    let r = recap::recap(&a, &state, today());
    assert_eq!(r.total.swings, r.per_day.iter().sum::<u32>());
    assert_eq!(r.week, week_of(today()));
    let best = records::records(&a);
    assert!(best.len() >= 7);
    let most = a.days.values().map(|d| d.swings).max().unwrap();
    assert!(best.iter().any(|r| r.value == f64::from(most)));
}

#[test]
fn practice_time_caps_long_breaks() {
    let mut library = Library::default();
    let mut shots = session(today(), 3, "7 Iron", 150.0);
    shots[2].at += Duration::hours(1);
    library.merge(shots);
    // One minute for the first swing, 30 seconds, then a break capped at three minutes.
    assert_eq!(Analysis::new(&library).total().seconds, 60 + 30 + 180);
}

#[test]
fn storage_survives_a_crash_at_any_point() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path());
    let first = library_on(&[day(2026, 1, 5)]);
    let second = library_on(&[day(2026, 1, 5), day(2026, 1, 6)]);
    store.save_library(&first).unwrap();
    store.save_library(&second).unwrap();
    assert_eq!(store.load_library(), second);

    let path = dir.path().join("library.json");
    let whole = std::fs::read(&path).unwrap();
    // A torn temporary file is ignored.
    std::fs::write(dir.path().join("library.json.tmp"), &whole[..whole.len() / 2]).unwrap();
    assert_eq!(store.load_library(), second);
    // A torn main file falls back to the last good copy, for every cut point.
    for cut in (0..whole.len()).step_by(37) {
        std::fs::write(&path, &whole[..cut]).unwrap();
        assert_eq!(store.load_library(), first, "cut at {cut}");
    }
    // Saving over a torn file must not replace the good backup with it.
    store.save_library(&second).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(store.load_library(), first);

    store.erase().unwrap();
    assert!(store.load_library().is_empty());
    assert_eq!(Store::memory().load_library(), Library::default());
}

#[test]
#[ignore = "prints the sample for tuning"]
fn show_sample() {
    let library = sample::library(today());
    let mut state = State::default();
    state.refresh(&library, today());
    let a = Analysis::new(&library);
    println!("today {:?} total {:?}", a.day(today()), a.total());
    println!("xp {:?} {:?}", progress::xp_total(&a, &state), progress::level(progress::xp_total(&a, &state).total()));
    println!("streak {:?}", progress::streak(&a, &state, today()));
    println!("awards {} {:?}", state.awards.len(), state.awards.iter().rev().take(4).collect::<Vec<_>>());
    println!("{:#?}", state.challenges);
    for c in &a.clubs {
        println!(
            "{:16} n={} full={} clean={:.2} carry={:?} off={:?}",
            c.club.name,
            c.swings,
            c.full,
            c.clean_rate().unwrap_or(0.0),
            c.carry,
            c.offline
        );
    }
    println!("{:#?}", coach::plan(&a, LengthUnit::Yards));
}

#[test]
fn the_strike_sentence_matches_its_range() {
    use birdiebeat_core::insight::{strike, Standing};
    let library = sample::library(today());
    let a = Analysis::new(&library);
    for p in a.strike_history() {
        let s = strike(&a, p.day);
        assert!(s.points.len() <= 10);
        match (s.standing, s.usual) {
            (Some(Standing::Above), Some(r)) => assert!(p.value > r.high),
            (Some(Standing::Below), Some(r)) => assert!(p.value < r.low),
            (Some(Standing::Within), Some(r)) => assert!((r.low..=r.high).contains(&p.value)),
            (None, usual) => assert!(usual.is_none()),
            other => panic!("{other:?}"),
        }
    }
    assert!(strike(&a, day(2020, 1, 1)).points.is_empty());
}
