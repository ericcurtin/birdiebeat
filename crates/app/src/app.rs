// SPDX-License-Identifier: Apache-2.0
use crate::{
    model::{App, Screen},
    options::Options,
    screens::{
        awards::Awards, clubs::Clubs, coach::Coach, rounds::Rounds, settings::Settings, sync::Sync, today::Today,
        unlock::Unlock, welcome::Welcome,
    },
    tour,
    ui::{
        icons::{Glyph, Icon},
        medal::MedalPaint,
        parts::{ImportButton, LevelRing},
        CSS,
    },
};
use birdiebeat_core::{progress, store::Store, Theme};
use chrono::Days;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use dioxus::desktop as shell;
#[cfg(any(target_os = "android", target_os = "ios"))]
use dioxus::mobile as shell;
use dioxus::{core::spawn_forever, prelude::*};

const INDEX: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<title>BirdieBeat</title>
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover, interactive-widget=resizes-content">
<meta name="color-scheme" content="light dark">
</head>
<body><div id="main"></div></body>
</html>"#;

pub fn launch(options: Options) {
    let mut index = INDEX.replace("</head>", &format!("<style>{CSS}</style></head>"));
    // The page starts in the chosen theme, so a dark app never flashes light.
    let theme = options.theme.unwrap_or_else(|| {
        let dir = options.data_dir.clone().unwrap_or_else(crate::files::data_dir);
        Store::at(dir).load_state().settings.theme
    });
    index = index.replace("<html", &format!("<html data-theme=\"{}\"", theme_name(theme)));
    // Shows how the layout holds up with larger system text.
    #[cfg(debug_assertions)]
    if let Ok(percent) = std::env::var("BIRDIEBEAT_TEXT") {
        index = index.replace("<html", &format!("<html style=\"font-size:{percent}%\""));
    }
    #[allow(unused_mut)]
    let mut config = shell::Config::new().with_custom_index(index);
    // Same colours as --bg in the stylesheet.
    match theme {
        Theme::Light => config = config.with_background_color((0xF2, 0xF4, 0xEF, 0xFF)),
        Theme::Dark => config = config.with_background_color((0x0A, 0x10, 0x0D, 0xFF)),
        Theme::System => {}
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let (w, h) = options.size.unwrap_or((1180.0, 820.0));
        config = config.with_menu(None).with_window(
            shell::WindowBuilder::new()
                .with_title("BirdieBeat")
                .with_maximized(options.full)
                .with_inner_size(shell::LogicalSize::new(w, h))
                .with_min_inner_size(shell::LogicalSize::new(320.0, 480.0)),
        );
        #[cfg(any(windows, target_os = "linux"))]
        {
            let dir = options.data_dir.clone().unwrap_or_else(crate::files::data_dir).join("webview");
            config = config.with_data_directory(dir);
        }
        if let Some((w, h, rgba)) = icon() {
            if let Ok(icon) = shell::tao::window::Icon::from_rgba(rgba, w, h) {
                config = config.with_icon(icon);
            }
        }
    }
    LaunchBuilder::new().with_cfg(config).with_context(options).launch(Root);
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn icon() -> Option<(u32, u32, Vec<u8>)> {
    let data = include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba"));
    let side = ((data.len() / 4) as f64).sqrt() as u32;
    (side > 0).then(|| (side, side, data.to_vec()))
}

fn theme_name(theme: Theme) -> &'static str {
    match theme {
        Theme::System => "",
        Theme::Light => "light",
        Theme::Dark => "dark",
    }
}

