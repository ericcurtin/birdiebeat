// SPDX-License-Identifier: Apache-2.0
use crate::{output, root, Result};
use std::process::Command;

const BANNED: [&str; 27] = [
    "png", "ico", "icns", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "mp4", "webm", "mov", "ttf", "otf", "woff",
    "woff2", "jar", "keystore", "jks", "apk", "ipa", "dmg", "zip", "gz", "deb", "exe", "so",
];

/// Looks at every file git tracks or would add.
pub fn run() -> Result {
    let list = output(Command::new("git").current_dir(root()).args([
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
    ]))?;
    let mut bad = Vec::new();
    let mut seen = 0;
    for name in list.split('\0').filter(|n| !n.is_empty()) {
        let path = root().join(name);
        if !path.is_file() {
            continue;
        }
        seen += 1;
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if BANNED.contains(&extension.as_str()) {
            bad.push(format!("{name}: .{extension} files do not belong in the repository"));
            continue;
        }
        // Exit code 1 only means the files differ.
        let numstat = Command::new("git")
            .current_dir(root())
            .args(["diff", "--no-index", "--numstat", "--", if cfg!(windows) { "NUL" } else { "/dev/null" }, name])
            .output()
            .map_err(|e| e.to_string())?;
        if numstat.stdout.starts_with(b"-\t-\t") {
            bad.push(format!("{name}: git sees this as binary"));
        }
    }
    if seen == 0 {
        return Err("no files to check".into());
    }
    if bad.is_empty() {
        println!("{seen} files checked, no binaries");
        Ok(())
    } else {
        Err(bad.join("\n"))
    }
}
