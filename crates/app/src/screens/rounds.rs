// SPDX-License-Identifier: Apache-2.0
use super::{origin, origin_style, today::length};
use crate::{
    model::{friendly_day, percent, App},
    ui::{
        charts::Swings,
        icons::{Glyph, Icon},
        parts::{BackButton, Blank, PageHead},
    },
};
use birdiebeat_core::{analysis::Session, Measure, RoundScore};
use dioxus::prelude::*;
use std::collections::BTreeMap;

const PAGE: usize = 30;

#[component]
pub fn Rounds() -> Element {
    let app = use_context::<App>();
    let mut only_rounds = use_signal(|| false);
    let mut limit = use_signal(|| PAGE);
    let analysis = app.analysis.read();
    let open = app.round.read().clone();
    let rounds = analysis.sessions.iter().filter(|s| s.is_round()).count();
    let practice = analysis.sessions.len() - rounds;
    let list: Vec<Session> =
        analysis.sessions.iter().rev().filter(|s| !only_rounds() || s.is_round()).cloned().collect();
    let shown = open.as_deref().and_then(|id| analysis.session(id)).or(list.first()).cloned();
    let mut month = String::new();
    rsx! {
        div { class: if open.is_some() { "split open" } else { "split" },
            div { class: "split-list",
                PageHead { title: "Rounds", sub: "{rounds} rounds, {practice} practice sessions" }
                div { class: "segments", role: "group", "aria-label": "Show",
                    button { "aria-pressed": "{!only_rounds()}", onclick: move |_| only_rounds.set(false), "All" }
                    button { "aria-pressed": "{only_rounds()}", onclick: move |_| only_rounds.set(true), "Rounds only" }
                }
                if list.is_empty() {
                    Blank { icon: Icon::Rounds, title: "No rounds yet", text: "Your file only holds practice so far. Rounds on a course will appear here." }
                }
                ul { class: "rounds",
                    for s in list.iter().take(limit()) {
                        {
                            let name = s.start.format("%B %Y").to_string();
                            let fresh = name != month;
                            month = name.clone();
                            rsx! {
                                RoundRow { key: "{s.id}", month: fresh.then_some(name), session: s.clone(), current: shown.as_ref().is_some_and(|o| o.id == s.id) }
                            }
                        }
                    }
                }
                if list.len() > limit() {
                    button { class: "button quiet", onclick: move |_| limit += PAGE, "Show older" }
                }
            }
            if let Some(session) = shown {
                RoundDetail { key: "{session.id}", session }
            }
        }
    }
}

#[component]
fn RoundRow(session: Session, month: Option<String>, current: bool) -> Element {
    let mut app = use_context::<App>();
    let score = app.analysis.read().score_for(&session).and_then(|s| s.total);
    let id = session.id.clone();
    let when = format!("{}, {}", friendly_day(session.start.date()), session.start.format("%H:%M"));
    let rate = session.stats.clean_rate().map_or(String::new(), |r| format!(", {} clean", percent(r)));
    rsx! {
        if let Some(month) = month { li { class: "month", "{month}" } }
        li {
            button {
                class: "round-row", "aria-current": if current { "true" },
                onclick: move |e| app.open_round(&id, origin(&e)),
                span { class: if session.is_round() { "round-icon" } else { "round-icon practice" },
                    Glyph { icon: if session.is_round() { Icon::Rounds } else { Icon::Swing }, size: 20 }
                }
                span { class: "round-main",
                    b { "{session.title()}" }
                    span { "{when}{rate}" }
                }
                span { class: "round-value",
                    if let Some(total) = score { b { "{total}" } span { "score" } } else { b { "{session.stats.swings}" } span { "swings" } }
                }
            }
        }
    }
}

