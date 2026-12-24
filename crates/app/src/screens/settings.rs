// SPDX-License-Identifier: Apache-2.0
use crate::{
    model::{today, App, Screen},
    ui::{
        icons::{Glyph, Icon},
        parts::{ImportButton, PageHead},
    },
};
use birdiebeat_core::{Goals, LengthUnit, Theme};
use dioxus::prelude::*;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[component]
pub fn Settings() -> Element {
    let mut app = use_context::<App>();
    let mut confirm = use_signal(|| false);
    let state = app.state.read();
    let goals = state.settings.goals_on(today());
    let unit = state.settings.unit;
    let theme = app.theme.read().unwrap_or(state.settings.theme);
    let sync_on = state.settings.sync_enabled;
    let sample = *app.sample.read();
    let mut set = move |g: Goals| app.edit(move |s| s.settings.set_goals(today(), g));
    rsx! {
        PageHead { title: "Settings" }
        div { class: "settings",
          div { class: "stack",
            section { class: "card",
                h2 { "Goals" }
                p { "A new goal applies from today. Earlier days keep the goal they had." }
                Stepper { hue: "swings", name: "Swings a day", value: goals.swings, step: 10, low: 10, high: 300, onchange: move |v| set(Goals { swings: v, ..goals }) }
                Stepper { hue: "strikes", name: "Clean strikes a day", value: goals.clean, step: 5, low: 5, high: 200, onchange: move |v| set(Goals { clean: v, ..goals }) }
                Stepper { hue: "minutes", name: "Practice minutes a day", value: goals.minutes, step: 5, low: 5, high: 240, onchange: move |v| set(Goals { minutes: v, ..goals }) }
                Stepper { hue: "plain", name: "Active days a week", value: goals.days_per_week, step: 1, low: 1, high: 7, onchange: move |v| set(Goals { days_per_week: v, ..goals }) }
            }
            section { class: "card",
                h2 { "Display" }
                Choice { name: "Distance", options: vec!["Yards", "Metres"], chosen: usize::from(unit == LengthUnit::Metres),
                    onchange: move |i| app.edit(move |s| s.settings.unit = if i == 1 { LengthUnit::Metres } else { LengthUnit::Yards })
                }
                Choice { name: "Theme", options: vec!["System", "Light", "Dark"], chosen: match theme { Theme::System => 0, Theme::Light => 1, Theme::Dark => 2 },
                    onchange: move |i: usize| {
                        app.theme.set(None);
                        app.edit(move |s| s.settings.theme = [Theme::System, Theme::Light, Theme::Dark][i]);
                    }
                }
            }
          }
          div { class: "stack",
            section { class: "card",
                h2 { "Your data" }
                p { "Import the shots file from the GSPro portal as often as you like. Shots already here are skipped." }
                div { class: "actions", ImportButton { class: "button quiet" } }
                button { class: "setting-link", onclick: move |_| app.go(Screen::Sync),
                    div { b { "Portal sync" } span { if sync_on { "On. You choose when it runs." } else { "Off. Read the warning before turning it on." } } }
                    Glyph { icon: Icon::Forward, size: 20 }
                }
            }
            section { class: "card",
                h2 { "Privacy" }
                p { "Your shots are stored only on this device. BirdieBeat has no account, no tracking and no server." }
                if !sample {
                    if confirm() {
                        div { class: "callout bad", role: "alertdialog", "aria-label": "Delete all data",
                            Glyph { icon: Icon::Alert, size: 20 }
                            span { "This deletes every shot, award and setting on this device. It cannot be undone." }
                        }
                        div { class: "actions",
                            button { class: "button danger", onclick: move |_| { confirm.set(false); app.erase(); }, "Delete everything" }
                            button { class: "button quiet", onclick: move |_| confirm.set(false), "Keep my data" }
                        }
                    } else {
                        div { class: "actions", button { class: "button quiet", onclick: move |_| confirm.set(true), "Delete all data" } }
                    }
                }
                p { class: "small", "BirdieBeat {VERSION}, Apache-2.0. An independent app that reads GSPro shot files. Not affiliated with, endorsed by or supported by GSPro." }
            }
          }
        }
    }
}

#[component]
fn Stepper(
    hue: &'static str,
    name: &'static str,
    value: u32,
    step: u32,
    low: u32,
    high: u32,
    onchange: EventHandler<u32>,
) -> Element {
    rsx! {
        div { class: "setting {hue}", role: "group", "aria-label": "{name}",
            span { "{name}" }
            div { class: "stepper",
                button { class: "icon-button", "aria-label": "Less", disabled: value <= low, onclick: move |_| onchange.call(value.saturating_sub(step).max(low)), Glyph { icon: Icon::Minus, size: 20 } }
                output { "aria-live": "polite", "{value}" }
                button { class: "icon-button", "aria-label": "More", disabled: value >= high, onclick: move |_| onchange.call((value + step).min(high)), Glyph { icon: Icon::Plus, size: 20 } }
            }
        }
    }
}

#[component]
fn Choice(name: &'static str, options: Vec<&'static str>, chosen: usize, onchange: EventHandler<usize>) -> Element {
    rsx! {
        div { class: "setting", role: "group", "aria-label": "{name}",
            span { "{name}" }
            div { class: "segments",
                for (i, option) in options.into_iter().enumerate() {
                    button { key: "{option}", "aria-pressed": "{i == chosen}", onclick: move |_| onchange.call(i), "{option}" }
                }
            }
        }
    }
}
