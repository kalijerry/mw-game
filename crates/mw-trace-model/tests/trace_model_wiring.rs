//! Cross-module integration tests for `mw-trace-model`.

use mw_optrace::chunks::{ChunkCapture, ChunkRecord, ChunkStage};
use mw_optrace::text::Header;
use mw_optrace::{
    Action, Capture as OpCapture, Event as OpEvent, Kind as OpKind, Outcome, Reject, ServerOp,
};
use mw_trace::{Capture, Kind, Record, SiteInfo, Thread};
use mw_trace_model::alerts::{
    evaluate, format_one_line, render_report, AlertCode, AlertInput, AlertTarget, Severity,
    DEFAULT_THRESHOLDS,
};
use mw_trace_model::ops::{reason, rows, Filter};
use mw_trace_model::states::{Mark, Part, Report, Track};
use mw_trace_model::{compare, FrameSpan, Timeline, Verdict, WAITS};
use std::collections::BTreeMap;

const MS: u64 = 1_000_000;

fn site(name: &str) -> SiteInfo {
    let (name, file, line) = (name.into(), String::new(), 0);
    SiteInfo { name, file, line }
}

fn thread(name: &str, records: Vec<Record>) -> Thread {
    let name = name.into();
    Thread { name, records }
}

fn rec(kind: Kind, site: u32, start_ms: u64, end_ms: u64, arg: u64) -> Record {
    let (start, end) = (start_ms * MS, end_ms * MS);
    Record {
        start,
        end,
        site,
        kind,
        arg,
    }
}

fn make_timeline(count: u64, work: u64, wait: u64) -> Timeline {
    let mut main = Vec::new();
    for i in 0..count {
        let b = i * 60;
        main.push(rec(Kind::Frame, 0, b, b + work + wait, i));
        main.push(rec(Kind::Zone, 1, b, b + work, 0));
        if wait > 0 {
            main.push(rec(Kind::Zone, 2, b + work, b + work + wait, 0));
        }
    }
    let meta = vec![("profile".into(), "steady".into())];
    let sites = vec![site("frame"), site("tick"), site(WAITS[0]), site("mem")];
    let threads = vec![
        thread("worker-0", vec![rec(Kind::Zone, 1, 0, 5, 0)]),
        thread("main", main),
    ];
    Timeline::new(Capture {
        meta,
        sites,
        threads,
    })
}

fn op_ev(kind: OpKind, op: u64, t_us: u64, outcome: Outcome) -> OpEvent {
    let mut ev = OpEvent::new(kind, op, Action::Place);
    (ev.t_us, ev.op, ev.outcome) = (t_us, op, outcome);
    ev
}

fn srv_op(op: u64, received_us: u64, outcome: Outcome, reject: Option<Reject>) -> ServerOp {
    let (started_us, ended_us, game_ms) = (received_us + 1_000, received_us + 5_000, op);
    let (action, cooldown_left_ms, own, target) = (Action::Place, None, None, None);
    ServerOp {
        op,
        received_us,
        started_us,
        ended_us,
        game_ms,
        action,
        outcome,
        cooldown_left_ms,
        own,
        target,
        reject,
    }
}

fn rej(rule: u16, actual: f64, limit: f64) -> Reject {
    let object = 9;
    Reject {
        rule,
        actual,
        limit,
        object,
    }
}

fn make_op_capture(total: u64, rejected: u64) -> OpCapture {
    let (mut events, mut server) = (Vec::new(), Vec::new());
    for i in 1..=total {
        let (base, bad) = (i * 100_000, i <= rejected);
        let out = if bad {
            Outcome::NotExecuted
        } else {
            Outcome::Applied
        };
        events.push(op_ev(OpKind::Sent, i, base, Outcome::None));
        events.push(op_ev(OpKind::Reply, i, base + 20_000, out));
        if bad {
            server.push(srv_op(i, base + 5_000, out, Some(rej(1, 7_500.0, 5_000.0))));
        }
    }
    let start_unix_ms = 0;
    OpCapture {
        start_unix_ms,
        events,
        server,
    }
}

