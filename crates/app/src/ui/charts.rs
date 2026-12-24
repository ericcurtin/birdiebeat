// SPDX-License-Identifier: Apache-2.0
//! Charts drawn as SVG. Lines stretch with their box while labels stay as text, so they keep the
//! user's text size.

use birdiebeat_core::{
    analysis::{quantile, Landing},
    LengthUnit,
};
use dioxus::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub label: String,
    pub value: f64,
    pub text: String,
}

/// A trend line over the player's usual range.
#[component]
pub fn Trend(
    points: Vec<Point>,
    band: Option<(f64, f64)>,
    band_text: Option<(String, String)>,
    hue: &'static str,
    label: String,
) -> Element {
    if points.is_empty() {
        return rsx! {};
    }
    let all = points.iter().map(|p| p.value).chain(band.iter().flat_map(|b| [b.0, b.1]));
    let (low, high) = all.fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
    let pad = ((high - low) * 0.18).max(high.abs() * 0.01).max(1e-6);
    let (low, high) = (low - pad, high + pad);
    let y = |v: f64| 100.0 - (v - low) / (high - low) * 100.0;
    let n = points.len();
    let x = |i: usize| if n == 1 { 50.0 } else { 3.0 + i as f64 * 94.0 / (n - 1) as f64 };
    let line = curve(&points.iter().enumerate().map(|(i, p)| (x(i), y(p.value))).collect::<Vec<_>>());
    let last = n - 1;
    // Thin out day labels so they never touch.
    let every = n.div_ceil(5);
    rsx! {
        figure { class: "trend {hue}", role: "img", "aria-label": "{label}",
            div { class: "trend-plot", "aria-hidden": "true",
                if let Some((lo, hi)) = band {
                    div { class: "trend-band", style: "top:{y(hi)}%;bottom:{100.0 - y(lo)}%" }
                }
                svg { view_box: "0 0 100 100", preserve_aspect_ratio: "none",
                    path { class: "trend-line", d: "{line}", "pathLength": "100" }
                }
                for (i, p) in points.iter().enumerate() {
                    span {
                        key: "{i}",
                        class: if i == last { "trend-dot last" } else { "trend-dot" },
                        style: "left:{x(i)}%;top:{y(p.value)}%;--n:{i}",
                        i { "{p.label}: {p.text}" }
                    }
                }
                if let Some((lo, hi)) = band {
                    if let Some((lo_text, hi_text)) = band_text {
                        span { class: "trend-edge", style: "top:{y(hi)}%", "{hi_text}" }
                        span { class: "trend-edge", style: "top:{y(lo)}%", "{lo_text}" }
                    }
                }
            }
            div { class: "trend-days", "aria-hidden": "true",
                for (i, p) in points.iter().enumerate() {
                    if (last - i) % every == 0 {
                        span { key: "{i}", class: if i == last { "last" } else { "" }, style: "left:{x(i)}%", "{p.label}" }
                    }
                }
            }
        }
    }
}

/// A smooth path that never overshoots its points.
fn curve(p: &[(f64, f64)]) -> String {
    if p.len() == 1 {
        return format!("M{:.2} {:.2}h0.01", p[0].0, p[0].1);
    }
    let slope = |a: (f64, f64), b: (f64, f64)| (b.1 - a.1) / (b.0 - a.0);
    let mut tangent = vec![0.0; p.len()];
    for i in 1..p.len() - 1 {
        let (l, r) = (slope(p[i - 1], p[i]), slope(p[i], p[i + 1]));
        tangent[i] = if l * r <= 0.0 { 0.0 } else { 2.0 * l * r / (l + r) };
    }
    let mut d = format!("M{:.2} {:.2}", p[0].0, p[0].1);
    for i in 0..p.len() - 1 {
        let third = (p[i + 1].0 - p[i].0) / 3.0;
        d += &format!(
            "C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}",
            p[i].0 + third,
            p[i].1 + tangent[i] * third,
            p[i + 1].0 - third,
            p[i + 1].1 - tangent[i + 1] * third,
            p[i + 1].0,
            p[i + 1].1
        );
    }
    d
}

