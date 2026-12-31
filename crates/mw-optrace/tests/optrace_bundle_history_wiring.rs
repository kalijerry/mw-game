//! `mw-optrace` 的 `bundle`、`history`、`chunks`、`timeline` 与 `summary` 接线集成测试。

use mw_optrace::bundle::{self, LogSample, MsgDir, MsgHeader, SnapshotBundle};
use mw_optrace::chunks::{
    self, ChunkCapture, ChunkRecord, ChunkStage, MAX_REASON_BYTES, MAX_RECORDS, STALL_THRESHOLD_US,
};
use mw_optrace::history::{
    self, ChangeCause, ChangeRing, DropInspect, HistoryTarget, InspectSnapshot, MobInspect,
    MAX_DETAIL_BYTES, MAX_EXTRA_FIELDS, MAX_HISTORY_PER_SNAPSHOT,
};
use mw_optrace::text::{Header, Limits, Redactor};
use mw_optrace::{
    clock_offset, encode, report, round_trip, summarize, Action, ClockSample, Event, Kind, Outcome,
    Query, Reject,
};

const FAR_BLOCK: [i64; 3] = [-9_000_000_123, 3_000_000_456, 8_500_000_789];
const FAR_CHUNK: [i64; 3] = [-5_000_000_001, 42, 6_000_000_009];
const FAR_POS_MM: [i64; 3] = [-9_000_000_123_000, 128_000, 8_500_000_789_000];
const BASE_MS: u64 = 1_798_066_800_000;

fn ev(ev: u64, t_us: u64, kind: Kind, trace: u64, action: Action, op: u64) -> Event {
    let mut e = Event::new(kind, trace, action);
    (e.ev, e.t_us, e.op) = (ev, t_us, op);
    e
}

fn reply(id: u64, t: u64, tr: u64, act: Action, op: u64, out: Outcome, rej: Option<u16>) -> Event {
    let mut e = ev(id, t, Kind::Reply, tr, act, op);
    e.outcome = out;
    e.reject = rej.map(|rule| Reject {
        rule,
        actual: 4_800.0,
        limit: 4_000.0,
        object: 7,
    });
    e
}

fn sample_events() -> Vec<Event> {
    let mut e4 = ev(4, 90_000, Kind::Queued, 20, Action::Place, 0);
    e4.outcome = Outcome::Superseded;
    vec![
        ev(1, 10_000, Kind::Press, 10, Action::Attack, 1),
        ev(2, 15_000, Kind::Sent, 10, Action::Attack, 1),
        reply(
            3,
            55_000,
            10,
            Action::Attack,
            1,
            Outcome::NotExecuted,
            Some(1),
        ),
        e4,
        ev(5, 120_000, Kind::Sent, 30, Action::Break, 2),
        ev(6, 140_000, Kind::Sent, 30, Action::Break, 2),
        ev(7, 160_000, Kind::Query, 30, Action::Break, 2),
        reply(8, 320_000, 30, Action::Break, 2, Outcome::Applied, None),
        ev(9, 400_000, Kind::Sent, 40, Action::Use, 3),
        reply(
            10,
            480_000,
            40,
            Action::Use,
            3,
            Outcome::NotExecuted,
            Some(250),
        ),
    ]
}

fn sample_chunk_capture() -> ChunkCapture {
    let mut failed = ChunkRecord::new(FAR_CHUNK, ChunkStage::Failed);
    failed.stuck_us = STALL_THRESHOLD_US + 500_000;
    failed.total_us = failed.stuck_us;
    failed.steps_us[ChunkStage::Requested.index()] = Some(100_000);
    failed.steps_us[ChunkStage::Failed.index()] = Some(failed.stuck_us);
    failed.reason = "io_fail token=secret_chunk_tok".into();
    let mut cap = ChunkCapture::default();
    (cap.center, cap.layer_y, cap.radius_h, cap.radius_v) = (FAR_CHUNK, FAR_CHUNK[1], 6, 2);
    (cap.start_unix_ms, cap.span_us) = (BASE_MS, 3_000_000);
    (cap.traffic.asked, cap.traffic.received, cap.traffic.failed) = (4, 3, 1);
    cap.chunks.push(failed);
    cap
}