#[component]
fn Root() -> Element {
    let options = use_context::<Options>();
    let mut app = use_context_provider(|| App::create(&options));
    use_future(move || async move {
        let reduced = document::eval("return matchMedia('(prefers-reduced-motion: reduce)').matches;");
        if let Ok(value) = reduced.await {
            app.reduced_motion.set(value.as_bool().unwrap_or(false));
        }
    });
    use_future(move || async move {
        // Keys pressed while nothing has the focus still reach the shortcuts.
        document::eval(
            "document.addEventListener('keydown', (e) => {
                 const shell = document.querySelector('.shell');
                 if (e.target !== document.body || !shell) return;
                 shell.focus();
                 shell.dispatchEvent(new KeyboardEvent('keydown', e));
             });",
        );
    });
    use_effect(move || {
        let theme = app.theme.read().unwrap_or(app.state.read().settings.theme);
        document::eval(&format!("document.documentElement.dataset.theme = '{}';", theme_name(theme)));
    });
    let file = use_hook(|| options.file.clone());
    use_future(move || {
        let file = file.clone();
        async move {
            let Some(path) = file else { return };
            match tokio::task::spawn_blocking(move || std::fs::read(path)).await {
                Ok(Ok(bytes)) => app.import_bytes(bytes).await,
                _ => app.tell(false, "That file could not be opened", "Check that it exists and that you may read it."),
            }
        }
    });
    use_future(move || async move {
        if *app.tour.peek() {
            tour::play(app).await;
        }
    });

    #[cfg(target_os = "android")]
    use_back_button(app);

    let screen = *app.screen.read();
    let empty = app.library.read().is_empty();
    let welcome = empty && !matches!(screen, Screen::Settings | Screen::Sync);
    rsx! {
        MedalPaint {}
        div {
            class: if welcome { "shell first-run" } else { "shell" }, tabindex: "-1", autofocus: true,
            onmounted: move |e| async move { let _ = e.set_focus(true).await; },
            onkeydown: move |e| keys(app, &e),
            Nav {}
            main { class: "page",
                if *app.sample.read() { SampleBar {} }
                NoticeBar {}
                if welcome {
                    Welcome {}
                } else {
                    div { key: "{screen:?}", class: "screen",
                        match screen {
                            Screen::Today => rsx! { Today {} },
                            Screen::Clubs => rsx! { Clubs {} },
                            Screen::Rounds => rsx! { Rounds {} },
                            Screen::Awards => rsx! { Awards {} },
                            Screen::Coach => rsx! { Coach {} },
                            Screen::Settings => rsx! { Settings {} },
                            Screen::Sync => rsx! { Sync {} },
                        }
                    }
                }
            }
            Unlock {}
        }
    }
}

/// The system Back button walks the page history, so one entry stands for "not on Today".
#[cfg(target_os = "android")]
fn use_back_button(mut app: App) {
    use_future(move || async move {
        let mut back = document::eval(
            "window.away = false;
             window.addEventListener('popstate', () => { if (window.away) { window.away = false; dioxus.send(true); } });
             await new Promise(() => {});",
        );
        while back.recv::<bool>().await.is_ok() {
            if !app.back() {
                app.go(Screen::Today);
            }
        }
    });
    use_effect(move || {
        let detail = app.club.read().is_some() || app.round.read().is_some() || app.award.read().is_some();
        let away = detail || *app.screen.read() != Screen::Today;
        document::eval(&format!(
            "if ({away} && !window.away) {{ window.away = true; history.pushState(null, ''); }}
             else if (!{away} && window.away) {{ window.away = false; history.back(); }}"
        ));
    });
}

fn keys(mut app: App, e: &KeyboardEvent) {
    if e.modifiers().intersects(Modifiers::CONTROL | Modifiers::META | Modifiers::ALT) {
        if e.key() == Key::Character("o".into()) {
            spawn_forever(app.import_file());
        }
        return;
    }
    let typing = *app.screen.peek() == Screen::Sync;
    match e.key() {
        Key::Escape => {
            if !app.unlocks.peek().is_empty() {
                app.unlocks.set(Vec::new());
            } else {
                app.back();
            }
        }
        Key::Character(c) if !typing => {
            if let Some(tab) = c.parse::<usize>().ok().and_then(|n| Screen::TABS.get(n.wrapping_sub(1))) {
                app.go(*tab);
            }
        }
        Key::ArrowLeft | Key::ArrowRight if *app.screen.peek() == Screen::Today && !app.library.peek().is_empty() => {
            let day = app.shown_day();
            let next = if e.key() == Key::ArrowLeft { day - Days::new(1) } else { day + Days::new(1) };
            if next <= crate::model::today() {
                app.day.set(Some(next));
            }
        }
        _ => {}
    }
}

