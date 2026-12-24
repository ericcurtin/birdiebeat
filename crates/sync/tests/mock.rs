// SPDX-License-Identifier: Apache-2.0
//! Runs the client against a local mock with made-up data. Nothing here reaches the internet.

use birdiebeat_core::{Library, Measure};
use birdiebeat_sync::{load_session, run, save_session, Client, SyncError};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

const PLAYER: &str = "00000000-1111-2222-3333-444444444444";

#[derive(Clone, Debug)]
struct Seen {
    line: String,
    headers: String,
    body: String,
    at: Instant,
}

struct Mock {
    base: String,
    seen: Arc<Mutex<Vec<Seen>>>,
}

type Answer = (u16, Vec<(&'static str, String)>, String);

fn mock(answer: impl Fn(&Seen, usize) -> Answer + Send + 'static) -> Mock {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                continue;
            }
            let (mut headers, mut length) = (String::new(), 0);
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                if let Some(n) = h.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
                headers += &h.to_lowercase();
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let request =
                Seen { line: line.trim().into(), headers, body: String::from_utf8(body).unwrap(), at: Instant::now() };
            let n = log.lock().unwrap().len();
            let (code, extra, text) = answer(&request, n);
            log.lock().unwrap().push(request);
            let extra: String = extra.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect();
            let _ = write!(
                stream,
                "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{text}",
                text.len()
            );
        }
    });
    Mock { base, seen }
}

fn round(n: u32) -> Value {
    json!({ "roundKey": format!("r{n}"), "roundKeyPlayerKey": format!("r{n}|p"), "roundBegin": format!("2026-02-0{n}T18:30:12.5"),
        "courseName": "Larkmoor Links", "roundType": "Stroke Play", "par": 72, "total": "84", "net": 70, "holeCount": 18 })
}

fn portal(request: &Seen) -> Answer {
    let signed_in = request.headers.contains(".auth=token");
    let path = request.line.split(' ').nth(1).unwrap();
    match (request.line.split(' ').next().unwrap(), path) {
        ("GET", "/Identity/Account/Login") => (
            200,
            vec![("Set-Cookie", ".anti=abc; path=/; httponly".into())],
            r#"<form><input name="__RequestVerificationToken" type="hidden" value="tok+en/1=" /></form>"#.into(),
        ),
        ("POST", "/Identity/Account/Login") => {
            let good = request.body.contains("Input.Email=player%40example.com")
                && request.body.contains("Input.Password=correct%20horse%26")
                && request.body.contains("__RequestVerificationToken=tok%2Ben%2F1%3D")
                && request.headers.contains(".anti=abc");
            if good {
                (302, vec![("Set-Cookie", ".auth=token; path=/".into()), ("Location", "/".into())], String::new())
            } else {
                (200, vec![], "<form>Invalid login attempt.</form>".into())
            }
        }
        ("GET", "/analytics/rounds") if signed_in => {
            (200, vec![], format!("<script>var selectedPlayer = \"{PLAYER}\";</script>"))
        }
        ("POST", "/analytics/rounds/LoadData") if signed_in => (200, vec![], json!({
            "Rounds_Rounds": [round(1), round(2), round(3)],
            "RoundScores": [{ "roundKeyPlayerKey": "r2|p", "birdie": 2, "par": 9, "bogey": 5, "doubleBogey": 2, "puttsValue": 31, "greensValue": 9, "greensTarget": 7, "greensValuePercent": "50.0", "greensEndValue": 100 }],
            "RoundScorecards": [],
            "RoundStrokesGained": [
                { "roundKeyPlayerKey": "r1|p", "tee": 0, "approach": 0, "around": 0, "putting": 0, "total": 0 },
                { "roundKeyPlayerKey": "r2|p", "tee": 0.4, "approach": -1.2, "around": -0.1, "putting": 0.3, "total": -0.6 }],
            "PlayerHandicaps": [{ "grossScore": 84, "postRoundHandicap": 12.1 }],
            "Units": { "distanceUoM": "yd", "distanceFactor": 1.09361 }
        }).to_string()),
        ("POST", "/analytics/shots/LoadData") if signed_in => {
            let body: Value = serde_json::from_str(&request.body).unwrap();
            assert_eq!((&body["selectedPlayer"], &body["refreshCache"]), (&json!(PLAYER), &json!(false)));
            let key = body["roundKeyPlayerKey"].as_str().unwrap();
            let day = &key[1..2];
            let row = |measure: &str, value: f64| json!({ "shotKey": format!("{key}-1"), "measure": measure, "value": value, "stringFormat": "0.0",
                "courseName": "Larkmoor Links", "roundBegin": format!("2026-02-0{day}T18:30:12.5"), "dateCreated": format!("2026-02-0{day}T18:31:40.25"),
                "hole": 1, "holeShot": 1, "globalShotNumber": 1, "clubName": "DR", "isRoundTypeRound": true });
            (200, vec![], json!({ "PlayerShots": [], "Units": { "speedUoM": " mph", "distanceUoM": " yd" },
                "PlayerShotMeasures": [row("Carry Dist", 221.5), row("Offline", -7.0), row("Club Speed", 0.0)] }).to_string())
        }
        _ => (302, vec![("Location", "/Identity/Account/Login".into())], String::new()),
    }
}

