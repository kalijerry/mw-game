//! `mw-wire` 角色线协议编解码、撤销回滚、受伤/倒地快照与 64 位远坐标接线集成测试。

use mw_wire::*;
use mw_world::Coord;

fn varint_put(out: &mut Vec<u8>, mut n: u64) {
    while n >= 128 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}

fn spawn(id: u64, slot: u32, pos_mm: [Coord; 3]) -> WireActorDelta {
    WireActorDelta::Spawned {
        id,
        kind_slot: slot,
        pos_mm,
        vel_mm_s: [0, 0, 0],
        yaw_mdeg: 0,
    }
}

fn moved(id: u64, pos_mm: [Coord; 3], yaw_mdeg: u16) -> WireActorDelta {
    WireActorDelta::Moved {
        id,
        pos_mm,
        vel_mm_s: [-1, 0, 1],
        yaw_mdeg: yaw_mdeg.into(),
    }
}

fn batch(base_rev: u64, new_rev: u64, deltas: Vec<WireActorDelta>) -> ActorDeltaBatch {
    ActorDeltaBatch {
        base_rev,
        new_rev,
        deltas,
    }
}

fn table(base_len: u32, names: &[&str]) -> ActorKindTable {
    ActorKindTable {
        base_len,
        names: names.iter().map(|s| (*s).into()).collect(),
    }
}

#[test]
fn codec_wire_roundtrip_with_far_64bit_coords_and_extremes() {
    let (far_pos, far_neg): (Coord, Coord) = (1_i64 << 48, -(1_i64 << 48));
    let tbl = table(0, &["base:sentinel", "base:crawler"]);
    let tb = encode_actor_table(&tbl);
    assert_eq!(encode_actor_table(&tbl), tb);
    let tf = try_seal(WIRE_VERSION, Kind::ActorTable, &tb).unwrap();
    let decoded_table = decode_actor_table(open(&tf).unwrap().2).unwrap();
    assert_eq!(decoded_table, tbl);

    let b = batch(
        0,
        4,
        vec![
            WireActorDelta::Spawned {
                id: 100,
                kind_slot: 1,
                pos_mm: [far_neg, 0, far_pos],
                vel_mm_s: [-500, 0, 500],
                yaw_mdeg: -180_000,
            },
            moved(100, [Coord::MIN, Coord::MIN + 1, Coord::MAX], 45_000),
            spawn(101, 0, [Coord::MAX - 1, far_neg, Coord::MIN]),
        ],
    );
    let bb = encode_actor_deltas(&b);
    assert_eq!(encode_actor_deltas(&b), bb);
    let df = try_seal(WIRE_VERSION, Kind::ActorDelta, &bb).unwrap();
    let decoded_batch = decode_actor_deltas(open(&df).unwrap().2, 2).unwrap();
    assert_eq!(decoded_batch, b);

    let mut rep =
        ActorReplicator::from_local_names(&["base:crawler".into(), "base:sentinel".into()]);
    rep.apply_table(&decoded_table).unwrap();
    rep.apply_batch(&decoded_batch).unwrap();
    assert_eq!((rep.revision(), rep.len()), (4, 2));

    let a100 = rep.get(100).unwrap();
    assert_eq!(
        (a100.kind_name.as_str(), a100.kind_handle),
        ("base:crawler", 0)
    );
    assert_eq!(a100.pos_mm, [Coord::MIN, Coord::MIN + 1, Coord::MAX]);
    assert_eq!((a100.vel_mm_s, a100.yaw_mdeg), ([-1, 0, 1], 45_000));

    let a101 = rep.get(101).unwrap();
    assert_eq!(
        (a101.kind_name.as_str(), a101.kind_handle),
        ("base:sentinel", 1)
    );
    assert_eq!(a101.pos_mm, [Coord::MAX - 1, far_neg, Coord::MIN]);
}

