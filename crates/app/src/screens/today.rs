// SPDX-License-Identifier: Apache-2.0
use crate::{
    model::{count, friendly_day, percent, short_date, today, App, Screen},
    ui::{
        charts::{Point, Trend},
        icons::{Glyph, Icon},
        medal::Medal,
        parts::{Meter, PageHead, Tag},
        rings::{DayDot, Rings},
    },
};
use birdiebeat_core::{
    achievements::{self, Evaluator},
    analysis::Day,
    insight::{self, Standing},
    progress::{self, Week},
    recap, week_of, Goals, LengthUnit, Measure,
};
use chrono::Days;
use dioxus::prelude::*;

#[component]
pub fn Today() -> Element {
    let app = use_context::<App>();
    let day = app.shown_day();
    let stats = app.analysis.read().day(day);
    let goals = app.state.read().settings.goals_on(day);
    rsx! {
        div { class: "today-head",
            PageHead { title: friendly_day(day), sub: day.format("%A %-d %B").to_string() }
            WeekStrip {}
        }
        div { class: "today",
            section { class: "hero", "aria-label": "Rings",
                Rings { day: stats, goals }
                GoalList { stats, goals }
            }
            StrikeCard {}
            StreakCard {}
            ChallengeCard {}
            RecapCard {}
            NextAward {}
        }
    }
}

#[component]
fn WeekStrip() -> Element {
    let mut app = use_context::<App>();
    let shown = app.shown_day();
    let week = week_of(shown);
    let analysis = app.analysis.read();
    let state = app.state.read();
    let next = week + Days::new(7);
    rsx! {
        div { class: "week", role: "group", "aria-label": "Week of {short_date(week)}",
            button { class: "icon-button", "aria-label": "Previous week", onclick: move |_| app.day.set(Some(shown - Days::new(7))),
                Glyph { icon: Icon::Back, size: 20 }
            }
            for i in 0..7u64 {
                {
                    let day = week + Days::new(i);
                    let stats = analysis.day(day);
                    let goals = state.settings.goals_on(day);
                    let part = stats.rings(&goals)[0];
                    let future = day > today();
                    let name = day.format("%A %-d %B").to_string();
                    let letter = &name[..1];
                    rsx! {
                        button {
                            key: "{day}",
                            class: "day", disabled: future,
                            "aria-pressed": "{day == shown}",
                            "aria-label": "{name}, {stats.swings} swings, {stats.closed(&goals)} of 3 rings closed",
                            onclick: move |_| app.day.set(Some(day)),
                            span { "{letter}" }
                            DayDot { part, closed: stats.closed(&goals) == 3 }
                        }
                    }
                }
            }
            button { class: "icon-button", "aria-label": "Next week", disabled: next > today(),
                onclick: move |_| app.day.set(Some((shown + Days::new(7)).min(today()))),
                Glyph { icon: Icon::Forward, size: 20 }
            }
        }
    }
}

#[component]
fn GoalList(stats: Day, goals: Goals) -> Element {
    let rows = [
        ("swings", Icon::Swing, "Swings", stats.swings, goals.swings),
        ("strikes", Icon::Strike, "Clean", stats.clean, goals.clean),
        ("minutes", Icon::Clock, "Minutes", stats.minutes(), goals.minutes),
    ];
    rsx! {
        dl { class: "goals",
            for (hue, icon, name, have, goal) in rows {
                div { key: "{hue}", class: "goal {hue}",
                    dt { Glyph { icon, size: 20 } "{name}" }
                    dd {
                        strong { "{have}" }
                        span { "/ {goal}" }
                        if have >= goal { span { class: "goal-done", "aria-label": "Goal met", Glyph { icon: Icon::Check, size: 16 } } }
                    }
                    Meter { part: f64::from(have) / f64::from(goal.max(1)), hue, label: "{name} goal" }
                }
            }
        }
    }
}

