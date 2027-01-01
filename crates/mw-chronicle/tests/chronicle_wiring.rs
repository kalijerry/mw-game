use mw_chronicle::{Change, ChronError, Chronicle, Snapshot, DEFAULT_RETENTION_MS};
use mw_coord::Coord;

const MINUTE_MS: u64 = 60_000;
const HOUR_MS: u64 = 60 * MINUTE_MS;

fn fnv64(bytes: &[u8]) -> [u8; 8] {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        })
        .to_le_bytes()
}

fn frame(version: u8, body: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(1 + body.len() + 8);
    bytes.push(version);
    bytes.extend_from_slice(body);
    bytes.extend_from_slice(&fnv64(&bytes));
    bytes
}

fn push_u64s(buf: &mut Vec<u8>, vals: &[u64]) {
    for v in vals {
        buf.extend_from_slice(&v.to_le_bytes());
    }
}

fn push_change(buf: &mut Vec<u8>, c: Change) {
    push_u64s(buf, &[c.at_ms]);
    for coord in [c.x, c.y, c.z] {
        buf.extend_from_slice(&coord.to_le_bytes());
    }
    buf.extend_from_slice(&c.block.to_le_bytes());
}

fn change(base: u32, at_ms: u64, x: Coord, y: Coord, z: Coord, block: u32) -> Change {
    Change {
        at_ms,
        base,
        x,
        y,
        z,
        block,
    }
}

fn snapshot(base: u32, at_ms: u64, id: u64) -> Snapshot {
    Snapshot { at_ms, base, id }
}

fn push_base_head(buf: &mut Vec<u8>, base: u32, last_ms: Option<u64>, anchor: u64) {
    buf.extend_from_slice(&base.to_le_bytes());
    match last_ms {
        None => buf.push(0),
        Some(at) => {
            buf.push(1);
            push_u64s(buf, &[at]);
        }
    }
    push_u64s(buf, &[anchor]);
}

#[test]
fn recent_returns_latest_first_with_tie_order_and_limits() {
    let mut c = Chronicle::new(4);
    assert!(c.recent(1, 10).is_empty());
    let a_last = change(1, 45_000, 1, 2, 3, 11);
    let b = change(1, 45_000, 2, 2, 3, 12);
    let c1 = change(1, 45_000, 3, 2, 3, 13);
    let next_min = change(1, MINUTE_MS + 1_000, 1, 2, 3, 14);
    let other_base = change(2, 50_000, 9, 9, 9, 99);
    for e in [
        change(1, 10_000, 1, 2, 3, 10),
        a_last,
        b,
        c1,
        other_base,
        next_min,
    ] {
        c.record(e).unwrap();
    }
    assert_eq!((c.len(1), c.len(2)), (4, 1));
    assert!(c.recent(1, 0).is_empty());
    assert_eq!(c.recent(1, 2), [next_min, c1]);
    assert_eq!(c.recent(1, 10), [next_min, c1, b, a_last]);
    assert_eq!(c.recent(2, 5), [other_base]);

    let decoded = Chronicle::decode(&c.encode()).unwrap();
    assert_eq!(decoded.recent(1, 10), c.recent(1, 10));
    assert_eq!(decoded.recent(2, 5), c.recent(2, 5));

    // 超限淘汰最旧记录后，recent 与 query 保持严格镜像。
    let overflow = change(1, MINUTE_MS + 2_000, 4, 2, 3, 15);
    c.record(overflow).unwrap();
    assert_eq!(c.recent(1, 10), [overflow, next_min, c1, b]);
    assert_eq!(c.query(1, 0, u64::MAX), [b, c1, next_min, overflow]);
}