fn client(mock: &Mock, pause: u64) -> Client {
    Client::at(&mock.base, Duration::from_millis(pause))
}

const EMAIL: &str = "player@example.com";
const PASSWORD: &str = "correct horse&";

#[test]
fn signs_in_and_fetches_only_missing_rounds() {
    let mock = mock(|r, _| portal(r));
    let client = client(&mock, 40);
    let session = client.sign_in(EMAIL, PASSWORD).unwrap();
    let mut steps = Vec::new();
    let out = run(&client, &session, |r| r.score.key == "r1|p", |p| steps.push((p.done, p.total))).unwrap();
    assert_eq!((out.fetched, out.scores.len(), out.stopped), (2, 3, None));
    assert_eq!(steps, [(0, 2), (1, 2), (2, 2)]);

    let r2 = out.scores.iter().find(|s| s.key == "r2|p").unwrap();
    assert_eq!((r2.total, r2.birdies, r2.greens_pct), (Some(84), 2, Some(50.0)));
    assert_eq!(r2.gained.unwrap().approach, -1.2);
    assert_eq!(out.scores.iter().find(|s| s.key == "r1|p").unwrap().gained, None);
    let shot = &out.shots[0];
    // Values arrive in display units and are not converted a second time.
    assert_eq!(shot.get(Measure::Carry), Some(221.5));
    assert_eq!(shot.get(Measure::ClubSpeed), None);
    assert_eq!(shot.club, "Driver");
    assert_eq!(shot.session, birdiebeat_core::Shot::session_id(r2.start, Some("Larkmoor Links")));

    let mut library = Library::default();
    assert_eq!(library.merge(out.shots.clone()).added, 2);
    library.merge_scores(out.scores.clone());
    assert_eq!(library.merge(out.shots).added, 0);

    // One request at a time, a pause between them, an honest name, and nothing off the list.
    let seen = mock.seen.lock().unwrap();
    let allowed = [
        "GET /Identity/Account/Login HTTP/1.1",
        "POST /Identity/Account/Login HTTP/1.1",
        "GET /analytics/rounds HTTP/1.1",
        "POST /analytics/rounds/LoadData HTTP/1.1",
        "POST /analytics/shots/LoadData HTTP/1.1",
    ];
    assert_eq!(seen.len(), 6);
    for r in seen.iter() {
        assert!(allowed.contains(&r.line.as_str()), "{}", r.line);
        assert!(r.headers.contains(concat!("user-agent: birdiebeat/", env!("CARGO_PKG_VERSION"))));
    }
    let shots: Vec<_> = seen.iter().filter(|r| r.line.contains("shots")).collect();
    assert!(shots[1].at - shots[0].at >= Duration::from_millis(40));
}