/// Where shots with one club land, seen from above, on the same scale both ways.
#[component]
pub fn Dispersion(landings: Vec<Landing>, unit: LengthUnit, club: String) -> Element {
    let latest = &landings[landings.len().saturating_sub(120)..];
    if latest.len() < 3 {
        return rsx! {};
    }
    let sorted = |f: fn(&Landing) -> f64| {
        let mut v: Vec<f64> = latest.iter().map(f).collect();
        v.sort_by(f64::total_cmp);
        v
    };
    let (carry, side) = (sorted(|l| l.carry), sorted(|l| l.offline));
    let q = |v: &[f64], at: f64| quantile(v, at).unwrap_or(0.0);
    let reach = q(&side, 0.97).abs().max(q(&side, 0.03).abs()) * 1.18;
    let (low, high) = (q(&carry, 0.03), q(&carry, 0.985));
    let depth = (high - low) * 1.25 + 6.0;
    let half = reach.max(depth * 0.5).max(10.0);
    let depth = depth.max(half * 1.9);
    let top = (low + high) / 2.0 + depth / 2.0;
    let (w, h) = (half * 2.0, depth);

    let n = latest.len() as f64;
    let mean = |f: fn(&Landing) -> f64| latest.iter().map(f).sum::<f64>() / n;
    let (mx, my) = (mean(|l| l.offline), mean(|l| l.carry));
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
    for l in latest {
        sxx += (l.offline - mx).powi(2) / n;
        syy += (l.carry - my).powi(2) / n;
        sxy += (l.offline - mx) * (l.carry - my) / n;
    }
    let root = (((sxx - syy) / 2.0).powi(2) + sxy * sxy).sqrt();
    let (a, b) = ((sxx + syy) / 2.0 + root, ((sxx + syy) / 2.0 - root).max(0.01));
    let turn = -(2.0 * sxy).atan2(sxx - syy).to_degrees() / 2.0;
    let (cx, cy) = (half + mx, top - my);

    let per = unit.from_yards(1.0);
    let step = [5.0, 10.0, 20.0, 25.0, 50.0].into_iter().find(|s| h * per / s <= 6.0).unwrap_or(50.0);
    let first = ((top - h) * per / step).ceil() as i64;
    let arcs: Vec<f64> = (first..).map(|k| k as f64 * step).take_while(|v| *v < top * per).collect();
    let usual = q(&carry, 0.5);
    let middle = q(&side, 0.5);
    let side_text = match middle {
        m if m.abs() < 1.0 => "on the line".to_string(),
        m => format!("{:.0} {} {}", unit.from_yards(m.abs()), unit.short(), if m < 0.0 { "left" } else { "right" }),
    };
    let label = format!(
        "{club} landing pattern, last {} full shots. Usual carry {:.0} {}, usually {side_text}.",
        latest.len(),
        unit.from_yards(usual),
        unit.short()
    );
    let dot = w * 0.0105;
    rsx! {
        figure { class: "dispersion", role: "img", "aria-label": "{label}",
            div { class: "field", style: "aspect-ratio:{w:.1}/{h:.1}", "aria-hidden": "true",
                svg { view_box: "0 0 {w:.2} {h:.2}",
                    for (k, r) in arcs.iter().enumerate() {
                        circle { key: "{k}", class: "arc-line", cx: "{half}", cy: "{top}", r: "{r / per}" }
                    }
                    line { class: "aim", x1: "{half}", x2: "{half}", y1: "0", y2: "{h}" }
                    g { transform: "translate({cx:.2} {cy:.2}) rotate({turn:.1})",
                        ellipse { class: "zone wide", rx: "{a.sqrt() * 1.794:.2}", ry: "{b.sqrt() * 1.794:.2}" }
                        ellipse { class: "zone", rx: "{a.sqrt() * 1.177:.2}", ry: "{b.sqrt() * 1.177:.2}" }
                    }
                    for (i, l) in latest.iter().enumerate() {
                        circle {
                            key: "{l.shot}",
                            class: if l.clean == Some(false) { "ball miss" } else { "ball" },
                            cx: "{half + l.offline:.2}", cy: "{top - l.carry:.2}", r: "{dot:.2}",
                            stroke_width: "{dot * 0.62:.2}",
                            style: "--n:{i}",
                        }
                    }
                }
                for (k, r) in arcs.iter().enumerate() {
                    span { key: "{k}", class: "arc-text", style: "top:{(top - r / per) / h * 100.0}%", "{r:.0}" }
                }
            }
            figcaption {
                span { class: "key", i { class: "dot" } "Clean" }
                span { class: "key", i { class: "dot miss" } "Not clean" }
                span { class: "key", i { class: "zone" } "Half of shots" }
            }
        }
    }
}

/// Share of shots left of, on and right of the line.
#[component]
pub fn Balance(left: usize, right: usize, total: usize) -> Element {
    let middle = total.saturating_sub(left + right);
    let share = |n: usize| n as f64 / total.max(1) as f64 * 100.0;
    rsx! {
        div { class: "balance", role: "img", "aria-label": "{share(left):.0}% left, {share(middle):.0}% on the line, {share(right):.0}% right",
            div { class: "balance-bar", "aria-hidden": "true",
                i { class: "left", style: "flex-grow:{share(left)}" }
                i { class: "middle", style: "flex-grow:{share(middle).max(1.0)}" }
                i { class: "right", style: "flex-grow:{share(right)}" }
            }
            div { class: "balance-text", "aria-hidden": "true",
                span { b { "{share(left):.0}%" } " left" }
                span { b { "{share(right):.0}%" } " right" }
            }
        }
    }
}

/// Every swing of a session in order. Height is carry, a filled bar is a clean strike.
#[component]
pub fn Swings(swings: Vec<(f64, bool, String)>) -> Element {
    let top = swings.iter().map(|s| s.0).fold(1.0, f64::max);
    let clean = swings.iter().filter(|s| s.1).count();
    rsx! {
        figure { class: "swings-strip", role: "img", "aria-label": "{swings.len()} swings in order, {clean} of them clean.",
            div { "aria-hidden": "true",
                for (i, (carry, clean, text)) in swings.iter().enumerate() {
                    span { key: "{i}", style: "--n:{i}", i { class: if *clean { "clean" } else { "" }, style: "height:{carry / top * 100.0}%" } em { "{text}" } }
                }
            }
            figcaption { class: "key-line", "aria-hidden": "true",
                span { i { class: "clean" } "Clean" }
                span { i {} "Not clean" }
            }
        }
    }
}
