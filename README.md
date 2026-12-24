# BirdieBeat

**In development.** Packages and demo videos are not published yet, so those links do not work. Follow along in the [progress screenshots](https://github.com/ericcurtin/birdiebeat/releases/tag/progress).

Daily rings, streaks, awards and coaching for golf simulator practice. BirdieBeat reads the shots
file you can download from the GSPro portal and turns it into something that gets you back to the
mat tomorrow.

- **Today**: three rings for swings, clean strikes and practice minutes, with goals you set.
- **Clubs**: how far you really carry each club, how often you strike it well, and where it lands.
- **Awards**: 70 medals in four tiers, levels, a weekly streak and three challenges built from your
  own weak spots.
- **Coach**: what to work on first, with the numbers behind it, and a plain warning when there are
  too few shots to tell.

Your shots stay on your device. There is no account, no tracking and no server.

BirdieBeat is an independent project. It is not affiliated with, endorsed by or supported by GSPro.

## Demo videos

Each video is the app itself on that platform, playing its guided tour with made-up rounds.

| Platform | Video |
| --- | --- |
| macOS | [birdiebeat-demo-macos-aarch64.mp4](https://github.com/ericcurtin/birdiebeat/releases/download/demo-videos/birdiebeat-demo-macos-aarch64.mp4) |
| iPhone (simulator) | [birdiebeat-demo-iphone.mp4](https://github.com/ericcurtin/birdiebeat/releases/download/demo-videos/birdiebeat-demo-iphone.mp4) |
| Android | [birdiebeat-demo-android.mp4](https://github.com/ericcurtin/birdiebeat/releases/download/demo-videos/birdiebeat-demo-android.mp4) |
| Windows x86_64 | [birdiebeat-demo-windows-x86_64.mp4](https://github.com/ericcurtin/birdiebeat/releases/download/demo-videos/birdiebeat-demo-windows-x86_64.mp4) |
| Windows aarch64 | [birdiebeat-demo-windows-aarch64.mp4](https://github.com/ericcurtin/birdiebeat/releases/download/demo-videos/birdiebeat-demo-windows-aarch64.mp4) |
| Linux x86_64 | [birdiebeat-demo-linux-x86_64.mp4](https://github.com/ericcurtin/birdiebeat/releases/download/demo-videos/birdiebeat-demo-linux-x86_64.mp4) |
| Linux aarch64 | [birdiebeat-demo-linux-aarch64.mp4](https://github.com/ericcurtin/birdiebeat/releases/download/demo-videos/birdiebeat-demo-linux-aarch64.mp4) |

## Install

Packages are on the [releases page](https://github.com/ericcurtin/birdiebeat/releases). None of them
is signed with a paid developer account, so most systems ask before they run it.

| Platform | Package | Notes |
| --- | --- | --- |
| macOS 12 or later, Apple silicon | `.dmg` | Ad-hoc signed, not notarised. The first time, open it from System Settings, Privacy & Security, Open Anyway. |
| Windows 10 or 11, x86_64 or aarch64 | `.zip` | Not signed. SmartScreen may ask: More info, Run anyway. Needs the WebView2 runtime, which Windows 11 includes. |
| Linux, x86_64 or aarch64 | `.deb` or `.tar.gz` | Built on Ubuntu 24.04. Needs GTK 3 and WebKitGTK 4.1; the `.deb` pulls them in. |
| Android 8 or later, arm64 | `.apk` | Signed with a throwaway debug key made during the build. Uninstall the old version before installing a new one, because the key changes. |
| iPhone and iPad, iOS 15 or later | `.ipa` | Not signed. It has to be signed with your own Apple ID, for example with Xcode or a sideloading tool. |
| iOS simulator | `-ios-simulator-aarch64.zip` | Unzip it, then `xcrun simctl install booted BirdieBeat.app`. |

## Import your shots

1. On the GSPro portal, open your Shots page.
2. Choose the rounds you want and download the CSV file.
3. In BirdieBeat, press **Import shots file**. On a computer you can also run
   `birdiebeat PlayerShots.csv`.

Import as often as you like. Shots that are already there are skipped, and awards you have earned are
never taken away.

No file to hand? Press **Try sample rounds**, or start with `birdiebeat --sample`. Those rounds are
made up and nothing is saved.

The shots file has no scores, putts, par or handicap. Features that need them stay locked and say
why. Many holes also end with a wedge row that repeats the shot before it; BirdieBeat keeps those
rows but leaves them out of your numbers.

## Portal sync, and why it is off

BirdieBeat can also fetch rounds from the portal, which adds scores and strokes gained. It is off
until you turn it on, and you should read this first:

> **GSPro's terms prohibit scripts and automated collection of data from the portal. This feature is
> one. Using it can get your GSPro account closed.**

If you turn it on, it runs only when you press Sync, asks for one round at a time with a pause between
them, skips rounds you already have, waits at least 15 minutes between syncs and stops when the portal
refuses a request. It sends its real name, reads only, and never stores your password. The session is
kept in the system's credential store, or in the app's private storage on Android.

Sign-in is by email and password. If you sign in to the portal with Google, use file import.

Sync has only been tested against a mock server with made-up data.

## How the points work

| You get | XP |
| --- | --- |
| A swing | 1 |
| A clean strike | 2 |
| A practice minute | 1 |
| A closed ring | 25 |
| A week that met your goal of active days | 50 |
| A weekly challenge | 100 |
| An award | 50 to 400, by tier |

Level *n* starts at 150 × *n* × (*n* − 1) XP. Four goal weeks in a row earn a freeze, which covers one
missed week.

A **clean strike** has a smash factor at or above a mark set for each club. When club speed was not
measured, it is a carry of at least 92% of your usual with that club.

## Build it

You need Rust 1.88 or later.

- **Linux**: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev libssl-dev`
- **macOS**: the Xcode command line tools. iPhone builds need the full Xcode.
- **Windows**: the Visual Studio C++ build tools.
- **Android**: the SDK with platform 34 and an NDK, JDK 17, `ANDROID_HOME` and `ANDROID_NDK_HOME`
  set, and [`dx`](https://dioxuslabs.com/learn/0.7/getting_started) 0.7.12.

```sh
cargo run --release                  # run the app
cargo run --release -- --sample      # run it with made-up rounds
cargo test --workspace
cargo xtask package linux            # or windows, macos, ios, ios-sim, android; written to dist/
cargo xtask demo linux               # record the guided tour; needs ffmpeg
```

The user interface is [Dioxus](https://dioxuslabs.com) with one stylesheet. The code is split into:

| Crate | What it holds |
| --- | --- |
| `crates/core` | Shot model, CSV import, storage, statistics, awards, coach, sample data |
| `crates/sync` | The portal client |
| `crates/app` | The interface |
| `crates/xtask` | Icon drawing, packaging, demo recording, repository checks |

The repository holds text only. The icon, medals, rings and charts are drawn by code, and
`cargo xtask check-binaries` fails if a binary or image file is added. Packages and videos go to
GitHub releases.

## Licence

[Apache-2.0](LICENSE)
