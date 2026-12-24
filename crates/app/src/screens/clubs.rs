// SPDX-License-Identifier: Apache-2.0
use super::{origin, origin_style};
use crate::{
    model::{friendly_day, percent, short_date, App},
    ui::{
        charts::{Balance, Dispersion, Point, Trend},
        icons::{Glyph, Icon},
        parts::{BackButton, Count, PageHead},
    },
};
use birdiebeat_core::analysis::{ClubStats, Range, SMALL_SAMPLE};
use dioxus::prelude::*;

#[component]
pub fn Clubs() -> Element {
    let app = use_context::<App>();
    let analysis = app.analysis.read();
    let clubs = &analysis.clubs;
    let open = app.club.read().clone();
    // Wide windows always show a club beside the list.
    let shown =
        open.as_deref().and_then(|name| analysis.club(name)).or_else(|| clubs.iter().max_by_key(|c| c.full)).cloned();
    let unit = app.unit();
    let top = clubs.iter().filter_map(|c| c.carry.map(|r| r.high)).fold(1.0, f64::max) * 1.04;
    let shots: usize = clubs.iter().map(|c| c.swings).sum();
    rsx! {
        div { class: if open.is_some() { "split open" } else { "split" },
            div { class: "split-list",
                PageHead { title: "Clubs", sub: format!("{} club{}, {} swings", clubs.len(), if clubs.len() == 1 { "" } else { "s" }, crate::model::count(shots)) }
                div { class: "ladder-head", "aria-hidden": "true",
                    span { "Usual carry and middle half" }
                    span { "Clean" }
                }
                ul { class: "ladder",
                    for c in clubs.iter() {
                        LadderRow {
                            key: "{c.club.name}",
                            club: c.clone(), top,
                            current: shown.as_ref().is_some_and(|s| s.club == c.club),
                        }
                    }
                }
                p { class: "small", "Carry in {unit.short()}. Putts and repeated rows are left out." }
            }
            if let Some(club) = shown {
                ClubDetail { key: "{club.club.name}", club }
            }
        }
    }
}

#[component]
fn LadderRow(club: ClubStats, top: f64, current: bool) -> Element {
    let mut app = use_context::<App>();
    let unit = app.unit();
    let name = club.club.name.clone();
    let carry = club.carry;
    let rate = club.clean_rate();
    let label = format!(
        "{name}. Usual carry {}. {} clean. {} swings.",
        carry.map_or("not measured".into(), |r| super::today::length(r.mid, unit)),
        rate.map_or("Strike not judged,".into(), percent),
        club.swings
    );
    rsx! {
        li {
            button {
                class: "ladder-row", "aria-label": "{label}", "aria-current": if current { "true" },
                onclick: move |e| app.open_club(&name, origin(&e)),
                span { class: "code", "{club.club.short()}" }
                span { class: "ladder-main",
                    span { class: "ladder-name", "{club.club.name}" }
                    if let Some(r) = carry {
                        span { class: "ladder-bar", "aria-hidden": "true",
                            i { class: "range", style: "left:{r.low / top * 100.0}%;width:{r.width() / top * 100.0}%" }
                            i { class: "mid", style: "left:{r.mid / top * 100.0}%" }
                        }
                    }
                }
                span { class: "ladder-carry",
                    if let Some(r) = carry { "{unit.from_yards(r.mid):.0}" } else { "–" }
                }
                span { class: "ladder-rate",
                    if club.small_sample() { "{club.full}/{SMALL_SAMPLE}" } else if let Some(r) = rate { "{percent(r)}" } else { "–" }
                }
            }
        }
    }
}

