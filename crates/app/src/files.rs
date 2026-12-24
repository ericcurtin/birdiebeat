// SPDX-License-Identifier: Apache-2.0
//! The data folder and the system file picker.

use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        // An Android process is named after its package, which owns this folder.
        let name = std::fs::read("/proc/self/cmdline").unwrap_or_default();
        let name = String::from_utf8_lossy(&name);
        let package = name.split(['\0', ':']).next().unwrap_or_default();
        PathBuf::from("/data/data").join(package).join("files")
    }
    #[cfg(not(target_os = "android"))]
    {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let home = || var("HOME").unwrap_or_else(std::env::temp_dir);
        if cfg!(windows) {
            var("APPDATA").unwrap_or_else(std::env::temp_dir).join("BirdieBeat")
        } else if cfg!(any(target_os = "macos", target_os = "ios")) {
            home().join("Library/Application Support/BirdieBeat")
        } else {
            var("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share")).join("birdiebeat")
        }
    }
}

#[cfg(target_os = "linux")]
pub async fn pick_csv() -> Option<Vec<u8>> {
    use gtk::prelude::*;
    let dialog = gtk::FileChooserNative::new(
        Some("Choose your shots file"),
        gtk::Window::list_toplevels().first().and_then(|w| w.downcast_ref::<gtk::Window>()),
        gtk::FileChooserAction::Open,
        Some("Import"),
        Some("Cancel"),
    );
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Shots file"));
    for pattern in ["*.csv", "*.CSV", "*.txt"] {
        filter.add_pattern(pattern);
    }
    dialog.add_filter(filter);
    let answer = dialog.run_future().await;
    let path = dialog.filename().filter(|_| answer == gtk::ResponseType::Accept)?;
    dialog.destroy();
    tokio::task::spawn_blocking(move || std::fs::read(path)).await.ok().map(Result::unwrap_or_default)
}

#[cfg(any(windows, target_os = "macos"))]
pub async fn pick_csv() -> Option<Vec<u8>> {
    let file = rfd::AsyncFileDialog::new()
        .set_title("Choose your shots file")
        .add_filter("Shots file", &["csv", "CSV", "txt"])
        .pick_file()
        .await?;
    Some(file.read().await)
}

/// The web view opens the phone's own picker for a file input. The contents come back as text,
/// because the picker hands over a stream and not a path.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub async fn pick_csv() -> Option<Vec<u8>> {
    let mut picker = dioxus::prelude::document::eval(
        "const input = document.createElement('input');
         input.type = 'file';
         input.accept = '.csv,text/csv,text/comma-separated-values,text/plain,application/vnd.ms-excel';
         input.style.display = 'none';
         document.body.appendChild(input);
         const done = (value) => { input.remove(); dioxus.send(value); };
         input.addEventListener('cancel', () => done(null));
         input.addEventListener('change', async () => {
             const file = input.files[0];
             try { done(file ? await file.text() : null); } catch (e) { done(''); }
         });
         input.click();",
    );
    picker.recv::<Option<String>>().await.ok().flatten().map(String::into_bytes)
}
