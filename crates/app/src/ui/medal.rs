// SPDX-License-Identifier: Apache-2.0
//! Award medals, drawn from the award's family, tier and target.

use super::icons::Icon;
use birdiebeat_core::achievements::{Def, Family, Tier};
use dioxus::prelude::*;
use std::f64::consts::{PI, TAU};

/// Each family has its own outline: sides, how far it is from a circle, and a turn.
fn outline(family: Family, scale: f64) -> String {
    let (sides, blend, turn): (f64, f64, f64) = match family {
        Family::Volume => (24.0, 0.0, 0.0),
        Family::Strike => (12.0, 0.9, 0.0),
        Family::Distance => (3.0, 0.42, 0.5),
        Family::Accuracy => (6.0, 0.9, 0.0),
        Family::Consistency => (4.0, 0.62, 0.0),
        Family::Streaks => (8.0, 0.95, 0.5),
        Family::Courses => (5.0, 0.72, 0.5),
        Family::Improvement => (4.0, 0.7, 0.5),
        Family::Scoring => (10.0, -0.55, 0.0),
    };
    let steps = 180;
    let mut d = String::new();
    for i in 0..steps {
        let t = TAU * f64::from(i) / f64::from(steps);
        let slice = TAU / sides;
        let within = (t + slice * turn).rem_euclid(slice) - slice / 2.0;
        let flat = (PI / sides).cos() / within.cos();
        let r = if blend < 0.0 {
            // A scalloped edge.
            1.0 + blend * 0.1 * (1.0 - (within * sides / 2.0).cos().abs())
        } else {
            1.0 - blend * (1.0 - flat)
        };
        // Equal visual size whatever the number of sides.
        let r = r * scale * if sides < 6.0 && blend > 0.0 { 1.07 } else { 1.0 };
        let (x, y) = (60.0 + r * t.sin(), 60.0 - r * t.cos());
        d += &format!("{}{x:.2} {y:.2}", if i == 0 { "M" } else { "L" });
    }
    d + "Z"
}

fn glyph(family: Family) -> Icon {
    match family {
        Family::Volume => Icon::Swing,
        Family::Strike => Icon::Strike,
        Family::Distance => Icon::Distance,
        Family::Accuracy => Icon::Target,
        Family::Consistency => Icon::Spread,
        Family::Streaks => Icon::Streak,
        Family::Courses => Icon::Rounds,
        Family::Improvement => Icon::Up,
        Family::Scoring => Icon::Awards,
    }
}

/// The number struck on the medal, or nothing for a first-time award.
fn number(d: &Def) -> Option<String> {
    let n = if d.id.starts_with("score-") { d.target + 1.0 } else { d.target };
    match n {
        n if n <= 1.0 => None,
        n if n >= 1000.0 && n % 1000.0 != 0.0 => Some(format!("{:.1}K", n / 1000.0)),
        n if n >= 1000.0 => Some(format!("{:.0}K", n / 1000.0)),
        n => Some(format!("{n:.0}")),
    }
}

fn tier_key(tier: Tier) -> &'static str {
    match tier {
        Tier::Bronze => "bronze",
        Tier::Silver => "silver",
        Tier::Gold => "gold",
        Tier::Platinum => "platinum",
    }
}

/// Gradients shared by every medal on the page.
#[component]
pub fn MedalPaint() -> Element {
    let metals = [
        ("bronze", "#F0BE95", "#B9713F", "#7A4220", "#4A2712"),
        ("silver", "#FBFDFD", "#AEBBC1", "#6D7B83", "#3C474D"),
        ("gold", "#FFEBA8", "#E0A92E", "#94640C", "#5C3D05"),
        ("platinum", "#F2FFFD", "#9CD0CC", "#4C8085", "#1F4A52"),
    ];
    rsx! {
        svg { class: "paint", width: "0", height: "0", "aria-hidden": "true",
            defs {
                for (name, light, mid, dark, deep) in metals {
                    linearGradient { key: "{name}", id: "rim-{name}", x1: "0.15", y1: "0", x2: "0.85", y2: "1",
                        stop { offset: "0", stop_color: "{light}" }
                        stop { offset: "0.38", stop_color: "{mid}" }
                        stop { offset: "0.55", stop_color: "{light}" }
                        stop { offset: "1", stop_color: "{dark}" }
                    }
                    radialGradient { id: "face-{name}", cx: "0.38", cy: "0.28", r: "0.85",
                        stop { offset: "0", stop_color: "{mid}" }
                        stop { offset: "0.55", stop_color: "{dark}" }
                        stop { offset: "1", stop_color: "{deep}" }
                    }
                }
                linearGradient { id: "shine", x1: "0", y1: "0", x2: "1", y2: "0",
                    stop { offset: "0", stop_color: "#fff", stop_opacity: "0" }
                    stop { offset: "0.5", stop_color: "#fff", stop_opacity: "0.75" }
                    stop { offset: "1", stop_color: "#fff", stop_opacity: "0" }
                }
                // Golf-ball dimples.
                pattern { id: "dimples", width: "7", height: "12.12", pattern_units: "userSpaceOnUse",
                    circle { cx: "1.75", cy: "3", r: "1.7", fill: "#fff", fill_opacity: "0.07" }
                    circle { cx: "5.25", cy: "9.06", r: "1.7", fill: "#fff", fill_opacity: "0.07" }
                }
            }
        }
    }
}

/// `progress` draws an outline for an award that is not earned yet.
#[component]
pub fn Medal(
    def: &'static Def,
    earned: bool,
    #[props(default = 0.0)] progress: f64,
    #[props(default = "")] scene: &'static str,
) -> Element {
    let tier = tier_key(def.tier);
    let rim = outline(def.family, 54.0);
    let face = outline(def.family, 44.0);
    let text = number(def);
    let (icon_size, icon_y) = if text.is_some() { (1.15, 25.0) } else { (2.0, 36.0) };
    let icon_x = 60.0 - 12.0 * icon_size;
    let clip = format!("clip-{}-{}{scene}", def.id, if earned { "on" } else { "off" });
    let name = format!("{} medal, {}", def.tier.name(), if earned { "earned" } else { "not earned yet" });
    rsx! {
        svg { class: if earned { "medal {tier}" } else { "medal unearned" }, view_box: "0 0 120 120", role: "img", "aria-label": "{name}",
            if earned {
                clipPath { id: "{clip}", path { d: "{rim}" } }
                path { d: "{rim}", fill: "url(#rim-{tier})" }
                path { d: "{face}", fill: "url(#face-{tier})", class: "medal-face" }
                path { d: "{face}", fill: "url(#dimples)" }
            } else {
                path { class: "medal-blank", d: "{face}" }
                path { class: "medal-track", d: "{rim}" }
                if progress > 0.0 {
                    path { class: "medal-progress", d: "{rim}", "pathLength": "100", stroke_dasharray: "{progress * 100.0:.1} 100" }
                }
            }
            g { class: "medal-glyph", transform: "translate({icon_x} {icon_y}) scale({icon_size})",
                for d in glyph(def.family).paths() { path { d: "{d}" } }
            }
            if let Some(text) = text {
                text { class: "medal-number", x: "60", y: "80", "font-size": if text.len() > 3 { "24" } else { "29" }, "text-anchor": "middle", "{text}" }
            }
            if earned {
                g { clip_path: "url(#{clip})",
                    rect { class: "medal-shine", x: "-70", y: "-20", width: "46", height: "160", fill: "url(#shine)" }
                }
            }
        }
    }
}
