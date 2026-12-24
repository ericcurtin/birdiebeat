// SPDX-License-Identifier: Apache-2.0
use crate::model::Screen;
use birdiebeat_core::Theme;
use std::path::PathBuf;

pub const HELP: &str = "BirdieBeat: activity rings, streaks and awards for simulator golf

Usage: birdiebeat [options] [shots file]

  --sample           Start with made-up rounds. Nothing is saved.
  --sample-synced    The same, with made-up scores as a sync would give.
  --demo-tour        Play a guided tour of the made-up rounds, then stay open.
  --screen NAME      Open on today, clubs, rounds, awards, coach or settings.
  --open NAME        Open one club or round by name.
  --theme NAME       Use light or dark for this run.
  --size WxH         Window size, such as 1440x900, or full.
  --data-dir PATH    Keep data in this folder.
  --version          Print the version.
  --help             Print this help.";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub sample: bool,
    pub scores: bool,
    pub tour: bool,
    pub screen: Option<Screen>,
    pub open: Option<String>,
    pub theme: Option<Theme>,
    pub size: Option<(f64, f64)>,
    pub full: bool,
    pub data_dir: Option<PathBuf>,
    /// A shots file to import at start.
    pub file: Option<PathBuf>,
    pub help: bool,
    pub version: bool,
}

impl Options {
    #[cfg(not(target_os = "android"))]
    pub fn from_env() -> Options {
        Options::parse(std::env::args().skip(1))
    }

    /// Android passes no arguments, and reading them there is not safe: the loader calls `main`
    /// without setting them. A debug property carries them instead.
    #[cfg(target_os = "android")]
    pub fn from_env() -> Options {
        let out = std::process::Command::new("getprop").arg("debug.birdiebeat.args").output();
        let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        Options::parse(text.split_whitespace().map(str::to_string))
    }

    pub fn parse(args: impl Iterator<Item = String>) -> Options {
        let mut options = Options::default();
        let mut args = args.peekable();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--sample" => options.sample = true,
                "--sample-synced" => (options.sample, options.scores) = (true, true),
                "--demo-tour" => (options.sample, options.tour) = (true, true),
                "--screen" => options.screen = args.next().and_then(|n| Screen::from_name(&n)),
                "--open" => options.open = args.next(),
                "--theme" => {
                    options.theme = match args.next().as_deref() {
                        Some("dark") => Some(Theme::Dark),
                        Some("light") => Some(Theme::Light),
                        _ => None,
                    }
                }
                "--size" => match args.next().as_deref() {
                    Some("full") => options.full = true,
                    size => {
                        options.size = size.and_then(|s| {
                            let (w, h) = s.split_once('x')?;
                            Some((w.parse().ok()?, h.parse().ok()?))
                        })
                    }
                },
                "--data-dir" => options.data_dir = args.next().map(PathBuf::from),
                "--help" | "-h" => options.help = true,
                "--version" | "-V" => options.version = true,
                name if !name.starts_with('-') => options.file = Some(PathBuf::from(name)),
                _ => {}
            }
        }
        options
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_arguments() {
        let text = "--demo-tour --size 390x844 --theme dark --screen clubs --unknown shots.csv";
        let o = Options::parse(text.split(' ').map(str::to_string));
        assert!(o.sample && o.tour && !o.scores);
        assert_eq!((o.size, o.theme, o.screen), (Some((390.0, 844.0)), Some(Theme::Dark), Some(Screen::Clubs)));
        assert_eq!(o.file, Some(PathBuf::from("shots.csv")));
    }
}
