// SPDX-License-Identifier: Apache-2.0
use crate::{
    model::{count, percent, short_date, today, App},
    ui::{
        icons::{Glyph, Icon},
        medal::Medal,
        parts::{BackButton, LevelRing, Meter, PageHead},
    },
};
use birdiebeat_core::{
    achievements::{self, Evaluator, Family, Metric, Status},
    progress,
    records::{self, Record, RecordKind},
    LengthUnit,
};
use dioxus::prelude::*;

#[component]
pub fn Awards() -> Element {
    let mut app = use_context::<App>();
    let analysis = app.analysis.read();
    let state = app.state.read();
    let xp = progress::xp_total(&analysis, &state);
    let level = progress::level(xp.total());
    let mut rules = Evaluator::new(&analysis, &state, today());
    let all: Vec<Status> = achievements::ALL.iter().map(|d| rules.status(d)).collect();
    let earned = all.iter().filter(|s| s.earned.is_some()).count();
    let mut latest: Vec<&Status> = all.iter().filter(|s| s.earned.is_some()).collect();
    latest.sort_by_key(|s| std::cmp::Reverse((s.earned, s.def.tier)));
    let mut near: Vec<&Status> = all.iter().filter(|s| s.earned.is_none() && !s.locked).collect();
    near.sort_by(|a, b| b.progress.total_cmp(&a.progress));
    if let Some(id) = *app.award.read() {
        if let Some(status) = all.iter().find(|s| s.def.id == id) {
            return rsx! { AwardDetail { status: status.clone() } };
        }
    }
    let parts = [
        ("Swings", xp.swings, "1 each"),
        ("Clean strikes", xp.clean, "2 each"),
        ("Practice minutes", xp.minutes, "1 each"),
        ("Closed rings", xp.rings, "25 each"),
        ("Goal weeks", xp.weeks, "50 each"),
        ("Challenges", xp.challenges, "100 each"),
        ("Awards", xp.awards, "50 to 400"),
    ];
    rsx! {
        PageHead { title: "Awards", sub: "{earned} of {all.len()} earned" }
        div { class: "awards-top",
            section { class: "card level",
                div { class: "level-top",
                    LevelRing { part: level.into as f64 / level.span as f64, number: level.number }
                    div {
                        span { class: "aside", "Level {level.number}" }
                        h2 { "{level.title}" }
                        p { "{count((level.span - level.into) as usize)} XP to level {level.number + 1}" }
                    }
                }
                if !near.is_empty() {
                    p { class: "aside near-title", "Closest to earning" }
                    ul { class: "near",
                        for s in near.into_iter().take(3) {
                            li { key: "{s.def.id}",
                                button { onclick: { let id = s.def.id; move |_| { app.award.set(Some(id)); crate::ui::scroll_to_top(); } },
                                    b { "{s.def.title}" }
                                    span { class: "aside", "{percent(s.progress.min(0.99))}" }
                                    Meter { part: s.progress, label: "{s.def.title} progress" }
                                }
                            }
                        }
                    }
                }
                details {
                    summary { "How XP adds up" Glyph { icon: Icon::Forward, size: 16 } }
                    ul { class: "xp",
                        for (name, value, rate) in parts {
                            li { key: "{name}", span { "{name}" } span { class: "aside", "{rate}" } b { "{count(value as usize)}" } }
                        }
                    }
                    p { class: "small", "Level n starts at 150 × n × (n − 1) XP." }
                }
            }
            section { class: "card latest",
                h2 { "Latest" }
                if latest.is_empty() {
                    p { "Your first medal arrives at 100 swings, or sooner if you strike five clean in a row." }
                }
                div { class: "latest-row",
                    for s in latest.iter().take(12) { AwardTile { key: "{s.def.id}", status: (*s).clone() } }
                }
            }
        }
        RecordsCard {}
        for family in Family::ALL {
            {
                let set: Vec<&Status> = all.iter().filter(|s| s.def.family == family).collect();
                let have = set.iter().filter(|s| s.earned.is_some()).count();
                let locked = set.iter().all(|s| s.locked);
                rsx! {
                    section { key: "{family:?}", class: "family",
                        header {
                            h2 { "{family.name()}" }
                            span { class: "aside", "{have} of {set.len()}" }
                        }
                        if locked {
                            p { class: "locked-line", Glyph { icon: Icon::Lock, size: 20 } "These need scores, which the shots file does not hold. Portal sync can fetch them." }
                        }
                        div { class: "award-grid",
                            for s in set { AwardTile { key: "{s.def.id}", status: s.clone() } }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn AwardTile(status: Status) -> Element {
    let mut app = use_context::<App>();
    let s = status;
    let id = s.def.id;
    let foot = match (s.earned, s.locked) {
        (Some(day), _) => short_date(day),
        (None, true) => "Needs sync".into(),
        (None, false) => percent(s.progress.min(0.99)),
    };
    rsx! {
        button {
            class: if s.earned.is_some() { "award" } else { "award todo" },
            "aria-label": "{s.def.title}. {s.def.text}. {foot}.",
            onclick: move |_| { app.award.set(Some(id)); crate::ui::scroll_to_top(); },
            Medal { def: s.def, earned: s.earned.is_some(), progress: s.progress }
            b { "{s.def.title}" }
            span { "{foot}" }
        }
    }
}

#[component]
fn AwardDetail(status: Status) -> Element {
    let app = use_context::<App>();
    let s = status;
    let unit = app.unit();
    let d = s.def;
    rsx! {
        article { class: "award-detail",
            BackButton { label: "Awards" }
            div { class: "award-stage", Medal { def: d, earned: s.earned.is_some(), progress: s.progress, scene: "-detail" } }
            h1 { "{d.title}" }
            p { class: "lead", "{d.text}." }
            dl { class: "card facts-grid",
                div { dt { "Tier" } dd { "{d.tier.name()}" } }
                div { dt { "Reward" } dd { "{d.tier.xp()}" span { "XP" } } }
                if let Some(day) = s.earned {
                    div { dt { "Earned" } dd { "{short_date(day)}" } }
                } else {
                    div { dt { "Progress" } dd { "{percent(s.progress.min(0.99))}" } }
                }
                if let Some(v) = s.value {
                    div { dt { if s.earned.is_some() { "Your best" } else { "So far" } } dd { "{value_text(d.metric, v, unit)}" } }
                }
            }
            if s.locked {
                p { class: "callout", Glyph { icon: Icon::Lock, size: 20 } span { "Scores are not in the shots file. This award opens up once portal sync has fetched a round." } }
            } else if s.earned.is_some() {
                p { class: "small", "Awards are yours for good. Importing more data never takes one away." }
            }
        }
    }
}

fn value_text(metric: Metric, v: f64, unit: LengthUnit) -> String {
    match metric {
        m if m.is_distance() => format!("{:.1} {}", unit.from_yards(v), unit.short()),
        Metric::BallSpeed => format!("{v:.0} mph"),
        Metric::DayCleanPercent | Metric::CarryGainPercent | Metric::GreensPercent => format!("{v:.0}%"),
        Metric::CleanGainPoints => format!("{v:+.0} points"),
        Metric::TotalMinutes => format!("{} min", count(v as usize)),
        Metric::StrokesGained => format!("{v:+.1}"),
        _ => count(v.max(0.0) as usize),
    }
}

#[component]
fn RecordsCard() -> Element {
    let app = use_context::<App>();
    let unit = app.unit();
    let list = records::records(&app.analysis.read());
    let text = |r: &Record| match r.kind {
        RecordKind::LongestCarry | RecordKind::LongestTotal => {
            (format!("{:.0}", unit.from_yards(r.value)), unit.short())
        }
        RecordKind::BallSpeed | RecordKind::ClubSpeed => (format!("{:.0}", r.value), "mph"),
        RecordKind::BestStrikeDay => (format!("{:.0}", r.value * 100.0), "%"),
        RecordKind::LongestDay => (format!("{:.0}", r.value), "min"),
        RecordKind::MostSwings | RecordKind::CleanRun => (format!("{:.0}", r.value), ""),
    };
    rsx! {
        section { class: "card records",
            h2 { "Personal records" }
            ul {
                for r in list.iter() {
                    {
                        let (value, suffix) = text(r);
                        let club = r.club.as_ref().map(|c| format!("{c}, ")).unwrap_or_default();
                        rsx! {
                            li { key: "{r.kind:?}",
                                div { b { "{r.kind.name()}" } span { "{club}{short_date(r.day)}" } }
                                p { class: "figure small-figure", strong { "{value}" } span { "{suffix}" } }
                            }
                        }
                    }
                }
            }
        }
    }
}