#[component]
fn RoundDetail(session: Session) -> Element {
    let app = use_context::<App>();
    let analysis = app.analysis.read();
    let unit = app.unit();
    let shots = &analysis.library.shots;
    let score = analysis.score_for(&session).cloned();
    let counted: Vec<usize> = session.shots.iter().copied().filter(|&i| analysis.flags[i].counts()).collect();
    let longest = counted
        .iter()
        .filter_map(|&i| Some((shots[i].club.clone(), shots[i].get(Measure::Carry)?)))
        .max_by(|a, b| a.1.total_cmp(&b.1));

    let mut holes: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
    for &i in &counted {
        if let Some(h) = shots[i].hole {
            holes.entry(h).or_default().push(i);
        }
    }
    let mut clubs: Vec<(String, usize, usize, usize)> = Vec::new();
    for &i in &counted {
        let name = &shots[i].club;
        let at = clubs.iter().position(|c| &c.0 == name).unwrap_or_else(|| {
            clubs.push((name.clone(), 0, 0, 0));
            clubs.len() - 1
        });
        clubs[at].1 += 1;
        clubs[at].2 += usize::from(analysis.flags[i].clean == Some(true));
        clubs[at].3 += usize::from(analysis.flags[i].clean.is_some());
    }
    clubs.sort_by_key(|c| std::cmp::Reverse(c.1));
    let most = clubs.first().map_or(1, |c| c.1);
    let s = &session.stats;
    rsx! {
        article { class: "detail", style: origin_style(*app.origin.read()),
            BackButton { label: "Rounds" }
            header { class: "detail-head",
                div {
                    h1 { "{session.title()}" }
                    p { {session.start.format("%A %-d %B %Y, %H:%M").to_string()} }
                }
            }
            dl { class: "card facts-grid four",
                div { dt { "Swings" } dd { "{s.swings}" } }
                div { dt { "Clean" } dd { {s.clean_rate().map_or("–".to_string(), percent)} } }
                div { dt { "Time" } dd { "{s.minutes()}" span { "min" } } }
                if let Some((club, carry)) = longest {
                    div { dt { "Longest carry" } dd { "{unit.from_yards(carry):.0}" span { "{unit.short()}, {club}" } } }
                }
            }
            if session.is_round() {
                ScoreCard { score }
            }
            if counted.len() >= 3 && !session.is_round() {
                section { class: "card",
                    h2 { "Swing by swing" }
                    p { class: "small", "Carry in the order you hit them." }
                    Swings {
                        swings: counted.iter().filter_map(|&i| {
                            let carry = shots[i].get(Measure::Carry)?;
                            let clean = analysis.flags[i].clean == Some(true);
                            Some((carry, clean, format!("{}, {}", shots[i].club, length(carry, unit))))
                        }).collect::<Vec<_>>(),
                    }
                }
            }
            div { class: "detail-grid",
                if !holes.is_empty() {
                    section { class: "card",
                        h2 { "Hole by hole" }
                        p { class: "small", "Shots recorded on each hole, with carry in {unit.short()}. Putts are not in the file." }
                        ol { class: "holes",
                            for (hole, list) in holes.iter() {
                                li { key: "{hole}",
                                    b { "{hole}" }
                                    div {
                                        for &i in list.iter() {
                                            span {
                                                key: "{i}",
                                                class: if analysis.flags[i].clean == Some(true) { "shot clean" } else { "shot" },
                                                title: "{shots[i].club}",
                                                {birdiebeat_core::Club::parse(&shots[i].club).short()}
                                                if let Some(c) = shots[i].get(Measure::Carry) { em { "{unit.from_yards(c):.0}" } }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        p { class: "key-line", span { class: "shot clean", "7i" } "marks a clean strike" }
                    }
                }
                section { class: "card",
                    h2 { "Clubs used" }
                    ul { class: "used",
                        for (name, n, clean, judged) in clubs.iter() {
                            li { key: "{name}",
                                span { "{name}" }
                                span { class: "used-bar", "aria-hidden": "true",
                                    i { class: "all", style: "width:{*n as f64 / most as f64 * 100.0}%" }
                                    i { class: "good", style: "width:{*clean as f64 / most as f64 * 100.0}%" }
                                }
                                span { class: "used-text", if *judged > 0 { "{clean} of {n} clean" } else { "{n} swings" } }
                            }
                        }
                    }
                }
            }
            if session.duplicates > 0 {
                p { class: "small", "{session.duplicates} rows at the end of holes repeat the shot before them. They are kept in your data and left out of these numbers." }
            }
            if let Some((_, carry)) = counted.iter().filter_map(|&i| Some((i, shots[i].get(Measure::Total)?))).max_by(|a, b| a.1.total_cmp(&b.1)) {
                p { class: "small", "Longest shot including roll: {length(carry, unit)}." }
            }
        }
    }
}

/// One decimal with a true minus sign.
fn signed(v: f64) -> String {
    format!("{v:+.1}").replace('-', "\u{2212}")
}

#[component]
fn ScoreCard(score: Option<RoundScore>) -> Element {
    let Some(score) = score else {
        return rsx! {
            section { class: "locked",
                Glyph { icon: Icon::Lock, size: 20 }
                p { b { "Score, putts and strokes gained" } " are not in the shots file. They appear only for rounds fetched with portal sync." }
            }
        };
    };
    let over = score.total.zip(score.par).map(|(t, p)| match t - p {
        0 => "level par".to_string(),
        d if d > 0 => format!("{d} over par"),
        d => format!("{} under par", -d),
    });
    let gained = score.gained;
    let mix = [
        ("eagle", score.eagles),
        ("birdie", score.birdies),
        ("par", score.pars),
        ("bogey", score.bogeys),
        ("double", score.doubles),
        ("other", score.others),
    ];
    rsx! {
        section { class: "card score",
            div { class: "score-top",
                if let Some(total) = score.total {
                    p { class: "figure big", strong { "{total}" } span { {over.unwrap_or_default()} } }
                }
                dl { class: "facts",
                    if let Some(p) = score.putts { div { dt { "Putts" } dd { "{p:.0}" } } }
                    if let Some(p) = score.fairways_pct { div { dt { "Fairways" } dd { "{p:.0}%" } } }
                    if let Some(p) = score.greens_pct { div { dt { "Greens" } dd { "{p:.0}%" } } }
                }
            }
            ul { class: "mix",
                for (name, n) in mix { if n > 0 { li { key: "{name}", b { "{n}" } if n == 1 { "{name}" } else { "{name}s" } } } }
            }
            if let Some(g) = gained {
                h2 { "Strokes gained" }
                ul { class: "gained",
                    for (name, v) in [("Tee", g.tee), ("Approach", g.approach), ("Around", g.around), ("Putting", g.putting)] {
                        li { key: "{name}",
                            span { "{name}" }
                            span { class: "gained-bar", "aria-hidden": "true",
                                i { class: if v < 0.0 { "loss" } else { "gain" }, style: "width:{(v.abs() / 4.0).min(1.0) * 50.0}%" }
                            }
                            b { {signed(v)} }
                        }
                    }
                }
            }
        }
    }
}
