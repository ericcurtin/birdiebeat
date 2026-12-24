// SPDX-License-Identifier: Apache-2.0
use crate::{
    model::{percent, App},
    ui::{
        icons::{Glyph, Icon},
        parts::{Blank, PageHead, Tag},
    },
};
use birdiebeat_core::{
    analysis::SMALL_SAMPLE,
    coach::{self, Advice, Area, Confidence},
};
use dioxus::prelude::*;

#[component]
pub fn Coach() -> Element {
    let app = use_context::<App>();
    let analysis = app.analysis.read();
    let plan = coach::plan(&analysis, app.unit());
    let synced = analysis.has_scores();
    let sub =
        if synced && plan.rounds_with_gained > 0 { "Shots and strokes gained" } else { "Ranked by your own numbers" };
    let mut list = plan.advice.into_iter();
    let first = list.next();
    let rest: Vec<Advice> = list.collect();
    let few = plan.too_few;
    let clubs =
        |list: &[(String, usize)]| list.iter().map(|(name, n)| format!("{name} ({n})")).collect::<Vec<_>>().join(", ");
    rsx! {
        PageHead { title: "Coach", sub }
        div { class: "coach",
            if let Some(first) = first {
                Lead { advice: first }
            } else {
                Blank {
                    icon: Icon::Coach,
                    title: "Nothing stands out yet",
                    text: "No club is clearly weaker than the rest of your bag. More full shots make small differences easier to see.",
                }
            }
            if !rest.is_empty() {
                section { class: "card then",
                    h2 { "Then work on" }
                    ol {
                        for (i, a) in rest.into_iter().enumerate() { Next { key: "{a.title}", rank: i + 2, advice: a } }
                    }
                }
            }
            div { class: "coach-side",
                BagStrike {}
                if let Some(text) = plan.strength {
                    section { class: "card good",
                        h2 { "Leave this alone" }
                        p { "{text}" }
                    }
                }
                if !few.is_empty() {
                    section { class: "card",
                        h2 { "Not enough shots to say" }
                        p { "These clubs need {SMALL_SAMPLE} full shots before they are ranked: {clubs(&few)}." }
                    }
                }
                if !synced {
                    section { class: "locked",
                        Glyph { icon: Icon::Lock, size: 20 }
                        p { b { "Strokes gained" } " would show where you lose shots on the course. It needs portal sync, because the shots file has no scores." }
                    }
                }
                section { class: "card method",
                    h2 { "How this is ranked" }
                    p { "Each club is compared with the rest of your own bag, not with other players. An early sign means the gap could still be chance." }
                }
            }
        }
    }
}

/// Clean-strike rate for every club that has enough judged swings.
#[component]
fn BagStrike() -> Element {
    let app = use_context::<App>();
    let analysis = app.analysis.read();
    let clubs: Vec<_> = analysis.clubs.iter().filter(|c| c.judged >= SMALL_SAMPLE).collect();
    if clubs.len() < 3 {
        return rsx! {};
    }
    let (clean, judged) = clubs.iter().fold((0, 0), |(c, j), s| (c + s.clean, j + s.judged));
    let average = clean as f64 / judged as f64;
    let low = clubs.iter().map(|c| c.clean_rate().unwrap_or(0.0)).fold(1.0, f64::min);
    rsx! {
        section { class: "card bag",
            div { class: "card-head", h2 { "Strike across your bag" } span { class: "aside", "Average {percent(average)}" } }
            ul { style: "--average:{average * 100.0}%",
                for c in clubs {
                    {
                        let rate = c.clean_rate().unwrap_or(0.0);
                        rsx! {
                            li { key: "{c.club.name}", "aria-label": "{c.club.name}, {percent(rate)} clean",
                                b { "{c.club.short()}" }
                                span { class: "bag-bar", i { class: if rate == low { "low" } else { "" }, style: "width:{rate * 100.0}%" } }
                                span { "{percent(rate)}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn look(area: Area) -> (Icon, &'static str, &'static str) {
    match area {
        Area::Strike => (Icon::Strike, "strikes", "Strike"),
        Area::Direction => (Icon::Target, "swings", "Direction"),
        Area::Spread => (Icon::Spread, "minutes", "Spread"),
        Area::Gained => (Icon::Rounds, "swings", "Strokes gained"),
    }
}

fn certainty(a: &Advice) -> String {
    let sign = match a.confidence {
        Confidence::Clear => "Clear gap",
        Confidence::Early => "Early sign",
    };
    format!("{sign}, {} {}", crate::model::count(a.sample), a.sample_unit)
}

#[component]
fn Compare(advice: Advice) -> Element {
    let (_, hue, _) = look(advice.area);
    let Some(bars) = advice.bars else { return rsx! {} };
    rsx! {
        div { class: "compare {hue}",
            for (name, class, (text, part)) in [("mine", "mine", bars.mine), ("other", "other", bars.other)] {
                div { key: "{name}", class,
                    span { "{text}" }
                    div { "aria-hidden": "true", i { style: "width:{part.clamp(0.02, 1.0) * 100.0}%" } }
                }
            }
        }
    }
}

#[component]
fn Lead(advice: Advice) -> Element {
    let mut app = use_context::<App>();
    let (icon, hue, name) = look(advice.area);
    let club = advice.club.clone();
    rsx! {
        section { class: "card lead-advice",
            div { class: "card-head",
                span { class: "aside", "Work on this first" }
                Tag { icon, hue, text: name }
            }
            h2 { class: "headline", "{advice.title}" }
            p { "{advice.because}" }
            Compare { advice: advice.clone() }
            div { class: "practise",
                h3 { "Try this" }
                p { "{advice.practise}" }
            }
            div { class: "lead-foot",
                span { class: "aside", "{certainty(&advice)}" }
                if let Some(club) = club {
                    button { class: "text-button", onclick: move |_| app.open_club(&club, None), "See {club}" Glyph { icon: Icon::Forward, size: 16 } }
                }
            }
        }
    }
}

#[component]
fn Next(rank: usize, advice: Advice) -> Element {
    let (icon, hue, name) = look(advice.area);
    rsx! {
        li {
            span { class: "rank", "{rank}" }
            div {
                h3 { "{advice.title}" }
                p { "{advice.because}" }
                Compare { advice: advice.clone() }
                div { class: "lead-foot",
                    Tag { icon, hue, text: name }
                    span { class: "aside", "{certainty(&advice)}" }
                }
            }
        }
    }
}
