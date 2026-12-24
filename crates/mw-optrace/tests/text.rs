//! `mw-diag/1` 文本：样例输出、截断和脱敏。

use mw_optrace::text::*;
use mw_optrace::*;

fn header() -> Header {
    Header {
        build: "abc123".into(),
        os: "linux".into(),
        remote: true,
        ..Header::default()
    }
}

#[test]
fn the_sample_capture_reads_as_a_refused_attack() {
    let capture = decode(include_bytes!("../samples/v1.mwop")).unwrap();
    let text = report(&capture, header(), &Query::default())
        .render(&Limits::default(), &Redactor::default());
    let expected = include_str!("../samples/v1.txt");
    if std::env::var_os("MW_WRITE_SAMPLE").is_some() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/samples/v1.txt");
        std::fs::write(path, &text).unwrap();
    }
    assert_eq!(text, expected);
    let query = Query {
        filters: vec![("cmd".into(), "place".into())],
        ..Query::default()
    };
    let only = report(&capture, header(), &query).render(&Limits::default(), &Redactor::default());
    assert!(
        only.contains("cmd=place") && !only.contains("cmd=attack"),
        "{only}"
    );
}

#[test]
fn a_long_report_keeps_the_failures_and_says_what_it_dropped() {
    let mut out = Report::new(header());
    out.summary(Line::new("stat").field("ops", 501));
    for i in 0..500 {
        out.push("ops", Line::new("op").field("pred", i));
    }
    out.push("ops", Line::new("op").field("pred", "bad").important());
    let limits = Limits::default();
    let text = out.render(&limits, &Redactor::default());
    assert!(text.lines().count() <= limits.lines && text.len() <= limits.bytes);
    assert!(text.contains("op pred=bad"));
    assert!(text
        .lines()
        .last()
        .unwrap()
        .starts_with("truncated shown=196 total=502 next="));
    let small = Limits {
        bytes: 600,
        ..limits
    };
    let text = out.render(&small, &Redactor::default());
    assert!(text.len() <= 600 && text.contains("op pred=bad"), "{text}");
}

#[test]
fn names_addresses_homes_and_secrets_are_hidden() {
    let redactor = Redactor {
        players: vec!["Alice".into(), "Bo".into()],
        homes: vec!["/home/someone".into()],
    };
    let token = "0123456789abcdef".repeat(2);
    let value = format!(
        "Bo hit Alice at 10.0.0.2:7777, [fe80::1]:80 play.example.org:25 /home/someone/save {token}"
    );
    assert_eq!(
        redactor.apply(&value),
        "p2 hit p1 at <addr>, <addr> <addr> <HOME>/save <secret>"
    );
    for plain in ["ev:88", "12.431s", "v1.2.3", "Boat", "(1.00,2.00,3.00)"] {
        assert_eq!(redactor.apply(plain), plain);
    }
    assert_eq!(utc(1_798_066_800_123), "2026-12-23T23:00:00.123Z");
}
