// SPDX-License-Identifier: Apache-2.0
//! Line icons drawn for BirdieBeat on a 24-unit grid with one stroke width.

use dioxus::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Today,
    Clubs,
    Rounds,
    Awards,
    Coach,
    Settings,
    Swing,
    Strike,
    Clock,
    Import,
    Sync,
    Lock,
    Check,
    Back,
    Forward,
    Close,
    Alert,
    Streak,
    Freeze,
    Target,
    Info,
    Plus,
    Minus,
    Spread,
    Distance,
    Up,
    Down,
}

impl Icon {
    pub fn paths(self) -> &'static [&'static str] {
        match self {
            // An open ring with a ball at its end.
            Icon::Today => &["M12 4a8 8 0 1 0 8 8", "M18.2 5.8m-1.7 0a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0-3.4 0"],
            // A club head and shaft.
            Icon::Clubs => &["M17.5 3 11 16.5", "M11 16.5c-2.6-.9-6.5-.2-7 2.2-.3 1.500.9 2.300 2.300 2.300h3.200c1.200 0 1.900-.7 2.300-1.700l1.100-2.400"],
            Icon::Rounds => &["M8 21V3.500l9.500 3.700L8 11", "M4.500 21h9"],
            Icon::Awards => &["M12 14.500m-5.500 0a5.500 5.500 0 1 0 11 0a5.500 5.500 0 1 0-11 0", "M9 9.600 6 3.500h3.500L12 8l2.500-4.500H18l-3 6.100"],
            // A sight line towards a flag.
            Icon::Coach => &["M4 20c1.500-5 5-8 10-9.500", "M14 14.500V4l5.500 2.400L14 9", "M4 20h.01"],
            Icon::Settings => &["M4 7h9", "M17 7h3", "M4 17h3", "M11 17h9", "M15 7m-2 0a2 2 0 1 0 4 0a2 2 0 1 0-4 0", "M9 17m-2 0a2 2 0 1 0 4 0a2 2 0 1 0-4 0"],
            // A swing arc ending at the ball.
            Icon::Swing => &["M5 4c-1.500 7 1.500 13 9 14", "M18 18m-2 0a2 2 0 1 0 4 0a2 2 0 1 0-4 0", "M9 4c-.6 3.600.4 6.800 3 9"],
            // A ball with the centre of the face marked.
            Icon::Strike => &["M12 12m-3.500 0a3.500 3.500 0 1 0 7 0a3.500 3.500 0 1 0-7 0", "M12 3v2.500", "M12 18.500V21", "M3 12h2.500", "M18.500 12H21"],
            Icon::Clock => &["M12 12m-8.500 0a8.500 8.500 0 1 0 17 0a8.500 8.500 0 1 0-17 0", "M12 7.500V12l3 2"],
            Icon::Import => &["M12 3.500V14", "M8 10.500l4 4 4-4", "M4 15.500V18a2.500 2.500 0 0 0 2.500 2.500h11A2.500 2.500 0 0 0 20 18v-2.500"],
            Icon::Sync => &["M19.500 9A8 8 0 0 0 5 8.500", "M4.500 4.500V9H9", "M4.500 15A8 8 0 0 0 19 15.500", "M19.500 19.500V15H15"],
            Icon::Lock => &["M6.500 11h11A1.500 1.500 0 0 1 19 12.500v6a1.500 1.500 0 0 1-1.500 1.500h-11A1.500 1.500 0 0 1 5 18.500v-6A1.500 1.500 0 0 1 6.500 11Z", "M8 11V8a4 4 0 0 1 8 0v3"],
            Icon::Check => &["M5 12.500l4.500 4.500L19 7.500"],
            Icon::Back => &["M14.500 5.500 8 12l6.500 6.500"],
            Icon::Forward => &["M9.500 5.500 16 12l-6.500 6.500"],
            Icon::Close => &["M6 6l12 12", "M18 6 6 18"],
            Icon::Alert => &["M12 4 3 19.500h18L12 4Z", "M12 10v4.500", "M12 17.200h.01"],
            // Linked weeks.
            Icon::Streak => &["M3.500 12a3.500 3.500 0 0 1 3.500-3.500h2.500a3.500 3.500 0 0 1 0 7", "M20.500 12a3.500 3.500 0 0 1-3.500 3.500h-2.500a3.500 3.500 0 0 1 0-7"],
            Icon::Freeze => &["M12 3v18", "M4.200 7.500l15.600 9", "M19.800 7.500l-15.600 9", "M9.500 4.500 12 7l2.500-2.500", "M9.500 19.500 12 17l2.500 2.500"],
            Icon::Target => &["M12 12m-8.500 0a8.500 8.500 0 1 0 17 0a8.500 8.500 0 1 0-17 0", "M12 12m-4 0a4 4 0 1 0 8 0a4 4 0 1 0-8 0", "M12 12h.01"],
            Icon::Info => &["M12 12m-8.500 0a8.500 8.500 0 1 0 17 0a8.500 8.500 0 1 0-17 0", "M12 11v5", "M12 8h.01"],
            Icon::Plus => &["M12 5.500v13", "M5.500 12h13"],
            Icon::Minus => &["M5.500 12h13"],
            Icon::Spread => &["M4 5v14", "M20 5v14", "M7.500 12h9", "M10 9l-3 3 3 3", "M14 9l3 3-3 3"],
            Icon::Distance => &["M4 19C7 8 14 5 20 8", "M4 19h16", "M20 8v.01"],
            Icon::Up => &["M12 19V5.500", "M6.500 11 12 5.500l5.500 5.500"],
            Icon::Down => &["M12 5v13.500", "M6.500 13l5.500 5.500 5.500-5.500"],
        }
    }
}

#[component]
pub fn Glyph(icon: Icon, #[props(default = 24)] size: u32) -> Element {
    rsx! {
        svg {
            class: "glyph",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            "aria-hidden": "true",
            for d in icon.paths() {
                path { d: "{d}" }
            }
        }
    }
}
