//! 存储墙编解码、压缩阶梯与标签接线集成测试。
//! 覆盖：编解码/压缩/标签往返、异常载荷拒收、顺序与步长无关确定性、远坐标 64 位 `Coord` 往返。

use mw_coord::coord;
use mw_logistics::logistics_bulk_barrels::{Barrel, MAX_EXPANDERS};
use mw_logistics::storage_wall::{
    decode_compress_ladder, decode_wall_snapshot, encode_compress_ladder, encode_wall_snapshot,
    BulkSlotRecord, CompressBarrel, CompressLadder, CompressSlotRecord, StorageWall,
    WallCodecError, WallSlotRecord, WallSnapshot, WallUnit, MAX_LABEL_BYTES, MAX_LADDER_TIERS,
    MAX_WALL_SLOTS, WALL_CODEC_VERSION,
};
use mw_logistics::store::ItemStore;
use mw_logistics::{Cell, ItemId};

const SHARD: ItemId = 301;
const INGOT: ItemId = 302;
const BLOCK: ItemId = 303;
const CRATE: ItemId = 304;
const ORE: ItemId = 401;
const TIMBER: ItemId = 402;
const STONE: ItemId = 403;

fn far_origin() -> Cell {
    [9_000_000_000, 128, -7_500_000_000]
}

fn triad_ladder() -> CompressLadder {
    CompressLadder::triad(SHARD, INGOT, BLOCK).unwrap()
}

fn four_tier_ladder() -> CompressLadder {
    CompressLadder::new(vec![(SHARD, 1), (INGOT, 4), (BLOCK, 16), (CRATE, 64)]).unwrap()
}

fn make_bulk(item: ItemId, count: u32, expanders: u8, label: Option<&str>) -> Barrel {
    let mut b = Barrel::new();
    for _ in 0..expanders {
        b.add_expander().unwrap();
    }
    b.insert(item, count);
    b.label = label.map(str::to_string);
    b
}

#[test]
fn codec_compress_and_label_round_trip() {
    let origin = far_origin();
    let mut wall = StorageWall::new(origin).with_range(5);

    // 精确达到 MAX_LABEL_BYTES 的标签槽，另配中文 UTF-8 多字节标签槽。
    let max_label = "b".repeat(MAX_LABEL_BYTES);
    let mut bulk_max = make_bulk(ORE, 5_000, 1, Some(&max_label));
    bulk_max.fit_void(ORE).unwrap();
    bulk_max.insert(ORE, 4_000); // cap 8192 -> 808 销毁
    let c_max = [origin[0] + coord(1), origin[1], origin[2]];
    wall.connect(c_max, WallUnit::Bulk(bulk_max)).unwrap();

    let c_zh = [origin[0], origin[1] + coord(1), origin[2]];
    wall.connect(
        c_zh,
        WallUnit::Bulk(make_bulk(TIMBER, 120, 0, Some("主仓-木材槽"))),
    )
    .unwrap();

    let mut comp = CompressBarrel::new(four_tier_ladder(), 300)
        .with_locked(true)
        .with_void_overflow(true);
    let out = comp.insert(CRATE, 5); // 5*64=320，存 4 箱(256)，1 箱(64) 销毁
    assert_eq!((out.stored, out.voided), (4, 1));
    let c_comp = [origin[0] - coord(2), origin[1], origin[2] + coord(3)];
    wall.connect(c_comp, WallUnit::Compress(comp.clone()))
        .unwrap();

    let ladder_bytes = encode_compress_ladder(&four_tier_ladder()).unwrap();
    assert_eq!(ladder_bytes[0], WALL_CODEC_VERSION);
    assert_eq!(
        decode_compress_ladder(&ladder_bytes).unwrap(),
        four_tier_ladder()
    );

    let snap = WallSnapshot::from_wall(&wall);
    let encoded = encode_wall_snapshot(&snap).unwrap();
    assert_eq!(encoded[0], WALL_CODEC_VERSION);
    let decoded = decode_wall_snapshot(&encoded).unwrap();
    assert_eq!(decoded, snap);

    let restored = decoded
        .slots
        .iter()
        .find_map(|(cell, slot)| match slot {
            WallSlotRecord::Compress(rec) if *cell == c_comp => Some(rec.to_barrel().unwrap()),
            _ => None,
        })
        .unwrap();
    assert_eq!(restored, comp);
    assert_eq!(restored.held(CRATE), Some(4));
    assert_eq!(restored.held(BLOCK), Some(16));
    assert_eq!(restored.held(SHARD), Some(256));
    assert_eq!(restored.destroyed(), 64);

    let empty_snap = WallSnapshot::from_wall(&StorageWall::new(origin).with_range(0));
    let empty_bytes = encode_wall_snapshot(&empty_snap).unwrap();
    assert_eq!(decode_wall_snapshot(&empty_bytes).unwrap(), empty_snap);
}

