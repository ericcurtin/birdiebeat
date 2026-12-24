// SPDX-License-Identifier: Apache-2.0
use crate::{model::App, ui::parts::Count};
use birdiebeat_core::{analysis::Day, Goals};
use dioxus::prelude::*;

const CENTRE: f64 = 120.0;
/// Radius and width of the swings, clean strikes and minutes rings. Swings leads.
const RINGS: [(&str, f64, f64); 3] = [("swings", 98.0, 18.0), ("strikes", 78.0, 11.0), ("minutes", 62.0, 11.0)];

/// The day's three rings inside a yardage dial.
#[component]
pub fn Rings(day: Day, goals: Goals) -> Element {
    let app = use_context::<App>();
    let parts = day.rings(&goals);
    let label = format!(
        "Swings {} of {}. Clean strikes {} of {}. Practice minutes {} of {}.",
        day.swings,
        goals.swings,
        day.clean,
        goals.clean,
        day.minutes(),
        goals.minutes
    );
    let all = day.closed(&goals) == 3;
    rsx! {
        div { class: if all { "rings all-closed" } else { "rings" }, role: "img", "aria-label": "{label}",
            svg { view_box: "0 0 240 240", "aria-hidden": "true",
                for i in 0..60 {
                    line {
                        key: "{i}",
                        class: if (i as f64) < parts[0].min(1.0) * 60.0 { "tick on" } else { "tick" },
                        x1: "120", x2: "120",
                        y1: "3", y2: if i % 5 == 0 { "9" } else { "6.5" },
                        transform: "rotate({i * 6} 120 120)",
                        style: "--i:{i}",
                    }
                }
                for (n, (name, radius, width)) in RINGS.iter().enumerate() {
                    circle { class: "track {name}", cx: "{CENTRE}", cy: "{CENTRE}", r: "{radius}", stroke_width: "{width}" }
                    if parts[n] > 0.0 {
                        circle {
                            class: "arc {name}",
                            cx: "{CENTRE}", cy: "{CENTRE}", r: "{radius}", stroke_width: "{width}",
                            "pathLength": "100",
                            transform: "rotate(-90 120 120)",
                            style: "--part:{200.0 - parts[n].min(1.96) * 100.0};--n:{n}",
                        }
                        // The ball rolls on past the top when the goal is beaten.
                        g { class: "roll", style: "--turn:{parts[n].min(1.96) * 360.0}deg;--n:{n}",
                            circle { class: "ball-shade", cx: "{CENTRE + 1.5}", cy: "{CENTRE - radius}", r: "{width * 0.5}" }
                            circle { class: "ball-head", cx: "{CENTRE}", cy: "{CENTRE - radius}", r: "{width * 0.36}" }
                        }
                    }
                }
            }
            div { class: "rings-centre", "aria-hidden": "true",
                Count { value: f64::from(day.swings), still: *app.reduced_motion.read() }
                span { "of {goals.swings} swings" }
            }
        }
    }
}

/// A small ring for the week strip.
#[component]
pub fn DayDot(part: f64, closed: bool) -> Element {
    rsx! {
        svg { class: if closed { "daydot closed" } else { "daydot" }, view_box: "0 0 32 32", "aria-hidden": "true",
            circle { class: "track", cx: "16", cy: "16", r: "13" }
            if part > 0.0 {
                circle {
                    class: "arc", cx: "16", cy: "16", r: "13",
                    "pathLength": "100",
                    transform: "rotate(-90 16 16)",
                    stroke_dasharray: "{part.min(1.0) * 100.0} 100",
                }
            }
            if closed {
                path { d: "M11 16.500l3.500 3.500 6.500-7" }
            }
        }
    }
}
