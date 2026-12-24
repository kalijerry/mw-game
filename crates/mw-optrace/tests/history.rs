//! 方块、生物与掉落物检查快照与改动来源环形缓冲的单元测试。

use mw_optrace::history::{
    decode_snapshot, decode_target, encode_snapshot, encode_target, report, ChangeCause,
    ChangeRing, DropInspect, HistoryTarget, InspectSnapshot, MobInspect,
};
use mw_optrace::text::{Header, Limits, Redactor};

#[test]
fn ring_evicts_oldest_and_filters_by_target() {
    let mut ring = ChangeRing::new(4);
    let block_a = HistoryTarget::Block([12, 64, -8]);
    let block_b = HistoryTarget::Block([1, 2, 3]);
    let ent = HistoryTarget::Entity(7);

    let s1 = ring.push(
        100,
        block_a,
        ChangeCause::Player { player: 1, op: 1 },
        "place stone",
    );
    let s2 = ring.push(200, block_b, ChangeCause::Fluid, "water flood");
    let s3 = ring.push(
        300,
        block_a,
        ChangeCause::Machine {
            pos: [11, 64, -8],
            kind: "output".into(),
        },
        "item:iron x1",
    );
    let s4 = ring.push(400, ent, ChangeCause::System { tag: 9 }, "spawn");
    let s5 = ring.push(
        500,
        block_a,
        ChangeCause::Blast { owner: 1 },
        "blast -> air",
    );

    assert_eq!(ring.len(), 4);
    assert_eq!(ring.capacity(), 4);
    assert_eq!(s1 + 4, s5);
    assert_eq!(s2, 2);
    assert_eq!(s3, 3);
    assert_eq!(s4, 4);

    let hist_a = ring.for_target(block_a, 10);
    assert_eq!(hist_a.len(), 2, "最旧的 s1 应已被覆盖淘汰");
    assert_eq!(hist_a[0].seq, s5);
    assert_eq!(hist_a[1].seq, s3);
    assert_eq!(
        ring.for_target(block_b, 10).len(),
        1,
        "s2 仍在容量 4 的环中"
    );
    let s6 = ring.push(600, ent, ChangeCause::Physics, "fall");
    assert_eq!(s6, 6);
    assert!(
        ring.for_target(block_b, 10).is_empty(),
        "s2 应随 s6 写入而淘汰"
    );
}

#[test]
fn snapshot_codec_round_trips_and_rejects_bad_bytes() {
    let target = HistoryTarget::Entity(42);
    let mut tbuf = Vec::new();
    encode_target(target, &mut tbuf);
    let (decoded_target, rest) = decode_target(&tbuf).expect("target decode");
    assert_eq!(decoded_target, target);
    assert!(rest.is_empty());

    let mut snap = InspectSnapshot::new(target, 12_340);
    snap.state_lines.push(("note".into(), "live".into()));
    snap.mob = Some(MobInspect {
        id: 42,
        kind: "base:mob_wanderer".into(),
        pos_mm: [12_300, 64_000, -8_500],
        vel_mm_s: [500, 0, -250],
        hp: Some(8),
        max_hp: Some(10),
        cooldown_left_ms: Some(450),
        target: Some("p1".into()),
        down: false,
        hurt_seq: 2,
        extra: vec![("state".into(), "chase".into())],
    });
    snap.drop = Some(DropInspect {
        id: 9,
        item: 3,
        item_name: "base:stone".into(),
        count: 4,
        pos_mm: [1_000, 65_000, 2_000],
        age_ms: 1500,
        pickup_delay_ms: 400,
    });
    let mut ring = ChangeRing::new(8);
    ring.push(
        4_100,
        target,
        ChangeCause::Player { player: 1, op: 9 },
        "hit",
    );
    ring.push(
        9_000,
        HistoryTarget::Block([12, 64, -8]),
        ChangeCause::Blast { owner: 0 },
        "signal blast",
    );
    snap.history = ring.recent(8);

    let encoded = encode_snapshot(&snap);
    let decoded = decode_snapshot(&encoded).expect("snapshot decode");
    assert_eq!(decoded, snap);

    assert!(decode_snapshot(b"BAD!").is_err());
    assert!(decode_snapshot(&encoded[..encoded.len() / 2]).is_err());
}

#[test]
fn diag_text_contains_mob_fields_and_history_causes() {
    let mut snap = InspectSnapshot::new(HistoryTarget::Entity(7), 12_340);
    snap.mob = Some(MobInspect {
        id: 7,
        kind: "base:mob_wanderer".into(),
        pos_mm: [12_300, 64_000, -8_500],
        vel_mm_s: [0, 0, 0],
        hp: Some(8),
        max_hp: Some(10),
        cooldown_left_ms: Some(450),
        target: Some("p1".into()),
        down: false,
        hurt_seq: 2,
        extra: Vec::new(),
    });
    let mut ring = ChangeRing::new(8);
    ring.push(
        10_000,
        HistoryTarget::Block([12, 64, -8]),
        ChangeCause::Machine {
            pos: [11, 64, -8],
            kind: "output".into(),
        },
        "item:gear x1",
    );
    ring.push(
        12_340,
        HistoryTarget::Entity(7),
        ChangeCause::Blast { owner: 1 },
        "blast hurt",
    );
    snap.history = ring.recent(8);

    let rep = report(&snap, Header::default(), &[]);
    let text = rep.render(&Limits::default(), &Redactor::default());
    assert!(text.starts_with("mw-diag/1 "));
    assert!(text.contains("== inspect =="));
    assert!(text.contains("mob id=7 kind=base:mob_wanderer"));
    assert!(text.contains("hp=8 max_hp=10 cooldown=450ms target=p1"));
    assert!(text.contains("== history =="));
    assert!(text.contains("cause=blast"));
    assert!(text.contains("cause=machine"));

    let filtered = report(
        &snap,
        Header::default(),
        &[("cause".into(), "blast".into())],
    )
    .render(&Limits::default(), &Redactor::default());
    assert!(filtered.contains("cause=blast"));
    assert!(!filtered.contains("cause=machine"));
}