#[component]
fn StrikeCard() -> Element {
    let app = use_context::<App>();
    let insight = insight::strike(&app.analysis.read(), app.shown_day());
    let points: Vec<Point> = insight
        .points
        .iter()
        .map(|p| Point {
            label: short_date(p.day),
            value: p.value,
            text: format!("{} of {}", percent(p.value), p.shots),
        })
        .collect();
    let arrow = match insight.standing {
        Some(Standing::Above) => Some(Icon::Up),
        Some(Standing::Below) => Some(Icon::Down),
        _ => None,
    };
    let rate = insight.points.last().filter(|p| p.day == app.shown_day()).map(|p| percent(p.value));
    rsx! {
        section { class: "card insight",
            div { class: "card-head",
                h2 { "{insight.title}" }
                if let Some(rate) = rate {
                    span { class: "reading", "aria-hidden": "true",
                        if let Some(icon) = arrow { Glyph { icon, size: 20 } }
                        "{rate}"
                    }
                }
            }
            p { "{insight.text}" }
            if points.len() > 1 { Trend {
                points,
                band: insight.usual.map(|r| (r.low, r.high)),
                band_text: insight.usual.map(|r| (percent(r.low), percent(r.high))),
                hue: "strikes",
                label: "Clean-strike rate by day. {insight.text}",
            } }
        }
    }
}

#[component]
fn StreakCard() -> Element {
    let app = use_context::<App>();
    let s = progress::streak(&app.analysis.read(), &app.state.read(), today());
    let left = s.goal_days.saturating_sub(s.active_days);
    let recent = s.weeks_played[s.weeks_played.len().saturating_sub(12)..].to_vec();
    let recent_weeks = recent.len();
    let met = recent.iter().filter(|w| w.1 == Week::Met).count();
    let frozen = recent.iter().filter(|w| w.1 == Week::Frozen).count();
    let days = |n: u32| if n == 1 { "1 day".to_string() } else { format!("{n} days") };
    let text = match (s.weeks, left) {
        (_, 0) => "This week counts. Come back next week to keep it going.".to_string(),
        (0, n) => format!("Play on {} this week to start a streak.", days(n)),
        (_, n) => format!("Play on {} more this week to extend it.", days(n)),
    };
    rsx! {
        section { class: "card streak",
            div { class: "card-head",
                h2 { "Weekly streak" }
                if s.freeze {
                    Tag { icon: Icon::Freeze, hue: "minutes", text: "Freeze ready" }
                }
            }
            div { class: "streak-row",
                p { class: "figure", strong { "{s.weeks}" } span { if s.weeks == 1 { "week" } else { "weeks" } } }
                div { class: "pips-side",
                div { class: "pips", role: "img", "aria-label": "{s.active_days} of {s.goal_days} active days this week",
                    for i in 0..s.goal_days.max(s.active_days) {
                        i { key: "{i}", class: if i < s.active_days { "on" } else { "" },
                            if i < s.active_days { Glyph { icon: Icon::Check, size: 16 } }
                        }
                    }
                }
                span { "aria-hidden": "true", "{s.active_days} of {s.goal_days} days" }
                }
            }
            div { class: "weeks", role: "img", "aria-label": "Last {recent_weeks} weeks: {met} met the goal, {frozen} covered by a freeze",
                for (week, state) in recent {
                    i { key: "{week}", class: match state { Week::Met => "met", Week::Frozen => "frozen", Week::Missed => "missed", Week::Open => "open" },
                        if state == Week::Frozen { Glyph { icon: Icon::Freeze, size: 16 } }
                    }
                }
            }
            div { class: "weeks-ends", "aria-hidden": "true",
                span { if recent_weeks > 1 { "{recent_weeks} weeks" } }
                span { "This week" }
            }
            p { "{text}" }
            if !s.freeze {
                p { class: "small", "{progress::FREEZE_WEEKS - s.towards_freeze} more goal weeks earn a freeze, which covers one missed week." }
            }
        }
    }
}