fn tab_icon(screen: Screen) -> Icon {
    match screen {
        Screen::Today => Icon::Today,
        Screen::Clubs => Icon::Clubs,
        Screen::Rounds => Icon::Rounds,
        Screen::Awards => Icon::Awards,
        Screen::Coach => Icon::Coach,
        Screen::Settings | Screen::Sync => Icon::Settings,
    }
}

#[component]
fn Nav() -> Element {
    let mut app = use_context::<App>();
    let current = *app.screen.read();
    let empty = app.library.read().is_empty();
    let xp = progress::xp_total(&app.analysis.read(), &app.state.read()).total();
    let level = progress::level(xp);
    rsx! {
        nav { class: "nav", "aria-label": "Main",
            div { class: "brand", "aria-hidden": "true",
                Mark {}
                span { "BirdieBeat" }
            }
            div { class: "tabs",
                for tab in Screen::TABS {
                    button {
                        key: "{tab.name()}",
                        class: "tab",
                        "aria-current": if tab == current { "page" },
                        onclick: move |_| app.go(tab),
                        Glyph { icon: tab_icon(tab) }
                        span { "{tab.name()}" }
                    }
                }
                button {
                    class: "tab wide-only",
                    "aria-current": if matches!(current, Screen::Settings | Screen::Sync) { "page" },
                    onclick: move |_| app.go(Screen::Settings),
                    Glyph { icon: Icon::Settings }
                    span { "Settings" }
                }
            }
            if !empty {
                div { class: "nav-foot",
                    button { class: "nav-level", onclick: move |_| app.go(Screen::Awards),
                        LevelRing { part: level.into as f64 / level.span as f64, number: level.number }
                        span {
                            b { "{level.title}" }
                            "{crate::model::count((level.span - level.into) as usize)} XP to level {level.number + 1}"
                        }
                    }
                    ImportButton { class: "button quiet" }
                }
            }
        }
    }
}

/// The BirdieBeat mark: a ring closing on a ball.
#[component]
pub fn Mark() -> Element {
    rsx! {
        svg { class: "mark", view_box: "0 0 32 32", "aria-hidden": "true",
            path { class: "mark-ring", d: "M16 4.500a11.500 11.500 0 1 0 11.500 11.500" }
            circle { class: "mark-ball", cx: "24.600", cy: "7.400", r: "3.400" }
            path { class: "mark-beat", d: "M9.500 16.500h3l2-4.500 3 8 2-3.500h3" }
        }
    }
}

#[component]
fn SampleBar() -> Element {
    let mut app = use_context::<App>();
    rsx! {
        div { class: "sample-bar", role: "note",
            span { b { "Sample data." } span { class: "extra", " Made-up rounds." } }
            button { class: "text-button", onclick: move |_| app.leave_sample(), "Leave" }
        }
    }
}

#[component]
fn NoticeBar() -> Element {
    let mut app = use_context::<App>();
    let Some(notice) = app.notice.read().clone() else { return rsx! {} };
    rsx! {
        div { class: if notice.good { "notice" } else { "notice bad" }, role: if notice.good { "status" } else { "alert" },
            Glyph { icon: if notice.good { Icon::Check } else { Icon::Alert } }
            div {
                b { "{notice.title}" }
                p { "{notice.text}" }
            }
            button { class: "icon-button", "aria-label": "Dismiss", onclick: move |_| app.notice.set(None), Glyph { icon: Icon::Close, size: 20 } }
        }
    }
}