#[test]
fn a_round_without_shots_is_fetched_only_once() {
    let mock = mock(|r, _| match r.line.contains("/shots/") {
        true => (200, vec![], json!({ "PlayerShots": [], "PlayerShotMeasures": [] }).to_string()),
        false => portal(r),
    });
    let client = client(&mock, 0);
    let session = client.sign_in(EMAIL, PASSWORD).unwrap();
    let mut library = Library::default();
    for fetched in [3, 0] {
        let out = run(&client, &session, |r| r.is_stored(&library), |_| {}).unwrap();
        assert_eq!((out.fetched, out.stopped), (fetched, None));
        library.merge(out.shots);
        library.merge_scores(out.scores);
    }
}

#[test]
fn a_wrong_password_is_reported() {
    let mock = mock(|r, _| portal(r));
    assert_eq!(client(&mock, 0).sign_in(EMAIL, "nope"), Err(SyncError::WrongPassword));
    assert_eq!(mock.seen.lock().unwrap().len(), 2);
}

#[test]
fn a_second_factor_is_reported() {
    let mock = mock(|r, _| match r.line.starts_with("POST") {
        true => (302, vec![("Location", "/Identity/Account/LoginWith2fa".into())], String::new()),
        false => portal(r),
    });
    assert_eq!(client(&mock, 0).sign_in(EMAIL, PASSWORD), Err(SyncError::SecondFactor));
}

#[test]
fn a_refusal_stops_the_sync_and_keeps_what_arrived() {
    let mock = mock(|r, n| if n == 5 { (429, vec![("Retry-After", "1800".into())], String::new()) } else { portal(r) });
    let client = client(&mock, 0);
    let session = client.sign_in(EMAIL, PASSWORD).unwrap();
    let out = run(&client, &session, |_| false, |_| {}).unwrap();
    assert_eq!((out.fetched, out.stopped), (1, Some(SyncError::SlowDown(30))));
    // The third round is never asked for.
    assert_eq!(mock.seen.lock().unwrap().len(), 6);
}

#[test]
fn every_failure_has_its_own_message() {
    for (answer, want) in [
        ((403, vec![], String::new()), SyncError::Refused(403)),
        ((500, vec![], String::new()), SyncError::Unavailable),
        ((302, vec![("Location", "/Identity/Account/Login".to_string())], String::new()), SyncError::SignedOut),
        ((200, vec![], r#"{"status":"cacheUnavailable"}"#.to_string()), SyncError::Unavailable),
        ((200, vec![], "{}".to_string()), SyncError::Unexpected),
    ] {
        let mock = mock(move |r, _| if r.line.contains("LoadData") { answer.clone() } else { portal(r) });
        let client = client(&mock, 0);
        let session = client.sign_in(EMAIL, PASSWORD).unwrap();
        assert_eq!(run(&client, &session, |_| false, |_| {}).unwrap_err(), want);
    }
    let nobody = Client::at("http://127.0.0.1:9", Duration::ZERO);
    assert_eq!(nobody.sign_in(EMAIL, PASSWORD), Err(SyncError::Offline));
}

#[test]
fn the_stored_session_has_no_password() {
    std::env::set_var("BIRDIEBEAT_NO_KEYRING", "1");
    let mock = mock(|r, _| portal(r));
    let session = client(&mock, 0).sign_in(EMAIL, PASSWORD).unwrap();
    let dir = std::env::temp_dir().join(format!("birdiebeat-vault-{}", std::process::id()));
    save_session(&dir, &session).unwrap();
    let text = std::fs::read_to_string(dir.join("session.json")).unwrap();
    assert!(!text.contains("horse") && !text.contains("example.com"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(dir.join("session.json")).unwrap().permissions().mode() & 0o777, 0o600);
    }
    assert_eq!(load_session(&dir), Some(session));
    birdiebeat_sync::forget_session(&dir);
    assert_eq!(load_session(&dir), None);
    std::fs::remove_dir_all(&dir).unwrap();
}