#[test]
fn rejects_truncation_dirty_version_trailing_and_invalid_utf8() {
    let origin = [coord(0), coord(0), coord(0)];
    let mut wall = StorageWall::new(origin).with_range(2);
    let marker = "abcd";
    wall.connect(
        [coord(1), coord(0), coord(0)],
        WallUnit::Bulk(make_bulk(ORE, 10, 0, Some(marker))),
    )
    .unwrap();
    wall.connect(
        [coord(2), coord(0), coord(0)],
        WallUnit::Compress(CompressBarrel::new(triad_ladder(), 162)),
    )
    .unwrap();

    let encoded = encode_wall_snapshot(&WallSnapshot::from_wall(&wall)).unwrap();
    assert_eq!(decode_wall_snapshot(&[]), Err(WallCodecError::Empty));
    for v in [0u8, WALL_CODEC_VERSION.wrapping_add(1), u8::MAX] {
        let mut dirty = encoded.clone();
        dirty[0] = v;
        assert_eq!(
            decode_wall_snapshot(&dirty),
            Err(WallCodecError::UnsupportedVersion(v))
        );
    }
    for len in 1..encoded.len() {
        assert!(matches!(
            decode_wall_snapshot(&encoded[..len]),
            Err(WallCodecError::Truncated | WallCodecError::InvalidCoord)
        ));
    }
    let mut trailing = encoded.clone();
    trailing.extend_from_slice(&[0x5A, 0xA5]);
    assert_eq!(
        decode_wall_snapshot(&trailing),
        Err(WallCodecError::TrailingBytes(2))
    );

    let pos = encoded
        .windows(marker.len())
        .position(|w| w == marker.as_bytes())
        .unwrap();
    let mut bad_utf8 = encoded.clone();
    bad_utf8[pos..pos + 4].copy_from_slice(&[0xFF, 0xFE, 0x80, 0x81]);
    assert_eq!(
        decode_wall_snapshot(&bad_utf8),
        Err(WallCodecError::InvalidUtf8)
    );

    let mut bad_len = encoded;
    bad_len[pos - 1] = (MAX_LABEL_BYTES + 1) as u8;
    assert_eq!(
        decode_wall_snapshot(&bad_len),
        Err(WallCodecError::LabelTooLong(MAX_LABEL_BYTES + 1))
    );

    let ladder_bytes = encode_compress_ladder(&triad_ladder()).unwrap();
    assert_eq!(decode_compress_ladder(&[]), Err(WallCodecError::Empty));
    for len in 1..ladder_bytes.len() {
        assert_eq!(
            decode_compress_ladder(&ladder_bytes[..len]),
            Err(WallCodecError::Truncated)
        );
    }
}