fn sample_history_snapshot() -> InspectSnapshot {
    let target = HistoryTarget::Block(FAR_BLOCK);
    let mut ring = ChangeRing::new(8);
    let (pos, kind) = (
        [FAR_BLOCK[0] - 1, FAR_BLOCK[1], FAR_BLOCK[2]],
        "output".into(),
    );
    ring.push(1_000, target, ChangeCause::Machine { pos, kind }, "gear x2");
    let pc = ChangeCause::Player { player: 3, op: 99 };
    ring.push(2_000, target, pc, "place".repeat(40));
    let mut snap = InspectSnapshot::new(target, 2_500);
    snap.state_lines.push(("chunk_rev".into(), "17".into()));
    let mut mob = MobInspect::default();
    (mob.id, mob.kind, mob.pos_mm) = (55, "base:mob_scout".into(), FAR_POS_MM);
    (mob.hp, mob.max_hp) = (Some(12), Some(20));
    let mut drop_item = DropInspect::default();
    (drop_item.id, drop_item.item, drop_item.count) = (88, 14, 5);
    (drop_item.item_name, drop_item.pos_mm) = ("base:iron_ingot".into(), FAR_POS_MM);
    (drop_item.age_ms, drop_item.pickup_delay_ms) = (900, 100);
    (snap.mob, snap.drop, snap.history) = (Some(mob), Some(drop_item), ring.for_target(target, 8));
    snap
}

#[test]
fn summary_and_timeline_preserve_order_retries_and_superseded_findings() {
    let events = sample_events();
    let ops = summarize(&events);
    let traces: Vec<u64> = ops.iter().map(|o| o.trace).collect();
    assert_eq!(traces, vec![10, 20, 30, 40]);
    assert_eq!(ops[2].retries, 2, "重复 Sent 与 Query 应累计重试次数");
    assert_eq!(round_trip(&ops), Some(80_000));

    let cap = mw_optrace::decode(&encode(BASE_MS, &events)).expect("decode ops");
    let full = report(&cap, Header::default(), &Query::default())
        .render(&Limits::default(), &Redactor::default());
    for n in [
        "code=place_never_sent",
        "rule=replaced_while_waiting",
        "rule=unknown",
    ] {
        assert!(full.contains(n), "missing {n}");
    }
    let mut narrow = Query::default();
    (narrow.from_us, narrow.to_us) = (Some(500_000), Some(600_000));
    let empty_text =
        report(&cap, Header::default(), &narrow).render(&Limits::default(), &Redactor::default());
    assert!(empty_text.contains("no operations recorded in range"));

    let s1 = ev(1, 100, Kind::Sent, 1, Action::Use, 1);
    let mut r_zero = ev(2, 200, Kind::Reply, 1, Action::Use, 1);
    r_zero.server_us = 0;
    let mut r_other = ev(3, 200, Kind::Reply, 2, Action::Use, 1);
    r_other.server_us = 500;
    assert_eq!(ClockSample::of(&s1, &r_zero), None);
    assert_eq!(ClockSample::of(&s1, &r_other), None);
    let cs = |sent_us, server_us, reply_us| ClockSample {
        sent_us,
        server_us,
        reply_us,
    };
    assert_eq!(
        clock_offset(&[cs(200, 900, 100), cs(100, 1_150, 200)]),
        Some(1_000)
    );
}