#[test]
fn decode_actor_payloads_reject_corrupt_varints_and_bounds() {
    let mut buf = vec![0, 1, 2, 0xFF, 0xFE];
    assert_eq!(decode_actor_table(&buf), Err(WireError::BadPalette));
    buf.clear();
    varint_put(&mut buf, u64::from(u32::MAX));
    varint_put(&mut buf, 1);
    assert_eq!(decode_actor_table(&buf), Err(WireError::BadPalette));
    assert_eq!(decode_actor_table(&[0x80, 0, 0]), Err(WireError::BadVarint));
    assert_eq!(
        decode_actor_table(&[0, 1, 5, b'a']),
        Err(WireError::Truncated)
    );

    assert_eq!(
        decode_actor_deltas(&[0, 1, 1, 3, 7], 1),
        Err(WireError::BadKind(3))
    );
    let rev_err = encode_actor_deltas(&batch(9, 8, vec![]));
    assert_eq!(decode_actor_deltas(&rev_err, 1), Err(WireError::BadRun));
    let mut trailing = encode_actor_deltas(&batch(1, 2, vec![]));
    trailing.push(0xAA);
    assert_eq!(decode_actor_deltas(&trailing, 1), Err(WireError::BadRun));
    assert_eq!(
        decode_actor_deltas(&[0, 1, 99, 2], 1),
        Err(WireError::Truncated)
    );

    let raw = encode_actor_deltas(&batch(0, 1, vec![WireActorDelta::Removed { id: 1 }]));
    let mut frame = try_seal(WIRE_VERSION, Kind::ActorDelta, &raw).unwrap();
    let last = frame.len() - 1;
    frame[last] ^= 0x01;
    assert_eq!(open(&frame), Err(WireError::BadCrc));
}

#[test]
fn undo_log_partial_rollback_to_checkpoint_and_empty_table_noop() {
    let far: Coord = 1_i64 << 42;
    let mut rep = ActorReplicator::from_local_names(&["base:a".into(), "base:b".into()]);
    let mut log = ActorUndoLog::default();
    rep.apply_table_logged(&table(0, &[]), &mut log).unwrap();
    assert!(log.is_empty());

    rep.apply_table_logged(&table(0, &["base:a"]), &mut log)
        .unwrap();
    rep.apply_batch_logged(&batch(0, 1, vec![spawn(5, 0, [far, -far, 42])]), &mut log)
        .unwrap();
    let (mark, snap) = (log.len(), rep.clone());

    rep.apply_table_logged(&table(1, &["base:b"]), &mut log)
        .unwrap();
    let b1 = batch(
        1,
        2,
        vec![moved(5, [0, 0, 0], 0), spawn(6, 1, [-10, 20, -30])],
    );
    rep.apply_batch_logged(&b1, &mut log).unwrap();

    let log_len = log.len();
    assert_eq!(
        rep.apply_delta_logged(&moved(999, [0, 0, 0], 0), &mut log),
        Err(ActorSyncError::UnknownActor(999))
    );
    let rm = rep.apply_delta_logged(&WireActorDelta::Removed { id: 999 }, &mut log);
    assert_eq!(rm, Err(ActorSyncError::UnknownActor(999)));
    assert_eq!(log.len(), log_len);

    rep.rollback_to(&mut log, mark);
    assert_eq!((rep.clone(), log.len()), (snap, mark));
    assert_eq!((rep.remote_table_len(), rep.revision()), (1, 1));
    assert_eq!(rep.get(5).unwrap().pos_mm, [far, -far, 42]);
    assert_eq!(rep.get(6), None);
}