#[test]
fn timeline_bounds_idle_dedup_and_series_filtering() {
    let sites = vec![site("frame"), site(WAITS[0]), site(WAITS[1]), site("mem")];
    let records = vec![
        rec(Kind::Frame, 0, 100, 160, 10),
        rec(Kind::Zone, 1, 110, 140, 0),
        rec(Kind::Zone, 2, 130, 150, 0),
        rec(Kind::Plot, 3, 5_000, 5_000, f64::NAN.to_bits()),
        rec(Kind::Plot, 3, 6_000, 6_000, f64::INFINITY.to_bits()),
        rec(Kind::Plot, 3, 2_000, 2_000, 12.0_f64.to_bits()),
        rec(Kind::Plot, 3, 1_000, 1_000, 10.0_f64.to_bits()),
    ];
    let tl = Timeline::new(Capture {
        meta: vec![],
        sites,
        threads: vec![thread("main", records)],
    });
    assert_eq!((tl.start, tl.end, tl.name(99)), (100 * MS, 160 * MS, "?"));
    assert_eq!((tl.frames[0].idle, tl.frames[0].busy_ms()), (40 * MS, 20.0));
    assert_eq!(tl.frames[0].ms(), 60.0);
    assert_eq!(tl.lanes[0].visible(200 * MS..300 * MS).count(), 0);
    let [s] = &tl.series[..] else { panic!("one") };
    assert_eq!(s.points, vec![(1_000 * MS, 10.0), (2_000 * MS, 12.0)]);
    assert_eq!((s.last(), s.change(), s.ends()), (12.0, 2.0, (10.0, 12.0)));
    assert_eq!((s.value_at(0), s.value_at(1_500 * MS)), (10.0, 10.0));
    assert_eq!(s.value_at(9_000 * MS), 12.0);
    assert!(s.biggest_rise().is_some());
}

#[test]
fn timeline_compare_groups_workers_and_detects_regression() {
    let (fast, slow) = (make_timeline(30, 10, 15), make_timeline(30, 25, 15));
    assert_eq!(fast.lanes[0].name, "main");
    let changes = compare(&fast, &slow);
    assert_eq!(changes[0].name, "整帧");
    let tick = changes.iter().find(|c| c.name == "tick").unwrap();
    assert_eq!(tick.verdict, Verdict::Slower);
    assert_eq!(changes.iter().filter(|c| c.lane == "worker").count(), 1);
    assert_eq!(fast.stats(0..10 * MS).first().unwrap().site, 1);
    assert_eq!(fast.blame(usize::MAX), []);
    let (number, start, end, idle) = (1, 0, 10 * MS, 20 * MS);
    assert_eq!(
        FrameSpan {
            number,
            start,
            end,
            idle
        }
        .busy_ms(),
        0.0
    );
}

#[test]
fn state_report_roundtrip_and_decode_errors() {
    let row = |k: &str, v: Vec<u8>| BTreeMap::from([(k.to_owned(), v)]);
    let a: Track = vec![
        (0, row("s\t1", vec![1, 2, 3])),
        (100, row("s\t1", vec![1, 9, 3])),
    ];
    let b: Track = vec![
        (0, row("s\t1", vec![1, 2, 3])),
        (100, row("s\t1", vec![1, 8, 3, 4])),
        (200, row("x", vec![7])),
    ];
    let part = Part::new(&a, &b);
    assert_eq!((part.times.clone(), part.moved()), (vec![0, 100], 1));
    let (at_ms, rows_at) = part.first().unwrap();
    assert_eq!(at_ms, 100);
    assert_eq!(rows_at[0].marks, [Mark::Still, Mark::Differs]);
    let f = rows_at[0].first.unwrap();
    assert_eq!((f.offset, f.sizes), (1, [Some(3), Some(4)]));
    let (world, runs, parts) = (
        "seed-42".into(),
        ["local".into(), "remote".into()],
        vec![part],
    );
    let decoded = Report::decode(&Report { world, runs, parts }.encode()).unwrap();
    assert_eq!(decoded.world, "seed-42");
    assert_eq!(decoded.parts[0].rows[0].name, "s 1");
    for bad in [
        "wrong-header\n",
        "mw-states 1\nrow\tx\t.\n",
        "mw-states 1\npart\t0\t10\nrow\tx\t.?\n",
        "mw-states 1\npart\t0\t10\nrow\tx\t.\n",
        "mw-states 1\npart\t0\t10\nrow\tx\t.X\t0\t1\t1\t0\n",
    ] {
        assert!(Report::decode(bad).is_err(), "expected error for {bad:?}");
    }
}

