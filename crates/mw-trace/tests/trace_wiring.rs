//! Integration tests for `mw-trace` public API, wire codec, and recording contract.

use mw_trace::{
    capture, frame, plot, recording, restart_frame, set_recording, zone, Capture, DecodeError,
    Flight, Kind, Record, Site, SiteInfo, Span, Thread, Track,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

const MAGIC: &[u8; 8] = b"MWTRACE\0";
const VERSION: u64 = 1;

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn put_text(out: &mut Vec<u8>, s: &str) {
    put_varint(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

fn zigzag(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}

fn sample_capture() -> Capture {
    let rec = |start, end, site, kind, arg| Record {
        start,
        end,
        site,
        kind,
        arg,
    };
    let site = |name: &str, file: &str, line| SiteInfo {
        name: name.into(),
        file: file.into(),
        line,
    };
    Capture {
        meta: vec![
            ("profile".into(), "wiring".into()),
            ("label".into(), "采样".into()),
            (String::new(), String::new()),
        ],
        sites: vec![
            site("step_a", "src/main.rs", 1),
            site("虚拟轨道", "", 0),
            site("boundary", "src/lib.rs", u32::MAX),
        ],
        threads: vec![
            Thread {
                name: "main".into(),
                records: vec![
                    rec(0, 0, 0, Kind::Zone, 42),
                    rec(100, 250, 1, Kind::Plot, (-0.0f64).to_bits()),
                    // Virtual tracks may backfill records with an earlier end timestamp.
                    rec(10, 20, 1, Kind::Plot, f64::INFINITY.to_bits()),
                    rec(u64::MAX - 5, u64::MAX, 2, Kind::Frame, u64::MAX),
                ],
            },
            Thread {
                name: "empty".into(),
                records: Vec::new(),
            },
        ],
    }
}

fn header_with_one_site() -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    put_varint(&mut bytes, VERSION);
    put_varint(&mut bytes, 0); // meta count
    put_varint(&mut bytes, 1); // site count
    put_text(&mut bytes, "s");
    put_text(&mut bytes, "");
    put_varint(&mut bytes, 0);
    put_varint(&mut bytes, 1); // thread count
    put_text(&mut bytes, "t");
    put_varint(&mut bytes, 1); // record count
    bytes
}

#[test]
fn default_capture_round_trips_deterministically() {
    let empty = Capture::default();
    let a = empty.encode();
    let b = empty.encode();
    assert_eq!(a, b);
    assert_eq!(Capture::decode(&a), Ok(empty));
}

#[test]
fn capture_codec_preserves_kinds_utf8_and_boundaries() {
    let cap = sample_capture();
    let first = cap.encode();
    let second = cap.encode();
    assert_eq!(first, second, "encoding must be deterministic");
    assert_eq!(Capture::decode(&first), Ok(cap));
}

#[test]
fn decode_rejects_bad_magic_versions_truncation_and_trailing_bytes() {
    assert_eq!(Capture::decode(b""), Err(DecodeError::NotACapture));
    assert_eq!(Capture::decode(b"MWTRACE"), Err(DecodeError::NotACapture));
    assert_eq!(
        Capture::decode(b"NOTTRACE\x01"),
        Err(DecodeError::NotACapture)
    );

    let valid = sample_capture().encode();
    for bad_ver in [0u64, 2, 99] {
        let mut bytes = MAGIC.to_vec();
        put_varint(&mut bytes, bad_ver);
        assert_eq!(Capture::decode(&bytes), Err(DecodeError::Version(bad_ver)));
    }

    let mut trailing = valid.clone();
    trailing.push(0);
    assert_eq!(Capture::decode(&trailing), Err(DecodeError::Corrupt));

    for len in 0..valid.len() {
        assert!(
            Capture::decode(&valid[..len]).is_err(),
            "truncating to {len} bytes must fail"
        );
    }

    for err in [
        DecodeError::NotACapture,
        DecodeError::Version(2),
        DecodeError::Corrupt,
    ] {
        assert!(!err.to_string().is_empty());
    }
}

#[test]
fn decode_rejects_invalid_records_utf8_and_huge_counts() {
    // Out-of-range site index (1 >= sites.len()).
    let mut bad_site = header_with_one_site();
    put_varint(&mut bad_site, (1u64 << 2) | Kind::Zone as u64);
    put_varint(&mut bad_site, zigzag(10));
    put_varint(&mut bad_site, 5);
    put_varint(&mut bad_site, 0);
    assert_eq!(Capture::decode(&bad_site), Err(DecodeError::Corrupt));

    // Invalid kind tag (0 is not a Kind).
    let mut bad_kind = header_with_one_site();
    put_varint(&mut bad_kind, 0);
    put_varint(&mut bad_kind, zigzag(10));
    put_varint(&mut bad_kind, 5);
    put_varint(&mut bad_kind, 0);
    assert_eq!(Capture::decode(&bad_kind), Err(DecodeError::Corrupt));

    // Duration greater than end causes checked_sub underflow.
    let mut bad_dur = header_with_one_site();
    put_varint(&mut bad_dur, Kind::Zone as u64);
    put_varint(&mut bad_dur, zigzag(5));
    put_varint(&mut bad_dur, 6);
    put_varint(&mut bad_dur, 0);
    assert_eq!(Capture::decode(&bad_dur), Err(DecodeError::Corrupt));

    // Invalid UTF-8 in meta key.
    let mut bad_utf8 = MAGIC.to_vec();
    put_varint(&mut bad_utf8, VERSION);
    put_varint(&mut bad_utf8, 1);
    put_varint(&mut bad_utf8, 1);
    bad_utf8.push(0xff);
    put_text(&mut bad_utf8, "v");
    assert_eq!(Capture::decode(&bad_utf8), Err(DecodeError::Corrupt));

    // Huge count refused before allocation.
    let mut huge = MAGIC.to_vec();
    put_varint(&mut huge, VERSION);
    put_varint(&mut huge, u64::from(u32::MAX));
    assert_eq!(Capture::decode(&huge), Err(DecodeError::Corrupt));

    // Overflowing varint (10th byte > 1).
    let mut overflow = MAGIC.to_vec();
    put_varint(&mut overflow, VERSION);
    overflow.extend_from_slice(&[0x80; 9]);
    overflow.push(0x02);
    assert_eq!(Capture::decode(&overflow), Err(DecodeError::Corrupt));
}

#[test]
fn site_named_deduplicates_identical_names() {
    let a = Site::named("wiring_shared_site");
    let b = Site::named("wiring_shared_site");
    let c = Site::named("wiring_other_site");
    assert!(std::ptr::eq(a, b));
    assert!(!std::ptr::eq(a, c));
}

#[test]
fn recorder_respects_available_flag_and_lazy_span_arg() {
    static STATIC_SITE: Site = Site::new("wiring_static", file!(), line!());
    static PLOT_SITE: Site = Site::new("wiring_plot", file!(), line!());
    static TRACK_SITE: Site = Site::new("wiring_track", file!(), line!());

    // While off, Span::enter must not evaluate the arg closure and Flight ignores frames.
    set_recording(false);
    assert!(!recording());
    let mut flight = Flight::new(
        PathBuf::from("nonexistent-mw-trace-wiring-dir"),
        16,
        0,
        vec![("mode".into(), "wiring".into())],
    );
    flight.frame(None);
    for _ in 0..40 {
        flight.frame(Some(100_000_000));
    }

    let evaluated = AtomicBool::new(false);
    {
        let _span = Span::enter(&STATIC_SITE, || {
            evaluated.store(true, Ordering::Relaxed);
            99
        });
        let _named = Span::named("wiring_named_span");
        zone!("wiring_zone_off");
        plot(&PLOT_SITE, 3.25);
        restart_frame();
        assert_eq!(frame(), None);
    }
    assert!(!evaluated.load(Ordering::Relaxed));

    set_recording(true);
    assert_eq!(recording(), mw_trace::AVAILABLE);

    let mut track = Track::new("wiring_gpu");
    if !mw_trace::AVAILABLE {
        let called_when_unavailable = AtomicBool::new(false);
        {
            let _span = Span::enter(&STATIC_SITE, || {
                called_when_unavailable.store(true, Ordering::Relaxed);
                1
            });
            zone!("wiring_zone_unavailable", 7);
            plot(&PLOT_SITE, 1.5);
            track.push(&TRACK_SITE, 10, 20);
            assert_eq!(frame(), None);
        }
        assert!(!called_when_unavailable.load(Ordering::Relaxed));
        assert!(capture().threads.is_empty());
        assert!(capture().sites.is_empty());
    } else {
        assert_eq!(frame(), None);
        restart_frame();
        {
            zone!("wiring_zone_on", 7);
            plot(&PLOT_SITE, 1.5);
            let _named = Span::named("wiring_named_on");
        }
        track.push(&TRACK_SITE, 200, 100);
        assert!(frame().is_some());

        let decoded = Capture::decode(&capture().encode()).expect("capture must decode");
        assert!(!decoded.sites.is_empty());
        for thread in &decoded.threads {
            for rec in &thread.records {
                assert!((rec.site as usize) < decoded.sites.len());
                assert!(rec.start <= rec.end);
            }
        }
        let gpu = decoded
            .threads
            .iter()
            .find(|t| t.name == "wiring_gpu")
            .expect("track lane must exist");
        assert_eq!((gpu.records[0].start, gpu.records[0].end), (200, 200));
        set_recording(false);
        assert!(!recording());
    }
}