#[test]
fn actor_hurt_and_down_wire_roundtrip_and_order_determinism() {
    let hurts = vec![
        ActorHurtEntry {
            id: 30,
            hurt_seq: 1,
        },
        ActorHurtEntry {
            id: 0,
            hurt_seq: u16::MAX,
        },
        ActorHurtEntry {
            id: u64::MAX,
            hurt_seq: 7,
        },
    ];
    let hb = encode_actor_hurts(&hurts).unwrap();
    assert_eq!(encode_actor_hurts(&hurts).unwrap(), hb);
    assert_eq!(decode_actor_hurts(&hb).unwrap(), hurts);
    let many_h = vec![ActorHurtEntry { id: 1, hurt_seq: 0 }; MAX_ACTOR_HURT_ENTRIES + 1];
    assert_eq!(
        encode_actor_hurts(&many_h),
        Err(WireError::TooLarge(many_h.len()))
    );

    let downs = vec![30_u64, 0_u64, u64::MAX];
    let db = encode_actor_downs(&downs).unwrap();
    assert_eq!(encode_actor_downs(&downs).unwrap(), db);
    assert_eq!(decode_actor_downs(&db).unwrap(), downs);
    let many_d = vec![1_u64; MAX_ACTOR_DOWN_ENTRIES + 1];
    assert_eq!(
        encode_actor_downs(&many_d),
        Err(WireError::TooLarge(many_d.len()))
    );

    assert_eq!(decode_actor_hurts(&hb[..4]), Err(WireError::Truncated));
    assert_eq!(decode_actor_downs(&db[..4]), Err(WireError::Truncated));
    let mut bad_hv = hb.clone();
    bad_hv[..2].copy_from_slice(&(ACTOR_HURT_VERSION + 1).to_le_bytes());
    assert_eq!(
        decode_actor_hurts(&bad_hv),
        Err(WireError::BadVersion(ACTOR_HURT_VERSION + 1))
    );
    let mut bad_dv = db.clone();
    bad_dv[..2].copy_from_slice(&(ACTOR_DOWN_VERSION + 1).to_le_bytes());
    assert_eq!(
        decode_actor_downs(&bad_dv),
        Err(WireError::BadVersion(ACTOR_DOWN_VERSION + 1))
    );
    let (mut h_extra, mut d_extra) = (hb, db);
    h_extra.push(0);
    d_extra.push(0);
    assert!(matches!(
        decode_actor_hurts(&h_extra),
        Err(WireError::TooLarge(_))
    ));
    assert!(matches!(
        decode_actor_downs(&d_extra),
        Err(WireError::TooLarge(_))
    ));
}

#[test]
fn replicator_deterministic_order_and_hurt_down_cross_check() {
    let local = vec!["base:drone".into()];
    let tb = encode_actor_table(&table(0, &["base:drone"]));
    let far: Coord = 1_i64 << 40;
    let batches = [
        vec![
            spawn(30, 0, [far, 0, -far]),
            spawn(10, 0, [-far, 0, far]),
            spawn(20, 0, [0, 0, 0]),
        ],
        vec![
            spawn(10, 0, [-far, 0, far]),
            spawn(20, 0, [0, 0, 0]),
            spawn(30, 0, [far, 0, -far]),
        ],
    ];
    let mut reps = [
        ActorReplicator::from_local_names(&local),
        ActorReplicator::from_local_names(&local),
    ];
    for (rep, deltas) in reps.iter_mut().zip(batches) {
        rep.apply_table(&decode_actor_table(&tb).unwrap()).unwrap();
        let bytes = encode_actor_deltas(&batch(0, 1, deltas));
        rep.apply_batch(&decode_actor_deltas(&bytes, 1).unwrap())
            .unwrap();
    }
    assert_eq!(reps[0], reps[1]);
    let ids: Vec<u64> = reps[0].iter().map(|a| a.id).collect();
    assert_eq!(ids, vec![10, 20, 30]);

    let hs = encode_actor_hurts(&[
        ActorHurtEntry {
            id: 10,
            hurt_seq: 2,
        },
        ActorHurtEntry {
            id: 30,
            hurt_seq: 5,
        },
    ])
    .unwrap();
    let ds = encode_actor_downs(&[20]).unwrap();
    assert!(decode_actor_hurts(&hs)
        .unwrap()
        .iter()
        .all(|h| reps[0].get(h.id).is_some()));
    assert!(decode_actor_downs(&ds)
        .unwrap()
        .iter()
        .all(|id| reps[0].get(*id).is_some()));
}
