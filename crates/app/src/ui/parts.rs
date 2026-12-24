// SPDX-License-Identifier: Apache-2.0
use super::icons::{Glyph, Icon};
use crate::model::{count, App, Screen};
use birdiebeat_core::progress;
use dioxus::{core::spawn_forever, prelude::*};
use std::time::Duration;

/// A number that counts up to its value when it appears or changes.
#[component]
pub fn Count(value: f64, #[props(default = 0)] decimals: usize, #[props(default = false)] still: bool) -> Element {
    let mut shown = use_signal(|| if still { value } else { 0.0 });
    let mut target = use_signal(|| value);
    if *target.peek() != value {
        target.set(value);
    }
    use_future(move || async move {
        loop {
            let (from, to) = (*shown.peek(), *target.peek());
            if still {
                shown.set(to);
            } else if from != to {
                const STEPS: u32 = 26;
                for step in 1..=STEPS {
                    tokio::time::sleep(Duration::from_millis(26)).await;
                    let t = 1.0 - (1.0 - f64::from(step) / f64::from(STEPS)).powi(3);
                    shown.set(from + (to - from) * t);
                }
                shown.set(to);
            }
            while *target.peek() == *shown.peek() {
                tokio::time::sleep(Duration::from_millis(60)).await;
            }
        }
    });
    let text =
        if decimals == 0 { count(shown().round().max(0.0) as usize) } else { format!("{:.*}", decimals, shown()) };
    rsx! { strong { class: "count", "{text}" } }
}

/// Page title with the level and settings buttons on phones.
#[component]
pub fn PageHead(title: String, sub: Option<String>, children: Element) -> Element {
    rsx! {
        header { class: "page-head",
            div { class: "page-title",
                h1 { "{title}" }
                if let Some(sub) = sub { p { "{sub}" } }
            }
            div { class: "page-tools", {children} HeadTools {} }
        }
    }
}

#[component]
fn HeadTools() -> Element {
    let mut app = use_context::<App>();
    let level = progress::level(progress::xp_total(&app.analysis.read(), &app.state.read()).total());
    rsx! {
        if !app.library.read().is_empty() {
            button {
                class: "level-chip", "aria-label": "Level {level.number}, {level.title}. Open awards.",
                onclick: move |_| app.go(Screen::Awards),
                LevelRing { part: level.into as f64 / level.span as f64, number: level.number }
            }
        }
        button { class: "icon-button phone-only", "aria-label": "Settings", onclick: move |_| app.go(Screen::Settings),
            Glyph { icon: Icon::Settings }
        }
    }
}

#[component]
pub fn LevelRing(part: f64, number: u32) -> Element {
    rsx! {
        span { class: "level-ring",
            svg { view_box: "0 0 40 40", "aria-hidden": "true",
                circle { class: "track", cx: "20", cy: "20", r: "17.5" }
                circle { class: "arc", cx: "20", cy: "20", r: "17.5", "pathLength": "100", transform: "rotate(-90 20 20)", stroke_dasharray: "{part * 100.0} 100" }
            }
            b { "{number}" }
        }
    }
}

/// Bar that shows progress towards a target.
#[component]
pub fn Meter(part: f64, #[props(default = "plain")] hue: &'static str, label: String) -> Element {
    let part = part.clamp(0.0, 1.0) * 100.0;
    rsx! {
        div {
            class: "meter {hue}", role: "progressbar", "aria-label": "{label}",
            "aria-valuemin": "0", "aria-valuemax": "100", "aria-valuenow": "{part:.0}",
            span { style: "width:{part}%" }
        }
    }
}

#[component]
pub fn Tag(icon: Option<Icon>, #[props(default = "plain")] hue: &'static str, text: String) -> Element {
    rsx! {
        span { class: "tag {hue}",
            if let Some(icon) = icon { Glyph { icon, size: 16 } }
            "{text}"
        }
    }
}

/// Explains a feature that has no data yet, or cannot have any.
#[component]
pub fn Blank(icon: Icon, title: String, text: String, children: Element) -> Element {
    rsx! {
        div { class: "blank",
            span { class: "blank-icon", Glyph { icon, size: 28 } }
            h2 { "{title}" }
            p { "{text}" }
            {children}
        }
    }
}

#[component]
pub fn BackButton(label: String) -> Element {
    let mut app = use_context::<App>();
    rsx! {
        button { class: "back", onclick: move |_| { app.back(); },
            Glyph { icon: Icon::Back, size: 20 }
            "{label}"
        }
    }
}

/// Import button that shows its own progress.
#[component]
pub fn ImportButton(
    #[props(default = "button primary")] class: &'static str,
    #[props(default = "Import shots file".to_string())] text: String,
) -> Element {
    let app = use_context::<App>();
    let busy = *app.importing.read();
    rsx! {
        button {
            class, disabled: busy, "aria-busy": "{busy}",
            onclick: move |_| { spawn_forever(app.import_file()); },
            if busy { span { class: "spinner", "aria-hidden": "true" } } else { Glyph { icon: Icon::Import, size: 20 } }
            span { if busy { "Reading your file" } else { "{text}" } }
        }
    }
}