#[component]
fn ChallengeCard() -> Element {
    let app = use_context::<App>();
    let week = week_of(today());
    let state = app.state.read();
    let analysis = app.analysis.read();
    let unit = app.unit();
    let set = state.challenges.get(&week).cloned().unwrap_or_default();
    let left = 7 - (today() - week).num_days();
    if set.is_empty() {
        return rsx! {};
    }
    rsx! {
        section { class: "card challenges",
            div { class: "card-head",
                h2 { "This week's challenges" }
                span { class: "aside", if left == 1 { "Last day" } else { "{left} days left" } }
            }
            ul {
                for (i, c) in set.iter().enumerate() {
                    {
                        let have = if c.done.is_some() { c.target } else { c.progress(&analysis, week).0 };
                        let title = c.title(unit);
                        rsx! {
                            li { key: "{i}", class: if c.done.is_some() { "done" } else { "" },
                                div { class: "challenge-line",
                                    b { "{title}" }
                                    span { class: "challenge-count",
                                        if c.done.is_some() { Glyph { icon: Icon::Check, size: 16 } "+{progress::XP_CHALLENGE} XP" } else { "{have} / {c.target}" }
                                    }
                                }
                                Meter { part: f64::from(have) / f64::from(c.target.max(1)), label: title.clone() }
                                p { "{c.reason}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn RecapCard() -> Element {
    let app = use_context::<App>();
    let analysis = app.analysis.read();
    let state = app.state.read();
    let unit = app.unit();
    let r = recap::recap(&analysis, &state, app.shown_day());
    let peak = r.per_day.iter().copied().max().unwrap_or(0).max(1);
    let change = |now: f64, before: f64| match now - before {
        d if before == 0.0 || d == 0.0 => String::new(),
        d => format!("{:.0} {}", d.abs(), if d > 0.0 { "more" } else { "fewer" }),
    };
    let points = |now: f64, before: f64| match now.round() - before.round() {
        0.0 => String::new(),
        d => format!("{:.0} pt {}", d.abs(), if d > 0.0 { "up" } else { "down" }),
    };
    let rate = r.total.clean_rate().map(|v| v * 100.0);
    let rate_before = r.before.clean_rate().map(|v| v * 100.0);
    let end = r.week + Days::new(6);
    let best = r.best.and_then(|s| Some((s.club.clone(), s.get(Measure::Carry)?)));
    let facts = [
        (count(r.total.swings as usize), "swings", change(f64::from(r.total.swings), f64::from(r.before.swings))),
        (
            rate.map_or("–".into(), |v| format!("{v:.0}%")),
            "clean",
            match (rate, rate_before) {
                (Some(a), Some(b)) => points(a, b),
                _ => String::new(),
            },
        ),
        (r.total.minutes().to_string(), "minutes", change(f64::from(r.total.minutes()), f64::from(r.before.minutes()))),
        (count(r.xp as usize), "XP", String::new()),
    ];
    rsx! {
        section { class: "card recap",
            div { class: "card-head",
                h2 { "Week in review" }
                span { class: "aside", "{short_date(r.week)} to {short_date(end)}" }
            }
            div { class: "recap-days", role: "img", "aria-label": "Swings each day from Monday: {r.per_day:?}",
                for (i, n) in r.per_day.iter().enumerate() {
                    div { key: "{i}",
                        span { class: "recap-count", if *n > 0 { "{n}" } }
                        i { class: if *n > 0 { "bar" } else { "bar none" }, style: "height:{(*n as f64 / peak as f64 * 64.0).max(4.0)}px;--n:{i}" }
                        span { {["M", "T", "W", "T", "F", "S", "S"][i]} }
                    }
                }
            }
            dl { class: "facts week-facts",
                for (value, name, delta) in facts {
                    div { key: "{name}",
                        dt { "{name}" }
                        dd { "{value}" }
                        if !delta.is_empty() { dd { class: "delta", "{delta}" } }
                    }
                }
            }
            if let Some((club, carry)) = best {
                p { "Longest carry: " b { "{length(carry, unit)}" } " with your {club}." }
            }
        }
    }
}

pub fn length(yards: f64, unit: LengthUnit) -> String {
    format!("{:.0} {}", unit.from_yards(yards), unit.short())
}

/// The unearned award that is closest to done.
#[component]
fn NextAward() -> Element {
    let mut app = use_context::<App>();
    let analysis = app.analysis.read();
    let state = app.state.read();
    let mut rules = Evaluator::new(&analysis, &state, today());
    let next = achievements::ALL
        .iter()
        .map(|d| rules.status(d))
        .filter(|s| s.earned.is_none() && !s.locked)
        .max_by(|a, b| a.progress.total_cmp(&b.progress));
    let Some(next) = next else { return rsx! {} };
    let id = next.def.id;
    rsx! {
        button {
            class: "card next-award",
            onclick: move |_| { app.go(Screen::Awards); app.award.set(Some(id)); },
            Medal { def: next.def, earned: false, progress: next.progress }
            div {
                span { class: "aside", "Next award" }
                h2 { "{next.def.title}" }
                p { "{next.def.text}" }
                span { class: "aside", "{percent(next.progress)} there, +{next.def.tier.xp()} XP" }
            }
            Glyph { icon: Icon::Forward, size: 20 }
        }
    }
}
