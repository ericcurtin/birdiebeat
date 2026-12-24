// SPDX-License-Identifier: Apache-2.0
//! Files on disk. Each write goes to a temporary file, is flushed, and then replaces the old one,
//! which is kept as a backup. A first line with a checksum shows whether a file is whole.

use crate::{achievements, achievements::Evaluator, challenges, week_of, Analysis, Library, Settings};
use chrono::NaiveDate;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Award {
    pub on: NaiveDate,
    /// The unlock scene has been shown.
    #[serde(default)]
    pub seen: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub settings: Settings,
    pub awards: BTreeMap<String, Award>,
    pub challenges: BTreeMap<NaiveDate, Vec<challenges::Challenge>>,
}

impl State {
    /// Sets this week's challenges, marks finished ones and adds newly earned awards.
    /// Running it again changes nothing, and nothing earned is ever taken away.
    pub fn refresh(&mut self, library: &Library, today: NaiveDate) -> Vec<&'static achievements::Def> {
        if library.is_empty() {
            return Vec::new();
        }
        let analysis = Analysis::new(library);
        let week = week_of(today);
        if !self.challenges.contains_key(&week) {
            let set = challenges::generate(library, &self.settings, week);
            self.challenges.insert(week, set);
        }
        for (week, set) in &mut self.challenges {
            for c in set.iter_mut().filter(|c| c.done.is_none()) {
                c.done = c.progress(&analysis, *week).1;
            }
        }
        let mut fresh = Vec::new();
        {
            let mut rules = Evaluator::new(&analysis, self, today);
            for d in achievements::ALL {
                if !self.awards.contains_key(d.id) {
                    if let Some(on) = rules.earned_on(d) {
                        fresh.push((d, on));
                    }
                }
            }
        }
        for (d, on) in &fresh {
            self.awards.insert(d.id.to_string(), Award { on: *on, seen: false });
        }
        fresh.into_iter().map(|(d, _)| d).collect()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("BirdieBeat could not save to its data folder: {0}")]
    Io(#[from] io::Error),
    #[error("BirdieBeat could not prepare its data for saving: {0}")]
    Encode(#[from] serde_json::Error),
}

/// Where data lives. `None` keeps everything in memory, as in sample mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Store {
    dir: Option<PathBuf>,
}

const LIBRARY: &str = "library.json";
const STATE: &str = "state.json";
const MAGIC: &str = "birdiebeat 1";

impl Store {
    pub fn at(dir: impl Into<PathBuf>) -> Store {
        Store { dir: Some(dir.into()) }
    }

    pub fn memory() -> Store {
        Store { dir: None }
    }

    pub fn load_library(&self) -> Library {
        self.load(LIBRARY)
    }

    pub fn load_state(&self) -> State {
        self.load(STATE)
    }

    pub fn save_library(&self, library: &Library) -> Result<(), StoreError> {
        self.save(LIBRARY, library)
    }

    pub fn save_state(&self, state: &State) -> Result<(), StoreError> {
        self.save(STATE, state)
    }

    pub fn erase(&self) -> Result<(), StoreError> {
        let Some(dir) = &self.dir else { return Ok(()) };
        for name in [LIBRARY, STATE] {
            for path in [dir.join(name), backup(dir, name), dir.join(format!("{name}.tmp"))] {
                match fs::remove_file(path) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn load<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        let Some(dir) = &self.dir else { return T::default() };
        read_checked(&dir.join(name)).or_else(|| read_checked(&backup(dir, name))).unwrap_or_default()
    }

    fn save<T: Serialize>(&self, name: &str, value: &T) -> Result<(), StoreError> {
        let Some(dir) = &self.dir else { return Ok(()) };
        fs::create_dir_all(dir)?;
        let body = serde_json::to_vec(value)?;
        let tmp = dir.join(format!("{name}.tmp"));
        let mut file = File::create(&tmp)?;
        writeln!(file, "{MAGIC} {:016x}", checksum(&body))?;
        file.write_all(&body)?;
        file.sync_all()?;
        drop(file);
        let path = dir.join(name);
        // Only a whole file may become the backup.
        if read_body(&path).is_some() {
            fs::rename(&path, backup(dir, name))?;
        }
        fs::rename(&tmp, &path)?;
        #[cfg(unix)]
        File::open(dir)?.sync_all()?;
        Ok(())
    }
}

fn backup(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.bak"))
}

fn read_body(path: &Path) -> Option<Vec<u8>> {
    let bytes = fs::read(path).ok()?;
    let end = bytes.iter().position(|b| *b == b'\n')?;
    let header = std::str::from_utf8(&bytes[..end]).ok()?;
    let sum = u64::from_str_radix(header.strip_prefix(MAGIC)?.trim(), 16).ok()?;
    let body = bytes[end + 1..].to_vec();
    (checksum(&body) == sum).then_some(body)
}

fn read_checked<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&read_body(path)?).ok()
}

/// FNV-1a. It guards against torn writes, not tampering.
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}
