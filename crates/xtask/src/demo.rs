// SPDX-License-Identifier: Apache-2.0
//! Records the app's own guided tour (`--demo-tour`) on the platform it runs on.

use crate::{android, dist, make_dir, output, package, write, Result};
use std::{
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::sleep,
    time::Duration,
};

/// A little longer than the tour (73 s), so its end is on the video.
const SECONDS: u64 = 78;
/// The recording is longer still, because the time before the app is drawn is cut off.
const RECORDED: u64 = SECONDS + 40;

/// Ends the process when it goes out of scope, also after an error.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Running {
    fn still_there(&mut self) -> Result {
        match self.0.try_wait() {
            Ok(None) => Ok(()),
            Ok(Some(s)) => Err(format!("the app ended during the tour with {s}")),
            Err(e) => Err(e.to_string()),
        }
    }
}

fn start(command: &mut Command) -> Result<Running> {
    eprintln!("+ {command:?} &");
    command.spawn().map(Running).map_err(|e| format!("{:?} did not start: {e}", command.get_program()))
}

fn wait(seconds: u64) {
    sleep(Duration::from_secs(seconds));
}

pub fn run(platform: &str) -> Result {
    make_dir(&dist())?;
    let name = match platform {
        "linux" | "windows" => format!("birdiebeat-demo-{platform}-{}.mp4", std::env::consts::ARCH),
        "macos" => "birdiebeat-demo-macos-aarch64.mp4".into(),
        "android" => "birdiebeat-demo-android.mp4".into(),
        "ios-sim" => "birdiebeat-demo-iphone.mp4".into(),
        other => return Err(format!("unknown platform {other}")),
    };
    let video = dist().join(name);
    match platform {
        "linux" => linux(&video),
        "windows" => windows(&video),
        "macos" => macos(&video),
        "android" => android(&video),
        _ => iphone(&video),
    }?;
    // Phone recorders stop at the last change, and the tour's quiet start can pass before the app is drawn.
    let least = if matches!(platform, "android" | "ios-sim") { 65.0 } else { SECONDS as f64 - 1.0 };
    check(&video, least)?;
    println!("{}", video.display());
    Ok(())
}

/// Refuses a video that is too short, or that hardly changes, as a frozen or blank app would.
fn check(video: &Path, least: f64) -> Result {
    let seconds: f64 = output(
        Command::new("ffprobe").args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(video),
    )?
    .trim()
    .parse()
    .map_err(|_| "the video has no length".to_string())?;
    if !(least..=95.0).contains(&seconds) {
        return Err(format!("the video lasts {seconds:.0} s, expected {least:.0} to 95 s"));
    }
    let scenes = Command::new("ffmpeg")
        .args(["-hide_banner", "-i"])
        .arg(video)
        .args(["-vf", "fps=2,select='gt(scene,0.02)',metadata=print", "-an", "-f", "null", "-"])
        .output()
        .map_err(|e| e.to_string())?;
    let changes = String::from_utf8_lossy(&scenes.stderr).matches("lavfi.scene_score").count();
    if changes < 6 {
        return Err(format!("the picture changed only {changes} times; the app may not have been on screen"));
    }
    eprintln!("{seconds:.0} s, {changes} scene changes");
    Ok(())
}

/// The second at which the app is drawn: the middle of the picture is light, with detail in many
/// rows. An empty window, a desktop and a console all fail this.
fn drawn(raw: &Path, filter: &str) -> Result<f64> {
    const WIDTH: usize = 64;
    const HEIGHT: usize = 48;
    let filter = format!("{filter},fps=10,crop=iw*0.8:ih*0.6,scale={WIDTH}:{HEIGHT}:flags=area,format=gray");
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(raw)
        .args(["-vf", &filter, "-f", "rawvideo", "-"])
        .output()
        .map_err(|e| e.to_string())?;
    let first = out.stdout.as_chunks::<{ WIDTH * HEIGHT }>().0.iter().position(|picture| {
        let light = picture.iter().map(|&p| usize::from(p)).sum::<usize>() > 200 * picture.len();
        let detail = |row: &&[u8; WIDTH]| row.iter().max().unwrap() - row.iter().min().unwrap() > 24;
        light && picture.as_chunks().0.iter().filter(detail).count() >= HEIGHT / 4
    });
    // The page fades in for a moment.
    first.map(|n| n as f64 / 10.0 + 0.8).ok_or_else(|| "the app was never drawn on the recording".into())
}

