// SPDX-License-Identifier: Apache-2.0
use crate::{
    model::{App, Screen},
    ui::{parts::ImportButton, rings::Rings},
};
use birdiebeat_core::{analysis::Day, Goals};
use dioxus::prelude::*;

#[component]
pub fn Welcome() -> Element {
    let mut app = use_context::<App>();
    rsx! {
        section { class: "welcome",
            div { class: "welcome-art", "aria-hidden": "true",
                Rings { day: Day { swings: 72, clean: 25, judged: 60, seconds: 31 * 60 }, goals: Goals::default() }
            }
            div { class: "welcome-text",
                h1 { "Close the ring on your practice" }
                p { class: "lead", "BirdieBeat turns your simulator shots into daily rings, streaks, awards and a clear view of what to work on." }
                div { class: "actions",
                    ImportButton {}
                    button { class: "button quiet", onclick: move |_| app.start_sample(), "Try sample rounds" }
                }
                ol { class: "steps",
                    li { "On the GSPro portal, open your Shots page." }
                    li { "Choose the rounds you want and download the CSV file." }
                    li { "Import it here. Repeat whenever you have played; nothing is counted twice." }
                }
                button { class: "text-button phone-only", onclick: move |_| app.go(Screen::Settings), "Settings and portal sync" }
                p { class: "small", "Your shots stay on this device. BirdieBeat is an independent app and is not affiliated with GSPro." }
            }
        }
    }
}
