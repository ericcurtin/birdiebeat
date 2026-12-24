// SPDX-License-Identifier: Apache-2.0
//! Build helper. Run `cargo xtask help` for the commands.

mod android;
mod check;
mod demo;
mod icon;
mod images;
mod package;

use std::{
    env,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

pub type Result<T = ()> = std::result::Result<T, String>;

const HELP: &str = "Usage: cargo xtask <command>

  check-binaries          Fail if git tracks, or would add, a binary file or an image
  icons [DIR]             Draw the app icon as PNG, ICO and ICNS (default dist/icons)
  package TARGET          Build a release package for one target:
                            linux, windows, macos, android, ios, ios-sim
  demo PLATFORM           Record the guided tour as an mp4:
                            linux, windows, macos, android, ios-sim
  sample-csv FILE         Write made-up rounds in the layout of a shots file";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    let result = match (arg(0), arg(1)) {
        (Some("check-binaries"), _) => check::run(),
        (Some("icons"), dir) => images::write_all(Path::new(dir.unwrap_or("dist/icons"))),
        (Some("package"), Some(target)) => package::run(target),
        (Some("demo"), Some(platform)) => demo::run(platform),
        (Some("sample-csv"), Some(file)) => sample_csv(Path::new(file)),
        _ => {
            println!("{HELP}");
            Ok(())
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn sample_csv(path: &Path) -> Result {
    let today = chrono::Local::now().date_naive();
    write(path, birdiebeat_core::sample::to_csv(&birdiebeat_core::sample::library(today)).as_bytes())
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap().to_path_buf()
}

pub fn target_dir() -> PathBuf {
    env::var_os("CARGO_TARGET_DIR").map_or_else(|| root().join("target"), PathBuf::from)
}

pub fn dist() -> PathBuf {
    root().join("dist")
}

pub fn run(command: &mut Command) -> Result {
    eprintln!("+ {command:?}");
    match command.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{:?} ended with {s}", command.get_program())),
        Err(e) => Err(format!("{:?} did not start: {e}", command.get_program())),
    }
}

pub fn output(command: &mut Command) -> Result<String> {
    let out = command.output().map_err(|e| format!("{:?} did not start: {e}", command.get_program()))?;
    if !out.status.success() {
        return Err(format!("{:?} failed: {}", command.get_program(), String::from_utf8_lossy(&out.stderr)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn write(path: &Path, bytes: &[u8]) -> Result {
    if let Some(dir) = path.parent() {
        make_dir(dir)?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn copy(from: &Path, to: &Path) -> Result {
    if let Some(dir) = to.parent() {
        make_dir(dir)?;
    }
    std::fs::copy(from, to).map(drop).map_err(|e| format!("{} to {}: {e}", from.display(), to.display()))
}

pub fn make_dir(dir: &Path) -> Result {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))
}

/// An empty folder at `dir`.
pub fn fresh(dir: &Path) -> Result {
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    make_dir(dir)
}