fn encode(from: &Path, to: &Path, filter: &str) -> Result {
    let start = drawn(from, filter)?;
    crate::run(
        Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-ss", &start.to_string(), "-i"])
            .arg(from)
            .args([
                "-t",
                &SECONDS.to_string(),
                "-vf",
                filter,
                "-an",
                "-c:v",
                "libx264",
                "-crf",
                "20",
                "-preset",
                "medium",
            ])
            .args(["-pix_fmt", "yuv420p", "-movflags", "+faststart"])
            .arg(to),
    )
}

fn grab(input: &[&str], raw: &Path) -> Result<Child> {
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg
        .args(["-y", "-v", "error"])
        .args(input)
        .args([
            "-t",
            &RECORDED.to_string(),
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "12",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(raw)
        .stdin(Stdio::null());
    eprintln!("+ {ffmpeg:?} &");
    ffmpeg.spawn().map_err(|e| format!("ffmpeg did not start: {e}"))
}

fn finish(mut recorder: Child) -> Result {
    match recorder.wait() {
        Ok(s) if s.success() => Ok(()),
        other => Err(format!("recording ended with {other:?}")),
    }
}

fn linux(video: &Path) -> Result {
    let program = package::build(None)?;
    let display = ":97";
    let _screen = start(Command::new("Xvfb").args([display, "-screen", "0", "1440x900x24", "-nolisten", "tcp"]))?;
    wait(2);
    let _manager = start(Command::new("openbox").env("DISPLAY", display));
    let mut app = start(
        Command::new(program)
            .args(["--demo-tour", "--size", "1440x860"])
            .env("DISPLAY", display)
            .env("GDK_BACKEND", "x11")
            .env("LIBGL_ALWAYS_SOFTWARE", "1"),
    )?;
    wait(2);
    let raw = dist().join("demo-raw.mkv");
    finish(grab(
        &["-f", "x11grab", "-framerate", "30", "-draw_mouse", "0", "-video_size", "1440x900", "-i", display],
        &raw,
    )?)?;
    app.still_there()?;
    encode(&raw, video, "format=yuv420p")
}

/// The screen without the taskbar, as a crop filter.
fn work_area() -> Result<String> {
    let script = "Add-Type -AssemblyName System.Windows.Forms; \
        $a = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea; \
        '{0}:{1}:{2}:{3}' -f $a.Width, $a.Height, $a.X, $a.Y";
    let area = output(Command::new("powershell").args(["-NoProfile", "-Command", script]))?;
    Ok(format!("crop={}", area.trim()))
}

/// Fails if another window covers the app.
fn on_top(app: &Running) -> Result {
    let script = crate::root().join("crates/xtask/src/on-top.ps1");
    crate::run(
        Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(script)
            .args(["-Id", &app.0.id().to_string()]),
    )
}

fn windows(video: &Path) -> Result {
    let program = package::build(None)?;
    let area = work_area()?;
    let mut app = start(Command::new(program).args(["--demo-tour", "--size", "full"]))?;
    let raw = dist().join("demo-raw.mkv");
    let recorded = grab(&["-f", "gdigrab", "-framerate", "30", "-draw_mouse", "0", "-i", "desktop"], &raw)?;
    let covered = on_top(&app);
    let recorded = finish(recorded);
    // Shows what covered the app, should the recording be refused.
    write(&dist().join("demo-processes.txt"), output(Command::new("tasklist").arg("/v"))?.as_bytes())?;
    recorded?;
    app.still_there()?;
    covered?;
    on_top(&app)?;
    encode(&raw, video, &format!("{area},scale=trunc(iw/2)*2:trunc(ih/2)*2"))
}

fn macos(video: &Path) -> Result {
    let app = package::mac_app()?;
    let raw = dist().join("demo-raw.mov");
    let limit = RECORDED.to_string();
    // The system recorder comes first; ffmpeg covers machines where it may not record video.
    let mut last = Ok(());
    for own in [true, false] {
        let _ = std::fs::remove_file(&raw);
        let program = app.join("Contents/MacOS/birdiebeat");
        let mut running = start(Command::new(program).args(["--demo-tour", "--size", "1280x860"]))?;
        wait(3);
        last = if own {
            crate::run(Command::new("screencapture").args(["-v", "-x", "-V", &limit]).arg(&raw).stdin(Stdio::null()))
        } else {
            let screen =
                ["-f", "avfoundation", "-framerate", "30", "-pixel_format", "nv12", "-i", "Capture screen 0:none"];
            grab(&screen, &raw).and_then(finish)
        };
        running.still_there()?;
        drop(running);
        if last.is_ok() && raw.is_file() {
            return encode(&raw, video, "fps=30,scale=1440:-2");
        }
    }
    last.and(Err("nothing could record the screen".into()))
}

fn adb(args: &[&str]) -> Result<String> {
    eprintln!("+ adb {}", args.join(" "));
    output(Command::new(android::sdk()?.join("platform-tools").join("adb")).args(args))
}

/// Needs a running emulator or a connected device.
fn android(video: &Path) -> Result {
    // A package that is already there saves building with the emulator running.
    let built = android::apk();
    let apk = if built.is_file() { built } else { package::run_target("android")? };
    let id = package::ID;
    // A slow emulator reports its own launcher as stuck, which would cover the app. Stopping the
    // launcher also closes a report that is already there.
    adb(&["shell", "settings", "put", "global", "hide_error_dialogs", "1"])?;
    adb(&["shell", "am", "force-stop", "com.google.android.apps.nexuslauncher"])?;
    adb(&["install", "-r", &apk.to_string_lossy()])?;
    let launch = format!("{id}/{}", android::ACTIVITY);
    // The first start on a fresh emulator is slow, so it happens before the recording.
    adb(&["shell", "am", "start", "-W", "-n", &launch])?;
    wait(20);
    adb(&["shell", "am", "force-stop", id])?;
    adb(&["shell", "setprop", "debug.birdiebeat.args", "--demo-tour"])?;
    let raw = "/sdcard/birdiebeat-demo.mp4";
    adb(&["shell", "am", "start", "-W", "-n", &launch])?;
    let limit = RECORDED.to_string();
    let recorded = adb(&["shell", "screenrecord", "--bit-rate", "12000000", "--time-limit", &limit, raw]);
    adb(&["shell", "setprop", "debug.birdiebeat.args", "''"])?;
    recorded?;
    write(&dist().join("demo-logcat.txt"), adb(&["logcat", "-d"])?.as_bytes())?;
    let screens = adb(&["shell", "dumpsys", "activity", "activities"])?;
    let in_front = screens.lines().any(|l| l.contains("ResumedActivity") && l.contains(id));
    let local: PathBuf = dist().join("demo-raw.mp4");
    adb(&["pull", raw, &local.to_string_lossy()])?;
    adb(&["shell", "rm", raw])?;
    if !in_front {
        return Err("the app left the screen during the tour".into());
    }
    encode(&local, video, "fps=30,scale=720:-2")
}

/// Needs a booted simulator.
fn iphone(video: &Path) -> Result {
    let app = package::ios_app(true)?;
    let simctl = |args: &[&str]| crate::run(Command::new("xcrun").arg("simctl").args(args));
    simctl(&["install", "booted", &app.to_string_lossy()])?;
    simctl(&[
        "status_bar",
        "booted",
        "override",
        "--time",
        "9:41",
        "--batteryState",
        "charged",
        "--batteryLevel",
        "100",
    ])?;
    // The first start on a fresh simulator is slow, so it happens before the recording.
    simctl(&["launch", "booted", package::ID])?;
    wait(20);
    simctl(&["terminate", "booted", package::ID])?;
    let raw = dist().join("demo-raw.mp4");
    let mut recorder = Command::new("xcrun")
        .args(["simctl", "io", "booted", "recordVideo", "--codec=h264", "--force"])
        .arg(&raw)
        .spawn()
        .map_err(|e| format!("simctl did not start: {e}"))?;
    // Both the recorder and the launch can take many seconds; the tour must not begin first.
    wait(10);
    simctl(&["launch", "booted", package::ID, "--demo-tour"])?;
    wait(RECORDED);
    // The recorder only writes a complete file when it is interrupted.
    crate::run(Command::new("kill").args(["-INT", &recorder.id().to_string()]))?;
    recorder.wait().map_err(|e| e.to_string())?;
    encode(&raw, video, "fps=30,scale=720:-2")
}