#[test]
fn snapshot_same_timestamp_overwrite_and_snapshot_only_base() {
    let mut c = Chronicle::default();
    for (at, id) in [(1_000, 1), (1_000, 42), (5_000, 100), (5_000, 101)] {
        c.add_snapshot(snapshot(7, at, id)).unwrap();
    }
    let (s1, s2) = (snapshot(7, 1_000, 42), snapshot(7, 5_000, 101));
    assert_eq!(c.len(7), 0);
    assert!(c.recent(7, 5).is_empty());
    assert_eq!(c.rebuild_plan(7, 999), None);
    assert_eq!(c.rebuild_plan(7, 1_000), Some((s1, vec![])));
    assert_eq!(c.rebuild_plan(7, 9_000), Some((s2, vec![])));

    let mut back = Chronicle::decode(&c.encode()).unwrap();
    assert_eq!(back.encode(), c.encode());
    assert_eq!(
        back.add_snapshot(snapshot(7, 4_999, 200)),
        Err(ChronError::TimeWentBack)
    );
    let first = change(7, 2_000, 0, 64, 0, 5);
    back.record(first).unwrap();
    assert_eq!(back.rebuild_plan(7, 4_000), Some((s1, vec![first])));
    assert_eq!(back.rebuild_plan(7, 6_000), Some((s2, vec![])));
}

#[test]
fn wide_coord_positions_do_not_collide_within_same_minute() {
    let mut c = Chronicle::default();
    let high_bit = 1_i64 << 40;
    let base_pos = change(3, 12_000, 0, 64, 0, 1);
    let far_y = change(3, 12_000, 0, Coord::MAX, 0, 3);
    let far_z = change(3, 12_000, 0, 64, Coord::MIN, 4);
    let far_x_last = change(3, 59_999, high_bit, 64, 0, 22);
    for e in [
        base_pos,
        change(3, 12_000, high_bit, 64, 0, 2),
        far_y,
        far_z,
        far_x_last,
    ] {
        c.record(e).unwrap();
    }
    assert_eq!(c.len(3), 4);
    assert_eq!(
        c.query(3, 0, MINUTE_MS),
        [base_pos, far_y, far_z, far_x_last]
    );
    let back = Chronicle::decode(&c.encode()).unwrap();
    assert_eq!(back.recent(3, 4), [far_x_last, far_z, far_y, base_pos]);
    assert_eq!(back.encode(), c.encode());
}

#[test]
fn prune_handles_saturation_multi_base_isolation_and_zero_cap() {
    let mut c = Chronicle::new(5);
    for (base, at, id) in [(1, 0, 1), (1, HOUR_MS, 2), (1, 3 * HOUR_MS, 3), (2, 0, 10)] {
        c.add_snapshot(snapshot(base, at, id)).unwrap();
    }
    let b1_mid = change(1, 2 * HOUR_MS, 1, 0, 0, 2);
    let b1_new = change(1, 4 * HOUR_MS, 1, 0, 0, 3);
    let b2_new = change(2, 4 * HOUR_MS, 2, 0, 0, 8);
    for e in [
        change(1, 10_000, 1, 0, 0, 1),
        b1_mid,
        b1_new,
        change(2, 10_000, 2, 0, 0, 7),
        b2_new,
    ] {
        c.record(e).unwrap();
    }
    // now_ms < retention_ms 时 saturating_sub 归零，不应误删任何记录。
    c.prune(100, DEFAULT_RETENTION_MS);
    assert_eq!((c.len(1), c.len(2)), (3, 2));

    c.prune(3 * HOUR_MS, HOUR_MS);
    assert_eq!(c.query(1, 0, u64::MAX), [b1_mid, b1_new]);
    assert_eq!(c.rebuild_plan(1, HOUR_MS - 1), None);
    assert_eq!(
        c.rebuild_plan(1, 2 * HOUR_MS),
        Some((snapshot(1, HOUR_MS, 2), vec![b1_mid]))
    );
    assert_eq!(c.query(2, 0, u64::MAX), [b2_new]);
    assert_eq!(
        c.rebuild_plan(2, 4 * HOUR_MS),
        Some((snapshot(2, 0, 10), vec![b2_new]))
    );

    let mut zero = Chronicle::new(0);
    zero.record(change(1, 500, 0, 0, 0, 1)).unwrap();
    assert_eq!(zero.len(1), 0);
    let mut zero_back = Chronicle::decode(&zero.encode()).unwrap();
    assert_eq!(
        zero_back.record(change(1, 499, 0, 0, 0, 2)),
        Err(ChronError::TimeWentBack)
    );
    assert_eq!(zero_back.encode(), zero.encode());
}

