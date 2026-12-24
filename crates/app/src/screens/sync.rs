// SPDX-License-Identifier: Apache-2.0
use crate::{
    model::{count, App, Screen, Work},
    ui::{
        icons::{Glyph, Icon},
        parts::{BackButton, Meter, PageHead},
    },
};
use birdiebeat_sync::{self as portal, Client, Progress, SyncError};
use chrono::{Duration, Local, Utc};
use dioxus::{core::spawn_forever, prelude::*};
use std::collections::HashSet;

/// Development builds can talk to a stand-in for the portal.
fn client() -> Client {
    match std::env::var("BIRDIEBEAT_PORTAL") {
        Ok(base) if cfg!(debug_assertions) => Client::at(&base, std::time::Duration::from_secs(1)),
        _ => Client::default(),
    }
}

#[component]
pub fn Sync() -> Element {
    let app = use_context::<App>();
    let on = app.state.read().settings.sync_enabled;
    rsx! {
        div { class: "narrow",
            BackButton { label: "Settings" }
            PageHead { title: "Portal sync" }
            if on { Active {} } else { Warning {} }
        }
    }
}

#[component]
fn Warning() -> Element {
    let mut app = use_context::<App>();
    let mut agreed = use_signal(|| false);
    rsx! {
        section { class: "card warning",
            span { class: "blank-icon bad", Glyph { icon: Icon::Alert, size: 28 } }
            h2 { class: "headline", "Read this before you turn on sync" }
            ul {
                li { "GSPro's terms prohibit scripts and automated collection of data from the portal. This feature is one." }
                li { b { "Using it can get your GSPro account closed." } }
                li { "BirdieBeat is not affiliated with GSPro and cannot help you get an account back." }
            }
            p { "File import does not carry this risk and works with everything except scores, putts and strokes gained." }
            label { class: "check",
                input { r#type: "checkbox", checked: agreed(), onchange: move |e| agreed.set(e.checked()) }
                span { "I understand that my account could be closed, and I want to turn on sync." }
            }
            div { class: "actions",
                button { class: "button danger", disabled: !agreed(), onclick: move |_| app.edit(|s| s.settings.sync_enabled = true), "Turn on sync" }
                button { class: "button quiet", onclick: move |_| app.go(Screen::Settings), "Keep it off" }
            }
        }
    }
}

#[component]
fn Active() -> Element {
    let mut app = use_context::<App>();
    let (mut work, mut session) = (app.work, app.session);
    use_hook(|| {
        if session.peek().is_none() {
            session.set(portal::load_session(&app.data_dir()));
        }
    });
    let mut email = use_signal(|| app.state.peek().settings.sync_email.clone().unwrap_or_default());
    let first_email = use_hook(|| email.peek().clone());
    let mut password = use_signal(String::new);
    // A new key gives an empty field after each attempt.
    let mut attempt = use_signal(|| 0);
    let sample = *app.sample.read();
    let last = app.state.read().settings.last_sync;
    let wait = portal::wait_minutes(last, app.state.read().settings.sync_not_before, Utc::now());
    let busy = work() != Work::Idle;

    let sign_in = move |e: FormEvent| {
        e.prevent_default();
        if email.peek().trim().is_empty() || password.peek().is_empty() || busy {
            return;
        }
        let (user, secret) = (email.peek().trim().to_string(), password.take());
        attempt += 1;
        spawn_forever(async move {
            work.set(Work::SigningIn);
            app.notice.set(None);
            let dir = app.data_dir();
            let name = user.clone();
            let result = tokio::task::spawn_blocking(move || {
                let session = client().sign_in(&user, &secret)?;
                let _ = portal::save_session(&dir, &session);
                Ok::<_, SyncError>(session)
            })
            .await;
            match result {
                Ok(Ok(new)) => {
                    session.set(Some(new));
                    app.edit(move |s| s.settings.sync_email = Some(name));
                }
                Ok(Err(e)) => app.tell(false, "Not signed in", &e.to_string()),
                Err(_) => app.tell(false, "Not signed in", "Something stopped the sign-in. Try again."),
            }
            work.set(Work::Idle);
        });
    };

    let sync = move |_| {
        let Some(current) = session.peek().clone() else { return };
        spawn_forever(async move {
            work.set(Work::Fetching(Progress { done: 0, total: 0 }));
            app.notice.set(None);
            // Counted from the start, so a failed sync also waits.
            app.edit(|s| s.settings.last_sync = Some(Utc::now()));
            let have: HashSet<String> = app.library.peek().shots.iter().map(|s| s.session.clone()).collect();
            let (send, mut receive) = tokio::sync::mpsc::unbounded_channel();
            let task = tokio::task::spawn_blocking(move || {
                portal::run(
                    &client(),
                    &current,
                    |r| have.contains(&r.session()),
                    |p| {
                        let _ = send.send(p);
                    },
                )
            });
            while let Some(p) = receive.recv().await {
                work.set(Work::Fetching(p));
            }
            let mut stopped = None;
            match task.await {
                Ok(Ok(out)) => {
                    let rounds = out.fetched;
                    app.leave_sample();
                    let report = app.add(out.shots, out.scores);
                    stopped = out.stopped;
                    if stopped.is_none() {
                        let text = if rounds == 0 {
                            "You already have every round.".to_string()
                        } else {
                            format!("{} rounds and {} shots added.", count(rounds), count(report.added))
                        };
                        app.tell(true, "Sync finished", &text);
                    }
                }
                Ok(Err(e)) => stopped = Some(e),
                Err(_) => app.tell(false, "Sync stopped", "Your saved data is unchanged."),
            }
            if let Some(e) = stopped {
                app.tell(false, "Sync stopped", &e.to_string());
                match e {
                    SyncError::SignedOut => {
                        portal::forget_session(&app.data_dir());
                        session.set(None);
                    }
                    SyncError::SlowDown(minutes) => {
                        app.edit(move |s| s.settings.sync_not_before = Some(Utc::now() + Duration::minutes(minutes)));
                    }
                    _ => {}
                }
            }
            work.set(Work::Idle);
        });
    };

    rsx! {
        if sample {
            p { class: "callout", Glyph { icon: Icon::Info, size: 20 } span { "Sync is not available with sample data. Leave the sample first." } }
        } else if session.read().is_none() {
            form { class: "card sign-in", onsubmit: sign_in,
                h2 { "Sign in to the GSPro portal" }
                p { "Your password goes to the portal once and is never stored." }
                label { "Email"
                    input { r#type: "email", autocomplete: "username", autocapitalize: "none", required: true, initial_value: "{first_email}", oninput: move |e| email.set(e.value()) }
                }
                for n in [attempt()] {
                label { key: "{n}", "Password"
                    input { r#type: "password", autocomplete: "current-password", required: true, oninput: move |e| password.set(e.value()) }
                }
                }
                button { class: "button primary", r#type: "submit", disabled: busy,
                    if busy { span { class: "spinner", "aria-hidden": "true" } "Signing in" } else { "Sign in" }
                }
                p { class: "small", "Do you sign in with Google? That cannot run inside an app like this one. Use file import instead." }
            }
        } else {
            section { class: "card",
                h2 { "Sync now" }
                p { "BirdieBeat asks for one round at a time, only for rounds you do not have, and never in the background." }
                if let Work::Fetching(p) = work() {
                    Meter { part: if p.total == 0 { 0.02 } else { p.done as f64 / p.total as f64 }, hue: "swings", label: "Sync progress" }
                    p { role: "status", if p.total == 0 { "Looking for new rounds" } else { "Round {p.done} of {p.total}" } }
                }
                div { class: "actions",
                    button { class: "button primary", disabled: busy || wait > 0, onclick: sync, Glyph { icon: Icon::Sync, size: 20 }
                        if busy { "Syncing" } else if wait > 0 { "Ready in {wait} min" } else { "Sync" }
                    }
                    button { class: "button quiet", disabled: busy, onclick: move |_| { portal::forget_session(&app.data_dir()); session.set(None); }, "Sign out" }
                }
                if let Some(last) = last.filter(|l| *l <= Utc::now()) {
                    p { class: "small", {last.with_timezone(&Local).format("Last sync %-d %b, %H:%M.").to_string()} }
                }
            }
        }
        section { class: "card",
            h2 { "Turn sync off" }
            p { "This signs you out. Rounds already here stay." }
            div { class: "actions",
                button { class: "button quiet", disabled: busy, onclick: move |_| {
                    portal::forget_session(&app.data_dir());
                    app.edit(|s| { s.settings.sync_enabled = false; s.settings.sync_email = None; });
                }, "Turn off" }
            }
        }
    }
}
