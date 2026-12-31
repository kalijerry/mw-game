//! 存储墙全链路集成测试：绑定、锁槽防串料、压缩守恒、溢出销毁隔离与快照编解码。

use mw_coord::coord;
use mw_logistics::logistics_bulk_barrels::Barrel;
use mw_logistics::storage_wall::{
    decode_compress_ladder, decode_wall_snapshot, encode_compress_ladder, encode_wall_snapshot,
    CompressBarrel, CompressLadder, InsertOutcome, StorageWall, WallCodecError, WallSlotRecord,
    WallSnapshot, WallUnit, WALL_CODEC_VERSION,
};
use mw_logistics::store::ItemStore;
use mw_logistics::{Cell, ItemId, Stack};
use std::collections::BTreeMap;

const IRON_NUGGET: ItemId = 1001;
const IRON_INGOT: ItemId = 1002;
const IRON_BLOCK: ItemId = 1003;
const GLASS_SHARD: ItemId = 1101;
const GLASS_INGOT: ItemId = 1102;
const GLASS_BLOCK: ItemId = 1103;
const ORE: ItemId = 2001;
const TIMBER: ItemId = 2002;
const GRAVEL: ItemId = 2003;

fn iron_ladder() -> CompressLadder {
    CompressLadder::triad(IRON_NUGGET, IRON_INGOT, IRON_BLOCK).unwrap()
}

fn far_origin() -> Cell {
    [5_000_000_100, 64, -2_000_000_050]
}

fn bulk_unit(item: Option<ItemId>, count: u32, lock_open: bool, void_on: bool) -> WallUnit {
    let mut b = Barrel::new();
    b.set_lock_open(lock_open);
    if let Some(kind) = item {
        if count > 0 {
            b.insert(kind, count);
        }
        if void_on {
            b.fit_void(kind).unwrap();
        }
    }
    WallUnit::Bulk(b)
}

fn stk(item: ItemId, count: u32) -> Stack {
    Stack { item, count }
}

fn rebuild_wall(snap: &WallSnapshot) -> StorageWall {
    let mut wall = StorageWall::new(snap.origin).with_range(snap.range);
    for (cell, slot) in &snap.slots {
        let unit = match slot {
            WallSlotRecord::Bulk(rec) => {
                let mut b = Barrel::new();
                for _ in 0..rec.expanders {
                    b.add_expander().unwrap();
                }
                b.set_lock_open(rec.lock_open);
                if let Some(kind) = rec.kind {
                    if rec.count > 0 {
                        b.insert(kind, rec.count);
                    }
                    if rec.void_confirmed == Some(kind) {
                        b.fit_void(kind).unwrap();
                    }
                }
                b.label = rec.label.clone();
                WallUnit::Bulk(b)
            }
            WallSlotRecord::Compress(rec) => WallUnit::Compress(rec.to_barrel().unwrap()),
        };
        wall.connect(*cell, unit).unwrap();
    }
    wall
}

