// SPDX-License-Identifier: Apache-2.0
//! The Android package. `dx` writes a Gradle project around the Rust library; the icon, colours
//! and activity settings are then replaced and Gradle runs again.

use crate::{dist, icon::Shape, images, package::VERSION, root, run, target_dir, write, Result};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

pub const ACTIVITY: &str = "dev.dioxus.main.MainActivity";
const TRIPLE: &str = "aarch64-linux-android";

pub fn sdk() -> Result<PathBuf> {
    ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .iter()
        .find_map(env::var_os)
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .ok_or_else(|| "set ANDROID_HOME to the Android SDK".into())
}

/// The newest installed build tools.
fn tool(name: &str) -> Result<PathBuf> {
    let dir = sdk()?.join("build-tools");
    let mut found: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| Some(e.ok()?.path().join(name)))
        .filter(|p| p.is_file())
        .collect();
    found.sort();
    found.pop().ok_or_else(|| format!("no {name} in {}", dir.display()))
}

pub fn package() -> Result<PathBuf> {
    // dx reads the workspace relative to the folder it starts in.
    run(Command::new("dx").current_dir(root()).args([
        "build",
        "--package",
        "birdiebeat",
        "--platform",
        "android",
        "--release",
        "--target",
        TRIPLE,
    ]))?;
    let project = project()?;
    dress(&project.join("app/src/main"))?;
    run(Command::new("sh").current_dir(&project).args([
        "gradlew",
        "--no-daemon",
        "--console=plain",
        "assembleRelease",
    ]))?;
    let built = project.join("app/build/outputs/apk/release/app-release-unsigned.apk");
    let apk = dist().join(format!("BirdieBeat-{VERSION}-android-aarch64.apk"));
    sign(&built, &apk)?;
    Ok(apk)
}

/// The Gradle project. dx adds a folder named after the workspace when the target folder is shared.
fn project() -> Result<PathBuf> {
    let dx = target_dir().join("dx");
    let inside = |base: PathBuf| base.join("birdiebeat/release/android/app");
    let nested = fs::read_dir(&dx).into_iter().flatten().flatten().map(|e| inside(e.path()));
    std::iter::once(inside(dx.clone()))
        .chain(nested)
        .filter(|p| p.join("gradlew").is_file())
        .max_by_key(|p| fs::metadata(p.join("app/src/main/jniLibs")).and_then(|m| m.modified()).ok())
        .ok_or_else(|| format!("dx left no Android project in {}", dx.display()))
}

fn dress(main: &Path) -> Result {
    let res = main.join("res");
    for (density, scale) in [("mdpi", 1.0), ("hdpi", 1.5), ("xhdpi", 2.0), ("xxhdpi", 3.0), ("xxxhdpi", 4.0)] {
        let dir = res.join(format!("mipmap-{density}"));
        let _ = fs::remove_file(dir.join("ic_launcher.webp"));
        write(&dir.join("ic_launcher.png"), &images::png((48.0 * scale) as u32, Shape::Rounded))?;
        write(&dir.join("ic_art.png"), &images::png((108.0 * scale) as u32, Shape::Masked))?;
    }
    write(
        &res.join("mipmap-anydpi-v26/ic_launcher.xml"),
        br#"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@mipmap/ic_art" />
    <foreground android:drawable="@android:color/transparent" />
</adaptive-icon>
"#,
    )?;
    // The system bars and the first frame take the page colour in both themes.
    for (folder, page, light) in [("values", "#F2F4EF", true), ("values-night", "#0A100D", false)] {
        let style = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<resources>
    <color name="page">{page}</color>
    <style name="AppTheme" parent="Theme.AppCompat.DayNight.NoActionBar">
        <item name="android:windowBackground">@color/page</item>
        <item name="android:colorBackground">@color/page</item>
        <item name="android:statusBarColor">@color/page</item>
        <item name="android:navigationBarColor">@color/page</item>
        <item name="android:windowLightStatusBar">{light}</item>
        <item name="android:windowLightNavigationBar">{light}</item>
    </style>
</resources>
"#
        );
        write(&res.join(folder).join("styles.xml"), style.as_bytes())?;
    }
    let path = main.join("AndroidManifest.xml");
    let manifest = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    // Without these the system restarts the activity when a setting changes, which ends the app.
    let kept = "orientation|screenLayout|screenSize|smallestScreenSize|keyboard|keyboardHidden|navigation|uiMode|fontScale|density";
    let (from, to) = ("orientation|screenLayout|screenSize|keyboardHidden", kept);
    if !manifest.contains(kept) {
        if !manifest.contains(from) {
            return Err("the Android manifest from dx has changed; update android.rs".into());
        }
        let manifest =
            manifest.replace(from, to).replace("<application ", "<application android:allowBackup=\"false\" ").replace(
                "android:name=\"dev.dioxus.main.MainActivity\"",
                "android:windowSoftInputMode=\"adjustResize\" android:name=\"dev.dioxus.main.MainActivity\"",
            );
        write(&path, manifest.as_bytes())?;
    }
    Ok(())
}

/// Signs with a debug key made on the spot. It proves nothing about who built the package.
fn sign(from: &Path, to: &Path) -> Result {
    let key = target_dir().join("debug.keystore");
    if !key.is_file() {
        run(Command::new("keytool").args(["-genkeypair", "-keystore"]).arg(&key).args([
            "-storepass",
            "android",
            "-keypass",
            "android",
            "-alias",
            "debug",
            "-keyalg",
            "RSA",
            "-keysize",
            "2048",
            "-validity",
            "10000",
            "-dname",
            "CN=Android Debug,O=Android,C=US",
        ]))?;
    }
    crate::make_dir(&dist())?;
    let aligned = target_dir().join("aligned.apk");
    run(Command::new(tool("zipalign")?).args(["-f", "-p", "4"]).arg(from).arg(&aligned))?;
    run(Command::new(tool("apksigner")?)
        .args(["sign", "--ks"])
        .arg(&key)
        .args(["--ks-pass", "pass:android", "--out"])
        .arg(to)
        .arg(&aligned))?;
    let _ = fs::remove_file(to.with_extension("apk.idsig"));
    Ok(())
}
