// SPDX-License-Identifier: Apache-2.0
//! Release packages. Nothing here needs a signing account.

use crate::{android, copy, dist, fresh, icon::Shape, images, make_dir, root, target_dir, write, Result};
use std::{
    env::consts::ARCH,
    path::{Path, PathBuf},
    process::Command,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ID: &str = "io.github.ericcurtin.birdiebeat";
const SUMMARY: &str = "Activity rings, streaks and awards for simulator golf";

pub fn run_target(target: &str) -> Result<PathBuf> {
    match target {
        "linux" => linux(),
        "windows" => windows(),
        "macos" => macos(),
        "android" => android::package(),
        "ios" => ios(false),
        "ios-sim" => ios(true),
        other => Err(format!("unknown target {other}")),
    }
}

pub fn run(target: &str) -> Result {
    println!("{}", run_target(target)?.display());
    Ok(())
}

/// Builds the program and returns its path.
pub fn build(triple: Option<&str>) -> Result<PathBuf> {
    let mut cargo = Command::new(env!("CARGO"));
    cargo.current_dir(root()).args(["build", "--release", "--locked", "-p", "birdiebeat"]);
    let mut dir = target_dir();
    if let Some(t) = triple {
        cargo.args(["--target", t]);
        dir.push(t);
    }
    crate::run(&mut cargo)?;
    Ok(dir.join("release").join(if cfg!(windows) { "birdiebeat.exe" } else { "birdiebeat" }))
}

fn linux() -> Result<PathBuf> {
    let program = build(None)?;
    let name = format!("birdiebeat-{VERSION}-linux-{ARCH}");
    let tree = dist().join(&name);
    fresh(&tree)?;
    let desktop = format!(
        "[Desktop Entry]\nType=Application\nName=BirdieBeat\nComment={SUMMARY}\nExec=birdiebeat\nIcon={ID}\nCategories=Sports;Utility;\nStartupWMClass=birdiebeat\n"
    );
    let share = |base: &Path| -> Result {
        write(&base.join(format!("share/applications/{ID}.desktop")), desktop.as_bytes())?;
        for size in [48, 128, 256, 512] {
            write(
                &base.join(format!("share/icons/hicolor/{size}x{size}/apps/{ID}.png")),
                &images::png(size, Shape::Rounded),
            )?;
        }
        copy(&root().join("LICENSE"), &base.join("share/doc/birdiebeat/copyright"))
    };
    copy(&program, &tree.join("bin/birdiebeat"))?;
    share(&tree)?;
    copy(&root().join("README.md"), &tree.join("README.md"))?;
    let archive = dist().join(format!("{name}.tar.gz"));
    crate::run(Command::new("tar").current_dir(dist()).arg("-czf").arg(&archive).args([
        "--owner=0",
        "--group=0",
        &name,
    ]))?;

    let deb_arch = if ARCH == "aarch64" { "arm64" } else { "amd64" };
    let deb_tree = dist().join("deb");
    fresh(&deb_tree)?;
    copy(&program, &deb_tree.join("usr/bin/birdiebeat"))?;
    share(&deb_tree.join("usr"))?;
    let control = format!(
        "Package: birdiebeat\nVersion: {VERSION}\nArchitecture: {deb_arch}\nMaintainer: The BirdieBeat authors <noreply@github.com>\nDepends: libwebkit2gtk-4.1-0, libgtk-3-0t64 | libgtk-3-0, libxdo3, libssl3t64 | libssl3, libc6\nSection: misc\nPriority: optional\nHomepage: https://github.com/ericcurtin/birdiebeat\nDescription: {SUMMARY}\n Turns golf simulator shot files into daily rings, streaks and awards.\n"
    );
    write(&deb_tree.join("DEBIAN/control"), control.as_bytes())?;
    let deb = dist().join(format!("birdiebeat_{VERSION}_{deb_arch}.deb"));
    crate::run(Command::new("dpkg-deb").args(["--root-owner-group", "--build"]).arg(&deb_tree).arg(&deb))?;
    Ok(archive)
}

fn windows() -> Result<PathBuf> {
    let program = build(None)?;
    let name = format!("birdiebeat-{VERSION}-windows-{ARCH}");
    let tree = dist().join(&name);
    fresh(&tree)?;
    copy(&program, &tree.join("BirdieBeat.exe"))?;
    copy(&root().join("LICENSE"), &tree.join("LICENSE.txt"))?;
    copy(&root().join("README.md"), &tree.join("README.md"))?;
    let archive = dist().join(format!("{name}.zip"));
    // The tar that ships with Windows writes zip files.
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let tar = Path::new(&system).join("System32").join("tar.exe");
    crate::run(Command::new(tar).current_dir(dist()).args(["-a", "-cf"]).arg(&archive).arg(&name))?;
    Ok(archive)
}

fn plist(entries: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>CFBundleName</key><string>BirdieBeat</string>\n<key>CFBundleDisplayName</key><string>BirdieBeat</string>\n<key>CFBundleExecutable</key><string>birdiebeat</string>\n<key>CFBundleIdentifier</key><string>{ID}</string>\n<key>CFBundlePackageType</key><string>APPL</string>\n<key>CFBundleShortVersionString</key><string>{VERSION}</string>\n<key>CFBundleVersion</key><string>{VERSION}</string>\n<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>\n{entries}</dict></plist>\n"
    )
}

