// SPDX-License-Identifier: Apache-2.0
use crate::{
    model::{App, Screen},
    ui::medal::Medal,
};
use dioxus::prelude::*;

/// A first import can earn dozens at once; only the best few get a scene.
pub const SCENES: usize = 3;

/// Full-screen scene for a new award.
#[component]
pub fn Unlock() -> Element {
    let mut app = use_context::<App>();
    let list = app.unlocks.read().clone();
    let Some(def) = list.first().copied() else { return rsx! {} };
    let more = list.len() - 1;
    let total = *app.fresh_awards.read();
    rsx! {
        div { class: "unlock", role: "dialog", "aria-modal": "true", "aria-label": "Award earned: {def.title}", tabindex: "-1",
            onmounted: move |e| async move { let _ = e.set_focus(true).await; },
            div { class: "unlock-body", key: "{def.id}",
                div { class: "unlock-medal",
                    svg { class: "rays", view_box: "0 0 240 240", "aria-hidden": "true",
                        for i in 0..48 {
                            line { key: "{i}", x1: "120", x2: "120", y1: "8", y2: if i % 4 == 0 { "26" } else { "18" }, transform: "rotate({f64::from(i) * 7.5} 120 120)" }
                        }
                    }
                    Medal { def, earned: true, scene: "-unlock" }
                }
                p { class: "aside", "{def.tier.name()} award" }
                h1 { "{def.title}" }
                p { class: "lead", "{def.text}." }
                p { class: "unlock-xp", "+{def.tier.xp()} XP" }
                div { class: "actions",
                    if more > 0 {
                        button { class: "button primary", autofocus: true, onclick: move |_| { app.unlocks.write().remove(0); }, "Next award ({more} more)" }
                        button { class: "button quiet", onclick: move |_| app.unlocks.set(Vec::new()), "Skip to app" }
                    } else if total > SCENES {
                        button { class: "button primary", autofocus: true, onclick: move |_| { app.unlocks.set(Vec::new()); app.go(Screen::Awards); }, "See all {total} new awards" }
                        button { class: "button quiet", onclick: move |_| app.unlocks.set(Vec::new()), "Done" }
                    } else {
                        button { class: "button primary", autofocus: true, onclick: move |_| app.unlocks.set(Vec::new()), "Done" }
                    }
                }
            }
        }
    }
}