#[test]
fn rejects_over_limit_duplicate_unsorted_and_out_of_range() {
    let origin = far_origin();
    let base = WallSnapshot {
        origin: [coord(0), coord(0), coord(0)],
        range: 3,
        slots: vec![],
    };
    let mut too_many_slots = encode_wall_snapshot(&base).unwrap();
    // Header: 1(ver) + 3(origin 0,0,0) + 4(range) + 4(count at 8..12)
    too_many_slots[8..12].copy_from_slice(&(MAX_WALL_SLOTS as u32 + 1).to_le_bytes());
    let over_slots = Err(WallCodecError::TooManySlots(MAX_WALL_SLOTS + 1));
    assert_eq!(decode_wall_snapshot(&too_many_slots), over_slots);

    let mut too_many_tiers = encode_compress_ladder(&triad_ladder()).unwrap();
    too_many_tiers[1] = (MAX_LADDER_TIERS + 1) as u8;
    let over_tiers = Err(WallCodecError::TooManyTiers(MAX_LADDER_TIERS + 1));
    assert_eq!(decode_compress_ladder(&too_many_tiers), over_tiers);

    let c1 = [origin[0] + coord(1), origin[1], origin[2]];
    let c2 = [origin[0] + coord(2), origin[1], origin[2]];
    let c_far = [origin[0] + coord(6), origin[1], origin[2]];
    let bulk_rec = |kind: ItemId, expanders: u8| BulkSlotRecord {
        kind: Some(kind),
        count: 1,
        expanders,
        lock_open: false,
        void_confirmed: None,
        label: None,
        destroyed: 0,
    };
    let slot = WallSlotRecord::Bulk(bulk_rec(STONE, 0));
    let dup = WallSnapshot {
        origin,
        range: 3,
        slots: vec![(c1, slot.clone()), (c1, slot.clone())],
    };
    assert_eq!(dup.validate(), Err(WallCodecError::DuplicateCell(c1)));
    assert_eq!(
        encode_wall_snapshot(&dup),
        Err(WallCodecError::DuplicateCell(c1))
    );

    let unsorted = WallSnapshot {
        origin,
        range: 3,
        slots: vec![(c2, slot.clone()), (c1, slot.clone())],
    };
    assert_eq!(unsorted.validate(), Err(WallCodecError::UnsortedCells));
    let out_of_range = WallSnapshot {
        origin,
        range: 3,
        slots: vec![(c_far, slot)],
    };
    assert_eq!(
        out_of_range.validate(),
        Err(WallCodecError::OutOfRange(c_far))
    );

    let bad_exp = bulk_rec(ORE, MAX_EXPANDERS + 1);
    assert_eq!(
        bad_exp.validate(),
        Err(WallCodecError::TooManyExpanders(MAX_EXPANDERS + 1))
    );
    let over_cap = CompressSlotRecord {
        ladder: triad_ladder(),
        total: 82,
        capacity: 81,
        locked: false,
        void_overflow: false,
        destroyed: 0,
    };
    assert_eq!(over_cap.validate(), Err(WallCodecError::OverCapacity));
}

#[test]
fn order_and_step_size_independent_far_coord_determinism() {
    let origin: Cell = [-12_345_678_901, 2_000_000_000, 34_567_890_123];
    let c_a = [origin[0] - coord(2), origin[1], origin[2]];
    let c_b = [origin[0] + coord(1), origin[1] + coord(2), origin[2]];
    let c_c = [origin[0] + coord(3), origin[1], origin[2] - coord(1)];
    let entries = vec![
        (
            c_a,
            WallUnit::Compress(CompressBarrel::new(triad_ladder(), 500)),
        ),
        (c_b, WallUnit::Bulk(make_bulk(ORE, 1, 1, Some("far-ore")))),
        (
            c_c,
            WallUnit::Bulk(make_bulk(TIMBER, 1, 0, Some("far-timber"))),
        ),
    ];

    let mut fwd = StorageWall::new(origin).with_range(4);
    for (cell, unit) in &entries {
        fwd.connect(*cell, unit.clone()).unwrap();
    }
    let mut rev = StorageWall::new(origin).with_range(4);
    for (cell, unit) in entries.iter().rev() {
        rev.connect(*cell, unit.clone()).unwrap();
    }

    assert_eq!(fwd.deposit_matching(BLOCK, 3).stored, 3);
    assert_eq!(fwd.deposit_matching(ORE, 150).stored, 150);
    assert_eq!(fwd.deposit_matching(TIMBER, 40).stored, 40);
    for (item, batches, step) in [(BLOCK, 3, 1), (ORE, 15, 10), (TIMBER, 40, 1)] {
        for _ in 0..batches {
            assert_eq!(rev.deposit_matching(item, step).stored, step);
        }
    }

    let snap_fwd = WallSnapshot::from_wall(&fwd);
    let snap_rev = WallSnapshot::from_wall(&rev);
    assert_eq!(snap_fwd, snap_rev);

    let bytes_fwd = encode_wall_snapshot(&snap_fwd).unwrap();
    let bytes_rev = encode_wall_snapshot(&snap_rev).unwrap();
    assert_eq!(bytes_fwd, bytes_rev);
    let decoded = decode_wall_snapshot(&bytes_fwd).unwrap();
    assert_eq!(decoded.origin, origin);
    assert_eq!(
        decoded.slots.iter().map(|(c, _)| *c).collect::<Vec<_>>(),
        vec![c_a, c_b, c_c]
    );
}
