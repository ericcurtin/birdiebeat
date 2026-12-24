// SPDX-License-Identifier: Apache-2.0
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod files;
mod model;
mod options;
mod screens;
mod tour;
mod ui;

fn main() {
    let options = options::Options::from_env();
    if options.help {
        println!("{}", options::HELP);
        return;
    }
    if options.version {
        println!("birdiebeat {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    app::launch(options);
}