#[test]
fn full_wiring_bind_lock_deposit_compress_and_conserve() {
    let origin = far_origin();
    let mut world = BTreeMap::new();
    let c_iron = [origin[0] + coord(1), origin[1], origin[2]];
    let c_ore = [origin[0] + coord(2), origin[1], origin[2]];
    let c_locked = [origin[0] + coord(1), origin[1] + coord(1), origin[2]];
    let c_open = [origin[0] + coord(1), origin[1] - coord(1), origin[2]];
    let c_glass = [origin[0] - coord(1), origin[1], origin[2]];
    // 不可达的对角孤立单元与超范围单元不应被索引。
    let c_diag = [origin[0] + coord(2), origin[1] + coord(2), origin[2]];
    let c_far = [origin[0] + coord(4), origin[1], origin[2]];

    world.insert(
        c_iron,
        WallUnit::Compress(CompressBarrel::new(iron_ladder(), 300)),
    );
    world.insert(c_ore, bulk_unit(Some(ORE), 100, false, false));
    let mut locked_empty = Barrel::new();
    locked_empty.insert(TIMBER, 5);
    assert_eq!(locked_empty.extract(5).map(|s| s.count), Some(5));
    assert_eq!(locked_empty.kind(), Some(TIMBER));
    world.insert(c_locked, WallUnit::Bulk(locked_empty));
    world.insert(c_open, bulk_unit(None, 0, true, false));
    let glass = CompressLadder::triad(GLASS_SHARD, GLASS_INGOT, GLASS_BLOCK).unwrap();
    world.insert(c_glass, WallUnit::Compress(CompressBarrel::new(glass, 200)));
    world.insert(c_diag, bulk_unit(Some(GRAVEL), 50, false, false));
    world.insert(c_far, bulk_unit(Some(GRAVEL), 50, false, false));

    let mut wall = StorageWall::new(origin).with_range(3);
    assert_eq!(wall.index_adjacent(&world), 5);
    assert_eq!(wall.total_available(GRAVEL), 0);

    // 2 块(162) + 4 锭(36) + 15 粒 = 213 粒；锁槽接纳木材；开放空桶不被砾石占用。
    let report = wall.deposit_inventory(&[
        stk(IRON_BLOCK, 2),
        stk(IRON_INGOT, 4),
        stk(IRON_NUGGET, 15),
        stk(GLASS_INGOT, 3),
        stk(TIMBER, 12),
        stk(ORE, 25),
        stk(GRAVEL, 9),
    ]);
    assert!(report.voided.is_empty());
    assert_eq!(report.remaining, vec![stk(GRAVEL, 9)]);
    assert_eq!(wall.total_available(IRON_NUGGET), 213);
    assert_eq!(wall.total_available(IRON_INGOT), 23);
    assert_eq!(wall.total_available(IRON_BLOCK), 2);
    assert_eq!(wall.total_available(GLASS_SHARD), 27);
    assert_eq!(wall.total_available(TIMBER), 12);
    assert_eq!(wall.total_available(ORE), 125);
    assert_eq!(wall.total_available(GRAVEL), 0);

    assert_eq!(
        wall.take(1, &|id| id == IRON_BLOCK),
        Some(stk(IRON_BLOCK, 1))
    );
    assert_eq!(wall.held(IRON_NUGGET), Some(132));
    assert_eq!(wall.give(stk(IRON_INGOT, 9)), 9);
    assert_eq!(wall.total_available(IRON_NUGGET), 213);
    assert_eq!(wall.extract_item(IRON_INGOT, 10), 10);
    assert_eq!(wall.total_available(IRON_NUGGET), 123);
}

#[test]
fn full_wiring_two_pass_overflow_void_isolation() {
    let origin = far_origin();
    let mut wall = StorageWall::new(origin).with_range(2);
    let c_ore_void = [origin[0] + coord(1), origin[1], origin[2]];
    let c_ore_room = [origin[0] + coord(2), origin[1], origin[2]];
    wall.connect(c_ore_void, bulk_unit(Some(ORE), 4096, false, true))
        .unwrap();
    wall.connect(c_ore_room, bulk_unit(Some(ORE), 4076, false, false))
        .unwrap();

    let c_iron_void = [origin[0] - coord(1), origin[1], origin[2]];
    let c_iron_room = [origin[0] - coord(2), origin[1], origin[2]];
    let mut iron_v = CompressBarrel::new(iron_ladder(), 81).with_void_overflow(true);
    assert_eq!(iron_v.insert(IRON_BLOCK, 1).stored, 1);
    let mut iron_r = CompressBarrel::new(iron_ladder(), 100);
    assert_eq!(iron_r.insert(IRON_BLOCK, 1).stored, 1);
    wall.connect(c_iron_void, WallUnit::Compress(iron_v))
        .unwrap();
    wall.connect(c_iron_room, WallUnit::Compress(iron_r))
        .unwrap();

    let expected_ore = InsertOutcome {
        stored: 20,
        voided: 30,
        rejected: 0,
    };
    assert_eq!(wall.deposit_matching(ORE, 50), expected_ore);
    assert_eq!(wall.total_available(ORE), 8192);

    let expected_iron = InsertOutcome {
        stored: 2,
        voided: 2,
        rejected: 0,
    };
    assert_eq!(wall.deposit_matching(IRON_INGOT, 4), expected_iron);
    assert_eq!(wall.total_available(IRON_NUGGET), 180);

    // 外来物品不触发任何桶的销毁计数。
    assert_eq!(wall.deposit_matching(GRAVEL, 10).rejected, 10);
    assert_eq!(destroyed_at(&wall, &c_ore_void), 30);
    assert_eq!(destroyed_at(&wall, &c_iron_void), 18);
    assert_eq!(destroyed_at(&wall, &c_iron_room), 0);
    assert_eq!(
        wall.get(&c_iron_room).unwrap().available_of(IRON_NUGGET),
        99
    );
}

fn destroyed_at(wall: &StorageWall, cell: &Cell) -> u64 {
    match wall.get(cell).unwrap() {
        WallUnit::Bulk(b) => b.destroyed(),
        WallUnit::Compress(c) => c.destroyed(),
    }
}

