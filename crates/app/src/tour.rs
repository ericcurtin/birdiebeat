// SPDX-License-Identifier: Apache-2.0
//! The tour used for demo videos. It drives the real app on made-up rounds.

use crate::model::{today, App, Screen};
use birdiebeat_core::achievements;
use dioxus::prelude::*;
use std::time::Duration;

async fn hold(seconds: f64) {
    tokio::time::sleep(Duration::from_millis((seconds * 1000.0) as u64)).await;
}

fn scroll_to(selector: &str) {
    document::eval(&format!(
        "document.querySelector('{selector}')?.scrollIntoView({{ behavior: 'smooth', block: 'center' }});"
    ));
}

pub async fn play(mut app: App) {
    // Start on a quiet day so the rings have somewhere to go.
    let before = today() - chrono::Days::new(1);
    app.day.set(Some(before));
    hold(3.0).await;
    app.day.set(Some(today()));
    hold(7.0).await;

    app.unlocks.set(achievements::find("run-10").into_iter().collect());
    hold(6.0).await;
    app.unlocks.set(Vec::new());
    hold(1.5).await;

    for part in [".streak", ".challenges", ".recap"] {
        scroll_to(part);
        hold(4.5).await;
    }

    app.go(Screen::Clubs);
    hold(4.5).await;
    app.open_club("7 Iron", None);
    hold(5.0).await;
    scroll_to(".detail .trend");
    hold(4.0).await;
    app.open_club("Driver", None);
    hold(5.0).await;

    app.go(Screen::Rounds);
    hold(4.0).await;
    app.go(Screen::Awards);
    hold(4.5).await;
    scroll_to(".family:nth-of-type(4)");
    hold(3.5).await;

    app.go(Screen::Coach);
    hold(6.0).await;
    scroll_to(".then");
    hold(4.0).await;

    app.go(Screen::Today);
}
