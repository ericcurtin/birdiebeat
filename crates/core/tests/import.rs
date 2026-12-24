// SPDX-License-Identifier: Apache-2.0
use birdiebeat_core::{
    import::{parse_csv, ImportError},
    sample, Analysis, Library, Measure,
};
use chrono::{NaiveDate, Timelike};

const HEAD: &str = "\u{feff}Shot Key,Course Name,Round Date,Shot Time,Hole,Shot Number,Global Shot Number,Club Name,Club Speed (mph),Carry Dist (yd),Total Dist (yd),Offline (yd),Face to Path,Mystery Column";

fn file(rows: &[&str]) -> Vec<u8> {
    format!("{HEAD}\r\n{}", rows.join("\r\n")).into_bytes()
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 6, 18).unwrap()
}

#[test]
fn reads_the_portal_layout() {
    let parsed = parse_csv(&file(&[
        r#"k1,"Larkmoor, North ""Old"" Links","Wednesday, 05 Mar 2025 (18:32)","'=""18:40:05.123""",3,2,14,I7,81.2,149.8,155.1,4.2 L,1.4 R,9"#,
        r#"k2,,"Thursday, 06 Mar 2025 (07:00)","'=""07:01:00.000""",,,15,'=Evil,0,0.0,0.0,0.0,0.0,"#,
    ]))
    .unwrap();
    assert_eq!(parsed.skipped, 0);
    assert_eq!(parsed.unknown_columns, ["Mystery Column"]);
    let s = &parsed.shots[0];
    assert_eq!(s.course.as_deref(), Some("Larkmoor, North \"Old\" Links"));
    assert_eq!((s.hole, s.hole_shot, s.number), (Some(3), Some(2), Some(14)));
    assert_eq!(s.club, "7 Iron");
    assert_eq!((s.at.hour(), s.at.minute(), s.at.second()), (18, 40, 5));
    assert_eq!(s.get(Measure::Offline), Some(-4.2));
    assert_eq!(s.get(Measure::FaceToPath), Some(1.4));
    // Practice: no course, no hole, and zero means not measured.
    let p = &parsed.shots[1];
    assert_eq!((p.course.as_ref(), p.hole), (None, None));
    assert_eq!(p.club, "=Evil");
    assert_eq!(p.get(Measure::ClubSpeed), None);
    assert_eq!(p.get(Measure::Carry), None);
    assert_eq!(p.get(Measure::Offline), Some(0.0));
}

#[test]
fn converts_metric_columns_and_tolerates_missing_ones() {
    let text = "Club Name,Round Date,Shot Key,Carry Dist (m),Ball Speed (kph)\nDR,2025-03-05 18:32,a,200,240\n";
    let shot = &parse_csv(text.as_bytes()).unwrap().shots[0];
    assert!((shot.get(Measure::Carry).unwrap() - 218.72).abs() < 0.01);
    assert!((shot.get(Measure::BallSpeed).unwrap() - 149.13).abs() < 0.01);
}

#[test]
fn reads_a_file_resaved_with_semicolons() {
    let text = "Shot Key;Round Date;Club Name;Carry Dist (yd);Offline (yd)\na;Mittwoch, 05. März 2025 (18:32);DR;210,5;3,5 L\n";
    let shot = &parse_csv(text.as_bytes()).unwrap().shots[0];
    assert_eq!(shot.get(Measure::Carry), Some(210.5));
    assert_eq!(shot.get(Measure::Offline), Some(-3.5));
}

#[test]
fn explains_bad_files() {
    assert_eq!(parse_csv(b""), Err(ImportError::Empty));
    assert_eq!(parse_csv(b"PK\x03\x04\0\0"), Err(ImportError::NotText));
    assert_eq!(parse_csv(b"a,b\n1,2\n"), Err(ImportError::MissingColumn("Shot Key")));
    assert_eq!(parse_csv(HEAD.as_bytes()), Err(ImportError::NoShots));
    assert_eq!(parse_csv(&file(&["k,,soon,,,,,DR,1,1,1,1,1,1"])), Err(ImportError::AllRowsBad(1)));
    let mixed =
        parse_csv(&file(&["k,,soon,,,,,DR,1,1,1,1,1,1", "ok,,2025-03-05 18:32,,,,,DR,100,210,220,1,1,1"])).unwrap();
    assert_eq!((mixed.shots.len(), mixed.skipped), (1, 1));
}

#[test]
fn importing_twice_adds_nothing() {
    let bytes = sample::to_csv(&sample::library(today())).into_bytes();
    let mut library = Library::default();
    let first = library.merge(parse_csv(&bytes).unwrap().shots);
    let once = library.clone();
    let second = library.merge(parse_csv(&bytes).unwrap().shots);
    assert!(first.added > 1000);
    assert_eq!((second.added, second.already_had), (0, first.added));
    assert_eq!(library, once);
}

#[test]
fn an_exported_file_reads_back_the_same() {
    let library = sample::library(today());
    let mut back = Library::default();
    back.merge(parse_csv(sample::to_csv(&library).as_bytes()).unwrap().shots);
    assert_eq!(back.shots.len(), library.shots.len());
    let (a, b) = (Analysis::new(&library), Analysis::new(&back));
    assert_eq!(a.days, b.days);
    assert_eq!(a.flags, b.flags);
}

#[test]
fn a_repeated_last_wedge_row_is_left_out() {
    let row = |key: &str, time: &str, hole: u8, n: u8, club: &str, carry: &str, total: &str| {
        format!("{key},Cedar Hollow,2025-03-05 18:32,{time},{hole},{n},,{club},0,{carry},{total},0,0,")
    };
    let rows = [
        row("a", "18:33:00", 1, 1, "DR", "210", "228.4"),
        row("b", "18:34:00", 1, 2, "I9", "120", "124.0"),
        row("c", "18:35:00", 1, 3, "LW", "0", "124.0"),
        // A genuine wedge with its own numbers stays.
        row("d", "18:37:00", 2, 1, "I7", "148", "152.0"),
        row("e", "18:38:00", 2, 2, "LW", "61", "63.0"),
    ];
    let mut library = Library::default();
    library.merge(parse_csv(&file(&rows.iter().map(String::as_str).collect::<Vec<_>>())).unwrap().shots);
    let a = Analysis::new(&library);
    let flagged: Vec<&str> =
        library.shots.iter().zip(&a.flags).filter(|(_, f)| f.duplicate).map(|(s, _)| s.key.as_str()).collect();
    assert_eq!(flagged, ["c"]);
    assert_eq!(a.total().swings, 4);
    let wedge = a.club("Lob Wedge").unwrap();
    assert_eq!((wedge.swings, wedge.carry.unwrap().mid), (1, 61.0));
}