#[component]
fn ClubDetail(club: ClubStats) -> Element {
    let app = use_context::<App>();
    let unit = app.unit();
    let name = &club.club.name;
    let u = unit.short();
    let len = |yards: f64| format!("{:.0}", unit.from_yards(yards));
    let trend: Vec<Point> = tail(&club.trend, 10)
        .iter()
        .map(|p| Point { label: short_date(p.day), value: p.value, text: format!("{} {u}", len(p.value)) })
        .collect();
    let strikes: Vec<Point> = tail(&club.clean_trend, 10)
        .iter()
        .map(|p| Point {
            label: short_date(p.day),
            value: p.value,
            text: format!("{} of {}", percent(p.value), p.shots),
        })
        .collect();
    let usual = Range::of(&club.clean_trend.iter().map(|p| p.value).collect::<Vec<_>>())
        .filter(|_| club.clean_trend.len() >= 5);
    let small = club.small_sample();
    let headline = headline(&club, unit);
    let facts: Vec<(&str, String, &str)> = [
        ("Clean strikes", club.clean_rate().map(percent), ""),
        ("Middle half", club.carry.map(|r| format!("{} to {}", len(r.low), len(r.high))), u),
        ("Ball speed", club.ball_speed.map(|v| format!("{v:.0}")), "mph"),
        ("Club speed", club.club_speed.map(|v| format!("{v:.0}")), "mph"),
        ("Smash factor", club.smash.map(|v| format!("{v:.2}")), ""),
        ("Swings", Some(club.swings.to_string()), ""),
    ]
    .into_iter()
    .filter_map(|(n, v, unit)| Some((n, v?, unit)))
    .collect();
    let rule = match club.club.clean_smash() {
        Some(s) => format!("A clean strike with this club has a smash factor of {s:.2} or more. When club speed was not measured, it is a carry of at least 92% of your usual."),
        None => "A clean strike with this club carries at least 92% of your usual carry.".to_string(),
    };
    rsx! {
        article { class: "detail", style: origin_style(*app.origin.read()),
            BackButton { label: "Clubs" }
            header { class: "detail-head",
                div {
                    h1 { "{name}" }
                    p { "{headline}" }
                }
                if let Some(r) = club.carry {
                    p { class: "figure big",
                        Count { value: unit.from_yards(r.mid), still: *app.reduced_motion.read() }
                        span { "{u} usual carry" }
                    }
                }
            }
            if small {
                p { class: "callout", Glyph { icon: Icon::Info, size: 20 }
                    span { "Only {club.full} full shots so far. Treat these numbers as an early sign; {SMALL_SAMPLE} give a fairer picture." }
                }
            }
            div { class: "detail-grid",
              div { class: "stack",
                section { class: "card plot",
                    h2 { "Where it lands" }
                    if club.landings.len() >= 3 {
                        Dispersion { landings: club.landings.clone(), unit, club: name.clone() }
                        Balance { left: club.left, right: club.right, total: club.landings.len() }
                    } else {
                        p { "Three full shots with carry and offline numbers will draw your pattern here." }
                    }
                }
                dl { class: "card facts-grid",
                    for (n, v, suffix) in facts {
                        div { key: "{n}", dt { "{n}" } dd { "{v}" span { "{suffix}" } } }
                    }
                }
              }
              div { class: "stack",
                if trend.len() >= 2 {
                    section { class: "card",
                        div { class: "card-head", h2 { "Carry by day" } if let Some(d) = club.last_used { span { class: "aside", "Last hit {friendly_day(d).to_lowercase_unless_date()}" } } }
                        Trend {
                            points: trend,
                            band: club.carry.map(|r| (r.low, r.high)),
                            band_text: club.carry.map(|r| (len(r.low), len(r.high))),
                            hue: "swings",
                            label: "{name} usual carry by day, against the middle half of all shots.",
                        }
                    }
                }
                if strikes.len() >= 2 {
                    section { class: "card",
                        div { class: "card-head", h2 { "Clean strikes by day" } span { class: "aside", "Middle half of days" } }
                        Trend { points: strikes, band: usual.map(|r| (r.low, r.high)), band_text: usual.map(|r| (percent(r.low), percent(r.high))), hue: "strikes", label: "{name} clean-strike rate by day." }
                        p { class: "small", "{rule}" }
                    }
                }
              }
            }
        }
    }
}

trait DayText {
    fn to_lowercase_unless_date(self) -> String;
}

impl DayText for String {
    /// "Today" reads better as "today" in a sentence; "Monday" and "3 Jun" stay as they are.
    fn to_lowercase_unless_date(self) -> String {
        if self == "Today" || self == "Yesterday" {
            self.to_lowercase()
        } else {
            self
        }
    }
}

fn tail<T>(items: &[T], n: usize) -> &[T] {
    &items[items.len().saturating_sub(n)..]
}

fn headline(c: &ClubStats, unit: birdiebeat_core::LengthUnit) -> String {
    let Some(o) = c.offline.filter(|_| !c.small_sample()) else {
        return format!("{} swings recorded", c.swings);
    };
    let sided = (c.left + c.right).max(1);
    let (side, n) = if o.mid < 0.0 { ("left", c.left) } else { ("right", c.right) };
    let share = n as f64 / sided as f64;
    if o.mid.abs() < 1.5 || share < 0.58 {
        "Misses fall evenly on both sides".to_string()
    } else {
        format!("Usually finishes {:.0} {} {side} of the line", unit.from_yards(o.mid.abs()), unit.short())
    }
}