#[test]
fn ops_rows_preserve_server_reject_and_filter() {
    let all = rows(&make_op_capture(4, 2));
    assert_eq!(all.len(), 4);
    assert!(all[0].failed() && !all[2].failed());
    assert_eq!(all[0].reject().unwrap().rule, 1);
    assert_eq!(all[0].total_us(), 20_000);
    assert!(all[0].verdict().contains("7.50"));
    let f = Filter {
        action: Some(Action::Place),
        failed: true,
        min_ms: 20,
    };
    assert!(f.keeps(&all[0]) && !f.keeps(&all[2]) && !reason(&rej(255, 0.0, 0.0)).is_empty());
    let events = vec![op_ev(OpKind::Sent, 0, 10, Outcome::None)];
    let server = vec![srv_op(0, 1, Outcome::Applied, None)];
    let orphan = rows(&OpCapture {
        start_unix_ms: 0,
        events,
        server,
    });
    assert!(orphan[0].server.is_none() && orphan[0].measured_total_us().is_none());
}

#[test]
fn alerts_wire_all_inputs_coords_and_are_deterministic() {
    for code in AlertCode::ALL {
        assert_eq!(AlertCode::from_code(code.code()), Some(code));
    }
    for sev in [Severity::Warn, Severity::High, Severity::Critical] {
        assert_eq!(Severity::from_code(sev.code()), Some(sev));
    }
    assert!(AlertCode::from_code("nope").is_none() && Severity::from_code("nope").is_none());
    let pos = [i64::from(i32::MAX) + 7, 0, i64::from(i32::MIN) - 9];
    let link = AlertTarget::Chunk { pos }.link();
    assert_eq!(link, format!("chunk:({},0,{})", pos[0], pos[2]));
    let empty = evaluate(&AlertInput::default(), &DEFAULT_THRESHOLDS);
    assert!(empty.is_empty() && format_one_line(&empty).is_none());
    assert!(render_report(&empty, Header::default()).contains("alerts_ok"));
    let (stuck_us, stage, steps_us, reason) = (
        DEFAULT_THRESHOLDS.chunk_timeout_us + 10_000,
        ChunkStage::Generating,
        [None; 11],
        String::new(),
    );
    let chunk = ChunkRecord {
        pos,
        stage,
        stuck_us,
        total_us: stuck_us,
        steps_us,
        reason,
    };
    let chunks = ChunkCapture {
        center: pos,
        chunks: vec![chunk],
        ..ChunkCapture::default()
    };
    let input = AlertInput::default()
        .with_timeline(&make_timeline(35, 120, 0))
        .with_op_capture(&make_op_capture(12, 6))
        .with_chunks(chunks);
    let a1 = evaluate(&input, &DEFAULT_THRESHOLDS);
    assert_eq!(a1, evaluate(&input, &DEFAULT_THRESHOLDS));
    for c in [
        AlertCode::FrameDrop,
        AlertCode::HighRejectRate,
        AlertCode::ChunkTimeout,
    ] {
        assert!(a1.iter().any(|a| a.code == c));
    }
    assert!(a1.windows(2).all(|w| w[0].severity >= w[1].severity));
    assert!(format_one_line(&a1).unwrap().contains("另有"));
    assert!(render_report(&a1, Header::default()).contains(&link));
}
