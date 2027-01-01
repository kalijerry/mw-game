//! Integration tests for `mw-stack` text formats, bounds checks, and determinism.

use mw_stack::{Capture, Frame, Module, ModuleTable, Profile, Sample, MAX_FRAMES, SECTION};

fn frame(module: Option<usize>, offset: u64) -> Frame {
    Frame { module, offset }
}

fn module(name: &str, id: Option<&str>) -> Module {
    Module {
        name: name.into(),
        id: id.map(Into::into),
    }
}

fn sample_profile() -> Profile {
    Profile {
        build: "build-abc123".into(),
        os: "linux".into(),
        hz: 250,
        duration_ms: 4_500,
        threads: vec!["main thread".into(), "worker 1".into()],
        modules: vec![
            module("engine core", Some("elf:01020304")),
            module("libmath.so", None),
        ],
        samples: vec![
            Sample {
                thread: 0,
                count: 5,
                frames: vec![
                    frame(Some(0), 0),
                    frame(Some(1), 0x1a2b_3c4d_5e6f),
                    frame(None, u64::MAX),
                ],
            },
            Sample {
                thread: 1,
                count: 0,
                frames: Vec::new(),
            },
            Sample {
                thread: 1,
                count: 12,
                frames: vec![frame(Some(1), 0x7f)],
            },
        ],
    }
}

#[test]
fn profile_round_trips_and_is_deterministic() {
    let profile = sample_profile();
    assert_eq!(profile.total(), 17);

    let first = profile.encode();
    assert_eq!(first, profile.encode());
    assert!(first.starts_with("mwprof/1\n"));

    let parsed = Profile::parse(&first).expect("valid profile must parse");
    assert_eq!(parsed, profile);
    assert_eq!(parsed.total(), 17);
    assert_eq!(parsed.encode(), first);

    let empty = Profile::default();
    assert_eq!(empty.total(), 0);
    assert_eq!(Profile::parse(&empty.encode()), Some(empty));
}

#[test]
fn profile_encode_sanitizes_newlines_without_injecting_records() {
    let profile = Profile {
        build: "b1\nstack 0 999 -:1\r\nextra".into(),
        os: "os\nline".into(),
        hz: 100,
        duration_ms: 200,
        threads: vec!["t0\nthread fake".into()],
        modules: vec![module("mod\r\nname", Some("elf:ff"))],
        samples: Vec::new(),
    };

    let parsed = Profile::parse(&profile.encode()).expect("sanitized profile must parse");
    assert_eq!(parsed.build, "b1 stack 0 999 -:1  extra");
    assert_eq!(parsed.os, "os line");
    assert_eq!(parsed.threads, vec!["t0 thread fake"]);
    assert_eq!(parsed.modules[0].name, "mod  name");
    assert!(parsed.samples.is_empty());
    assert_eq!(parsed.total(), 0);
}

#[test]
fn profile_parse_rejects_bad_headers_and_skips_unknown_lines() {
    for invalid in ["", "\nmwprof/1\n", "mwprof/2\n", "mwprof/1 \n", "garbage"] {
        assert_eq!(Profile::parse(invalid), None);
    }

    let text = [
        "mwprof/1",
        "unknown value",
        "barekey",
        "",
        "hz not_a_number",
        "duration_ms -5",
        "thread main",
        "module -",
        "stack 0 4 -:10",
    ]
    .join("\n");

    let parsed = Profile::parse(&text).expect("valid header with noisy lines must parse");
    assert_eq!(parsed.hz, 0);
    assert_eq!(parsed.duration_ms, 0);
    assert_eq!(parsed.threads, vec!["main"]);
    assert_eq!(parsed.modules, vec![module("", None)]);
    assert_eq!(
        parsed.samples,
        vec![Sample {
            thread: 0,
            count: 4,
            frames: vec![frame(None, 0x10)],
        }]
    );
}

#[test]
fn profile_parse_enforces_bounds_and_skips_malformed_tokens() {
    let text = [
        "mwprof/1",
        "thread main",
        "module elf:aa core.bin",
        "stack 1 10 0:1",
        "stack bad 10 0:1",
        "stack 0 bad 0:1",
        "stack 0",
        "stack 0 7 0:20 99:30 badcolon 0:zzzz -:40",
    ]
    .join("\n");

    let parsed = Profile::parse(&text).expect("profile must parse");
    assert_eq!(parsed.total(), 7);
    assert_eq!(
        parsed.samples,
        vec![Sample {
            thread: 0,
            count: 7,
            frames: vec![frame(Some(0), 0x20), frame(None, 0x30), frame(None, 0x40)],
        }]
    );
}

#[test]
fn capture_section_round_trips_and_is_deterministic() {
    let capture = Capture {
        modules: vec![
            module("game main", Some("elf:1234abcd")),
            module("helper.so", None),
        ],
        frames: vec![
            frame(Some(0), 0xdead_beef_cafe_babe),
            frame(Some(1), 0),
            frame(None, u64::MAX),
        ],
    };

    let section = capture.section();
    assert_eq!(section, capture.section());
    assert!(section.starts_with(SECTION));

    let parsed = Capture::parse(&section).expect("valid section must parse");
    assert_eq!(parsed, capture);
    assert_eq!(parsed.section(), section);

    let empty = Capture::default();
    assert_eq!(Capture::parse(&empty.section()), Some(empty));
}

#[test]
fn capture_parse_selects_last_exact_header_and_stops_at_delimiter() {
    assert_eq!(Capture::parse("no stack section here"), None);
    assert_eq!(Capture::parse(&format!("prefix {SECTION}\n")), None);
    assert_eq!(Capture::parse(&format!("{SECTION} extra\n")), None);

    let first = Capture {
        modules: vec![module("old.bin", None)],
        frames: vec![frame(Some(0), 0x1)],
    };
    let last = Capture {
        modules: vec![module("new.bin", Some("elf:0a0b"))],
        frames: vec![frame(Some(0), 0x22)],
    };

    let report = format!(
        "log mentions {SECTION} inline\n{}--- Middle ---\n{}--- Recent Logs ---\nframe 0 0x999\n",
        first.section(),
        last.section(),
    );
    assert_eq!(Capture::parse(&report), Some(last));
}

#[test]
fn capture_parse_sanitizes_names_and_validates_indices_and_frames() {
    let dirty = Capture {
        modules: vec![module("bin\r\nframe 0 0x1", Some("elf:01"))],
        frames: Vec::new(),
    };
    let parsed_dirty = Capture::parse(&dirty.section()).expect("sanitized section must parse");
    assert_eq!(parsed_dirty.modules[0].name, "bin  frame 0 0x1");
    assert!(parsed_dirty.frames.is_empty());

    let raw = [
        SECTION,
        "unknown line",
        "module 1 - skipped_out_of_order.bin",
        "module 0 -",
        "module 0 elf:dup duplicate_index.bin",
        "frame 0 1234",
        "frame 0 0xzz",
        "frame nospace",
        "frame 0 0x10",
        "frame 5 0x20",
        "frame - 0x30",
    ]
    .join("\n");

    let parsed = Capture::parse(&raw).expect("section with noisy lines must parse");
    assert_eq!(parsed.modules, vec![module("", None)]);
    assert_eq!(
        parsed.frames,
        vec![frame(Some(0), 0x10), frame(None, 0x20), frame(None, 0x30)]
    );
}

#[test]
fn public_constants_and_empty_module_table() {
    assert_eq!(MAX_FRAMES, 96);
    assert_eq!(SECTION, "--- Stack Addresses ---");
    assert!(ModuleTable::default().into_modules().is_empty());
}