#[test]
fn determinism_matches_across_codec_checkpoints() {
    let mut plain = Chronicle::new(12);
    let mut ckpt = Chronicle::new(12);
    for step in 0_u64..120 {
        let (base, at_ms) = ((step % 3) as u32, step * 15_000);
        if step % 10 == 0 {
            let s = snapshot(base, at_ms, step);
            plain.add_snapshot(s).unwrap();
            ckpt.add_snapshot(s).unwrap();
        }
        let x = ((step * 37) % 5) as Coord - 2;
        let y = (step % 3) as Coord + 60;
        let z = ((step * 13) % 4) as Coord * 1_000_000_000_000;
        let e = change(base, at_ms, x, y, z, (step % 17) as u32);
        plain.record(e).unwrap();
        ckpt.record(e).unwrap();
        if step % 7 == 0 {
            ckpt = Chronicle::decode(&ckpt.encode()).unwrap();
        }
        if step == 80 {
            plain.prune(at_ms, 5 * MINUTE_MS);
            ckpt.prune(at_ms, 5 * MINUTE_MS);
        }
    }
    assert_eq!(plain.encode(), ckpt.encode());
    for b in 0..3 {
        assert_eq!(plain.recent(b, 20), ckpt.recent(b, 20));
        assert_eq!(plain.query(b, 0, u64::MAX), ckpt.query(b, 0, u64::MAX));
        assert_eq!(
            plain.rebuild_plan(b, u64::MAX),
            ckpt.rebuild_plan(b, u64::MAX)
        );
    }
}

#[test]
fn decode_rejects_structurally_corrupt_valid_checksum_payloads() {
    let mut c = Chronicle::new(2);
    c.record(change(1, 1_000, 1, 2, 3, 4)).unwrap();
    let valid = c.encode();
    let body = &valid[1..valid.len() - 8];
    assert_eq!(
        Chronicle::decode(&frame(2, body)).unwrap_err(),
        ChronError::Version
    );
    let mut trail = body.to_vec();
    trail.push(0);
    assert_eq!(
        Chronicle::decode(&frame(1, &trail)).unwrap_err(),
        ChronError::Corrupt
    );

    let bad = |cap: u64, bases: u64, fill: &dyn Fn(&mut Vec<u8>)| {
        let mut b = Vec::new();
        push_u64s(&mut b, &[cap, bases]);
        fill(&mut b);
        assert_eq!(
            Chronicle::decode(&frame(1, &b)).unwrap_err(),
            ChronError::Corrupt
        );
    };
    bad(4, 1, &|b| {
        push_base_head(b, 1, None, 0);
        push_u64s(b, &[0, 0]);
    }); // 空历史
    bad(4, 2, &|b| {
        for _ in 0..2 {
            push_base_head(b, 5, Some(100), 0);
            push_u64s(b, &[0, 0]);
        }
    }); // 重复基地
    bad(4, 1, &|b| {
        b.extend_from_slice(&1_u32.to_le_bytes());
        b.push(2);
    }); // 非法 last_ms 标记
    bad(4, 1, &|b| {
        // 同分钟同位置重复条目导致合并后 count 不匹配
        push_base_head(b, 1, Some(20_000), 0);
        push_u64s(b, &[2]);
        push_change(b, change(1, 10_000, 1, 2, 3, 1));
        push_change(b, change(1, 20_000, 1, 2, 3, 2));
        push_u64s(b, &[0]);
    });
    bad(1, 1, &|b| {
        // 变更条数超过 max_changes_per_base
        push_base_head(b, 1, Some(20_000), 0);
        push_u64s(b, &[2]);
        push_change(b, change(1, 10_000, 1, 2, 3, 1));
        push_change(b, change(1, 20_000, 4, 5, 6, 2));
        push_u64s(b, &[0]);
    });
    bad(4, 1, &|b| {
        // 第二个快照时间戳未严格大于 anchor_limit
        push_base_head(b, 1, None, 500);
        push_u64s(b, &[0, 2, 100, 1, 400, 2]);
    });
}