#[test]
fn full_wiring_codec_round_trip_and_post_restore_ops() {
    let origin = far_origin();
    let mut wall = StorageWall::new(origin).with_range(3);
    let c_bulk = [origin[0] + coord(1), origin[1], origin[2]];
    let c_comp = [origin[0] - coord(1), origin[1], origin[2]];
    let mut ore_barrel = Barrel::new();
    ore_barrel.add_expander().unwrap();
    ore_barrel.insert(ORE, 8186);
    ore_barrel.fit_void(ORE).unwrap();
    ore_barrel.label = Some("iron-ore".to_string());
    wall.connect(c_bulk, WallUnit::Bulk(ore_barrel)).unwrap();

    let mut comp = CompressBarrel::new(iron_ladder(), 250).with_void_overflow(true);
    assert_eq!(comp.insert(IRON_BLOCK, 2).stored, 2); // 162
    assert_eq!(comp.insert(IRON_INGOT, 8).stored, 8); // 72 -> 234
    wall.connect(c_comp, WallUnit::Compress(comp)).unwrap();

    assert_eq!(wall.deposit_matching(ORE, 10).voided, 4);
    assert_eq!(wall.deposit_matching(IRON_INGOT, 3).voided, 2);

    let snap = WallSnapshot::from_wall(&wall);
    let bytes_a = encode_wall_snapshot(&snap).unwrap();
    let bytes_b = encode_wall_snapshot(&snap).unwrap();
    assert_eq!(bytes_a, bytes_b);
    assert_eq!(bytes_a[0], WALL_CODEC_VERSION);

    let ladder_bytes = encode_compress_ladder(&iron_ladder()).unwrap();
    assert_eq!(
        decode_compress_ladder(&ladder_bytes).unwrap(),
        iron_ladder()
    );

    let decoded = decode_wall_snapshot(&bytes_a).unwrap();
    assert_eq!(decoded, snap);

    let mut restored = rebuild_wall(&decoded);
    assert_eq!(restored.total_available(ORE), 8192);
    assert_eq!(restored.total_available(IRON_NUGGET), 243);
    assert_eq!(restored.total_available(IRON_BLOCK), 3);
    assert_eq!(destroyed_at(&restored, &c_comp), 18);
    assert_eq!(restored.extract_item(IRON_BLOCK, 1), 1);
    assert_eq!(restored.deposit_matching(IRON_NUGGET, 81).stored, 81);
    assert_eq!(restored.total_available(IRON_BLOCK), 3);
}

#[test]
fn full_wiring_codec_rejects_corruption_truncation_and_trailing() {
    let origin = [coord(0), coord(0), coord(0)];
    let mut wall = StorageWall::new(origin).with_range(2);
    wall.connect(
        [coord(1), coord(0), coord(0)],
        WallUnit::Compress(CompressBarrel::new(iron_ladder(), 162)),
    )
    .unwrap();
    wall.connect(
        [coord(2), coord(0), coord(0)],
        bulk_unit(Some(ORE), 12, false, false),
    )
    .unwrap();

    let encoded = encode_wall_snapshot(&WallSnapshot::from_wall(&wall)).unwrap();
    assert_eq!(decode_wall_snapshot(&[]), Err(WallCodecError::Empty));
    let mut bad_ver = encoded.clone();
    bad_ver[0] = WALL_CODEC_VERSION.wrapping_add(1);
    assert_eq!(
        decode_wall_snapshot(&bad_ver),
        Err(WallCodecError::UnsupportedVersion(
            WALL_CODEC_VERSION.wrapping_add(1)
        ))
    );
    let mut trailing = encoded.clone();
    trailing.extend_from_slice(&[0xDE, 0xAD, 0xBE]);
    assert_eq!(
        decode_wall_snapshot(&trailing),
        Err(WallCodecError::TrailingBytes(3))
    );
    for len in 1..encoded.len() {
        assert!(decode_wall_snapshot(&encoded[..len]).is_err());
    }
    // Header(12) + cell(3) + tag(1 at 15) + compress flags(1 at 16)
    let mut bad_tag = encoded.clone();
    bad_tag[15] = 77;
    assert_eq!(
        decode_wall_snapshot(&bad_tag),
        Err(WallCodecError::InvalidUnitTag(77))
    );
    let mut bad_flags = encoded;
    bad_flags[16] = 0b0100_0000;
    assert_eq!(
        decode_wall_snapshot(&bad_flags),
        Err(WallCodecError::InvalidFlags(0b0100_0000))
    );

    let mut bad_ladder = encode_compress_ladder(&iron_ladder()).unwrap();
    let last = bad_ladder.len() - 1;
    bad_ladder[last] ^= 0x01;
    assert_eq!(
        decode_compress_ladder(&bad_ladder),
        Err(WallCodecError::InvalidLadder)
    );
}
