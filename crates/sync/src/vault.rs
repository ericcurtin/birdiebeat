// SPDX-License-Identifier: Apache-2.0
//! Keeps the session in the system credential store, or in the app's private folder where the
//! system has none. The password is never stored.

use crate::Session;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const FILE: &str = "session.json";

pub fn save_session(dir: &Path, session: &Session) -> io::Result<()> {
    let text = serde_json::to_string(session)?;
    forget_session(dir);
    if store::write(&text) {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    write_private(&path(dir), &text)
}

pub fn load_session(dir: &Path) -> Option<Session> {
    let text = store::read().or_else(|| fs::read_to_string(path(dir)).ok())?;
    serde_json::from_str(&text).ok()
}

pub fn forget_session(dir: &Path) {
    store::clear();
    let _ = fs::remove_file(path(dir));
}

fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

fn write_private(path: &Path, text: &str) -> io::Result<()> {
    use io::Write;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(text.as_bytes())
}

#[cfg(not(target_os = "android"))]
mod store {
    const SERVICE: &str = "io.github.ericcurtin.birdiebeat";
    /// Windows limits one entry to 2,560 bytes, so long sessions are split.
    const PART: usize = 1000;

    /// Linux talks to the store over D-Bus with its own runtime, so it needs a plain thread.
    fn apart<T: Send + 'static>(work: impl FnOnce() -> Option<T> + Send + 'static) -> Option<T> {
        // Tests must never touch the real store.
        if std::env::var_os("BIRDIEBEAT_NO_KEYRING").is_some() {
            return None;
        }
        std::thread::spawn(work).join().ok().flatten()
    }

    fn entry(i: usize) -> Option<keyring::Entry> {
        keyring::Entry::new(SERVICE, &format!("session-{i}")).ok()
    }

    pub fn write(text: &str) -> bool {
        let parts: Vec<String> = text.chars().collect::<Vec<_>>().chunks(PART).map(|c| c.iter().collect()).collect();
        let written = apart(move || {
            for (i, part) in parts.iter().enumerate() {
                entry(i)?.set_password(part).ok()?;
            }
            Some(())
        });
        if written.is_none() {
            clear();
        }
        written.is_some()
    }

    pub fn read() -> Option<String> {
        apart(|| {
            let mut text = entry(0)?.get_password().ok()?;
            for i in 1.. {
                match entry(i).and_then(|e| e.get_password().ok()) {
                    Some(part) => text += &part,
                    None => break,
                }
            }
            Some(text)
        })
    }

    pub fn clear() {
        apart(|| {
            for i in 0.. {
                entry(i)?.delete_credential().ok()?;
            }
            Some(())
        });
    }
}

#[cfg(target_os = "android")]
mod store {
    pub fn write(_: &str) -> bool {
        false
    }

    pub fn read() -> Option<String> {
        None
    }

    pub fn clear() {}
}