#[test]
fn bundle_report_composes_ops_chunks_history_and_corrupt_sections() {
    let redactor = Redactor {
        players: vec!["player_private".into()],
        homes: Vec::new(),
    };
    let ops_bytes = encode(BASE_MS, &sample_events());
    let chunks_bytes = chunks::encode(&sample_chunk_capture());
    assert_eq!(chunks_bytes, chunks::encode(&sample_chunk_capture()));

    let mut b = SnapshotBundle::default();
    (b.ops_bytes, b.chunks_bytes) = (ops_bytes, chunks_bytes);
    (b.meta.build, b.meta.os, b.meta.arch) = ("0.3.0-test".into(), "linux".into(), "x86_64".into());
    (b.meta.remote, b.meta.start_unix_ms, b.meta.span_us) = (true, BASE_MS, 3_000_000);
    b.settings = vec![
        ("fov".into(), "80".into()),
        ("session_token".into(), "secret_tok".into()),
    ];
    let (t_us, dir, kind, bytes, ok) = (50_000, MsgDir::Rx, "chunks".into(), 512, false);
    b.messages.push(MsgHeader {
        t_us,
        dir,
        kind,
        bytes,
        ok,
    });
    let (level, target, message) = (
        "error".into(),
        "mw_net".into(),
        "player_private timeout".into(),
    );
    b.logs.push(LogSample {
        t_us: 60_000,
        level,
        target,
        message,
    });
    (b.save_slice, b.mem_dump) = (Some(vec![7, 8, 9]), Some(vec![1, 2]));
    let decoded = bundle::decode(&bundle::encode(&b)).expect("bundle roundtrip");
    let query = Query {
        filters: vec![("result".into(), "refused".into())],
        ..Default::default()
    };
    let mut rep = bundle::report(&decoded, Header::default(), &query, &redactor);
    let snap = sample_history_snapshot();
    let snap_back = history::decode_snapshot(&history::encode_snapshot(&snap)).expect("snap rt");
    assert_eq!(snap_back, snap);
    assert!(snap_back.history[0].detail.len() <= MAX_DETAIL_BYTES);
    history::append_sections(&snap_back, &[], &mut rep);
    let text = rep.render(&Limits::default(), &redactor);
    for s in [
        "== ops ==",
        "== chunks ==",
        "== attachments ==",
        "== inspect ==",
        "== history ==",
    ] {
        assert!(text.contains(s), "missing {s}");
    }
    for [x, y, z] in [FAR_CHUNK, FAR_BLOCK] {
        assert!(text.contains(&format!("({x},{y},{z})")));
    }
    for leak in ["secret_tok", "secret_chunk_tok", "player_private"] {
        assert!(!text.contains(leak), "leaked {leak}");
    }
    let corrupt = SnapshotBundle {
        ops_bytes: b"BADOPS".into(),
        chunks_bytes: b"BADCHK".into(),
        ..Default::default()
    };
    let bad = bundle::report(&corrupt, Header::default(), &Query::default(), &redactor)
        .render(&Limits::default(), &redactor);
    assert!(bad.contains("embedded_ops_corrupt") && bad.contains("embedded_chunks_corrupt"));
}

#[test]
fn codecs_preserve_far_coords_utf8_truncation_and_reject_bad_inputs() {
    let mut rec = ChunkRecord::new(FAR_CHUNK, ChunkStage::WaitMesh);
    rec.reason = "区块故障".repeat(60);
    let cap = ChunkCapture {
        center: FAR_CHUNK,
        layer_y: i64::MAX / 4,
        chunks: vec![rec],
        ..Default::default()
    };
    let enc = chunks::encode(&cap);
    let dec = chunks::decode(&enc).expect("decode truncated utf8 chunk");
    assert_eq!((dec.center, dec.layer_y), (FAR_CHUNK, i64::MAX / 4));
    assert!(dec.chunks[0].reason.len() <= MAX_REASON_BYTES);

    let hdr = 4 + 2 + 24 + 4 + 4 + 8 + 8 + 8 + 11 * 8;
    let mut bad_stage = enc.clone();
    bad_stage[hdr + 28] = 99;
    let mut bad_mask = enc.clone();
    bad_mask[hdr + 29..hdr + 31].copy_from_slice(&0x8000u16.to_le_bytes());
    let mut bad_count = enc;
    bad_count[hdr..hdr + 4].copy_from_slice(&((MAX_RECORDS as u32) + 1).to_le_bytes());
    for bad in [bad_stage, bad_mask, bad_count] {
        assert!(chunks::decode(&bad).is_err());
    }

    let mut tbuf = Vec::new();
    history::encode_target(HistoryTarget::Block(FAR_BLOCK), &mut tbuf);
    assert_eq!(
        history::decode_target(&tbuf).expect("far").0,
        HistoryTarget::Block(FAR_BLOCK)
    );
    assert!(history::decode_target(&[9u8]).is_err());

    let empty = history::encode_snapshot(&InspectSnapshot::new(HistoryTarget::Entity(1), 1));
    let mut bad_mob_tag = empty.clone();
    bad_mob_tag[22] = 2;
    let mut bad_hist = empty;
    let n = bad_hist.len();
    bad_hist[n - 2..n].copy_from_slice(&((MAX_HISTORY_PER_SNAPSHOT as u16) + 1).to_le_bytes());
    let mut mob_snap = InspectSnapshot::new(HistoryTarget::Entity(2), 1);
    mob_snap.mob = Some(MobInspect {
        id: 2,
        kind: "scout".into(),
        ..Default::default()
    });
    let mut bad_extra = history::encode_snapshot(&mob_snap);
    let m = bad_extra.len();
    bad_extra[m - 5..m - 3].copy_from_slice(&((MAX_EXTRA_FIELDS as u16) + 1).to_le_bytes());
    for bad in [bad_mob_tag, bad_hist, bad_extra] {
        assert!(history::decode_snapshot(&bad).is_err());
    }
}