/// The Mac app bundle, signed for this machine only.
pub fn mac_app() -> Result<PathBuf> {
    std::env::set_var("MACOSX_DEPLOYMENT_TARGET", "12.0");
    let program = build(Some("aarch64-apple-darwin"))?;
    let app = dist().join("BirdieBeat.app");
    fresh(&app)?;
    copy(&program, &app.join("Contents/MacOS/birdiebeat"))?;
    write(&app.join("Contents/Resources/birdiebeat.icns"), &images::icns())?;
    copy(&root().join("LICENSE"), &app.join("Contents/Resources/LICENSE"))?;
    let info = plist(
        "<key>CFBundleIconFile</key><string>birdiebeat</string>\n<key>LSMinimumSystemVersion</key><string>12.0</string>\n<key>LSApplicationCategoryType</key><string>public.app-category.sports</string>\n<key>NSHighResolutionCapable</key><true/>\n",
    );
    write(&app.join("Contents/Info.plist"), info.as_bytes())?;
    crate::run(Command::new("codesign").args(["--force", "--deep", "--sign", "-"]).arg(&app))?;
    Ok(app)
}

fn macos() -> Result<PathBuf> {
    let app = mac_app()?;
    let stage = dist().join("dmg");
    fresh(&stage)?;
    crate::run(Command::new("cp").arg("-R").arg(&app).arg(&stage))?;
    crate::run(Command::new("ln").args(["-s", "/Applications"]).arg(stage.join("Applications")))?;
    let dmg = dist().join(format!("BirdieBeat-{VERSION}-macos-aarch64.dmg"));
    crate::run(
        Command::new("hdiutil")
            .args(["create", "-ov", "-format", "UDZO", "-volname", "BirdieBeat", "-srcfolder"])
            .arg(&stage)
            .arg(&dmg),
    )?;
    Ok(dmg)
}

/// The iPhone app bundle for a device or the simulator.
pub fn ios_app(simulator: bool) -> Result<PathBuf> {
    std::env::set_var("IPHONEOS_DEPLOYMENT_TARGET", "15.0");
    let triple = if simulator { "aarch64-apple-ios-sim" } else { "aarch64-apple-ios" };
    let program = build(Some(triple))?;
    let app = dist().join(triple).join("BirdieBeat.app");
    fresh(&app)?;
    copy(&program, &app.join("birdiebeat"))?;
    for (name, size) in [("Icon60@2x", 120), ("Icon60@3x", 180), ("Icon76@2x~ipad", 152), ("Icon83.5@2x~ipad", 167)] {
        write(&app.join(format!("{name}.png")), &images::png(size, Shape::Full))?;
    }
    let platform = if simulator { "iPhoneSimulator" } else { "iPhoneOS" };
    let info = plist(&format!(
        "<key>LSRequiresIPhoneOS</key><true/>\n<key>MinimumOSVersion</key><string>15.0</string>\n<key>CFBundleSupportedPlatforms</key><array><string>{platform}</string></array>\n<key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>\n<key>UILaunchScreen</key><dict/>\n<key>UIRequiredDeviceCapabilities</key><array><string>arm64</string></array>\n<key>UISupportedInterfaceOrientations</key><array><string>UIInterfaceOrientationPortrait</string><string>UIInterfaceOrientationLandscapeLeft</string><string>UIInterfaceOrientationLandscapeRight</string></array>\n<key>CFBundleIcons</key><dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconFiles</key><array><string>Icon60</string></array></dict></dict>\n<key>CFBundleIcons~ipad</key><dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconFiles</key><array><string>Icon60</string><string>Icon76</string><string>Icon83.5</string></array></dict></dict>\n"
    ));
    write(&app.join("Info.plist"), info.as_bytes())?;
    if simulator {
        crate::run(Command::new("codesign").args(["--force", "--sign", "-"]).arg(&app))?;
    }
    Ok(app)
}

fn ios(simulator: bool) -> Result<PathBuf> {
    let app = ios_app(simulator)?;
    let (folder, file) = if simulator {
        (app.parent().unwrap().to_path_buf(), format!("BirdieBeat-{VERSION}-ios-simulator-aarch64.zip"))
    } else {
        let payload = dist().join("ipa/Payload");
        fresh(&payload)?;
        crate::run(Command::new("cp").arg("-R").arg(&app).arg(&payload))?;
        (dist().join("ipa"), format!("BirdieBeat-{VERSION}-ios-aarch64-unsigned.ipa"))
    };
    let out = dist().join(file);
    make_dir(&dist())?;
    let _ = std::fs::remove_file(&out);
    let inside = if simulator { "BirdieBeat.app" } else { "Payload" };
    crate::run(Command::new("zip").current_dir(folder).args(["-qry"]).arg(&out).arg(inside))?;
    Ok(out)
}
