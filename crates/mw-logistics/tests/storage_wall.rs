//! 存储墙控制柜、相邻索引、锁格防串料、两阶段溢出销毁与一键入库测试。

use mw_coord::coord;
use mw_logistics::logistics_bulk_barrels::Barrel;
use mw_logistics::storage_wall::{
    CompressBarrel, CompressLadder, DepositReport, InsertOutcome, StorageWall, WallError, WallUnit,
};
use mw_logistics::{Cell, ItemId, Stack};
use std::collections::BTreeMap;

const NUGGET: ItemId = 101;
const INGOT: ItemId = 102;
const BLOCK: ItemId = 103;
const STONE: ItemId = 201;
const LOG: ItemId = 202;
const SAND: ItemId = 203;

fn iron_ladder() -> CompressLadder {
    CompressLadder::triad(NUGGET, INGOT, BLOCK).unwrap()
}

fn bulk_with(item: ItemId, count: u32, lock_open: bool, void_on: bool) -> WallUnit {
    let mut b = Barrel::new();
    b.set_lock_open(lock_open);
    if count > 0 {
        b.insert(item, count);
    }
    if void_on {
        b.fit_void(item).unwrap();
    }
    WallUnit::Bulk(b)
}

#[test]
fn wall_indexes_face_adjacent_units_within_reach() {
    let origin: Cell = [coord(100), coord(64), coord(-20)];
    let mut world = BTreeMap::new();
    world.insert(
        [coord(101), coord(64), coord(-20)],
        bulk_with(STONE, 10, false, false),
    );
    world.insert(
        [coord(102), coord(64), coord(-20)],
        bulk_with(LOG, 5, false, false),
    );
    // 超出 range=2 的单元不应被索引。
    world.insert(
        [coord(103), coord(64), coord(-20)],
        bulk_with(SAND, 7, false, false),
    );
    // 孤立不相邻的单元不应被索引。
    world.insert(
        [coord(100), coord(66), coord(-20)],
        bulk_with(SAND, 3, false, false),
    );

    let mut wall = StorageWall::new(origin).with_range(2);
    assert_eq!(wall.index_adjacent(&world), 2);
    assert_eq!(wall.total_available(STONE), 10);
    assert_eq!(wall.total_available(LOG), 5);
    assert_eq!(wall.total_available(SAND), 0);

    assert_eq!(
        wall.connect(
            [coord(103), coord(64), coord(-20)],
            bulk_with(SAND, 1, false, false),
        ),
        Err(WallError::OutOfRange)
    );
    assert_eq!(
        wall.connect(
            [coord(101), coord(64), coord(-20)],
            bulk_with(SAND, 1, false, false),
        ),
        Err(WallError::AlreadyConnected)
    );
}

#[test]
fn wall_fills_all_matching_room_before_voiding() {
    let mut wall = StorageWall::new([coord(0), coord(0), coord(0)]);
    // 第一只满桶（开启溢出销毁），第二只同类桶还有 10 个空位。
    wall.connect(
        [coord(1), coord(0), coord(0)],
        bulk_with(STONE, 4096, false, true),
    )
    .unwrap();
    wall.connect(
        [coord(2), coord(0), coord(0)],
        bulk_with(STONE, 4086, false, false),
    )
    .unwrap();

    let out = wall.deposit_matching(STONE, 25);
    assert_eq!(
        out,
        InsertOutcome {
            stored: 10,
            voided: 15,
            rejected: 0
        }
    );
    assert_eq!(wall.total_available(STONE), 8192);
    match wall.get(&[coord(1), coord(0), coord(0)]).unwrap() {
        WallUnit::Bulk(b) => assert_eq!(b.destroyed(), 15),
        _ => panic!("expected bulk barrel"),
    }
}

#[test]
fn wall_lock_prevents_empty_barrel_contamination_on_deposit() {
    let mut wall = StorageWall::new([coord(0), coord(0), coord(0)]);
    let mut locked = Barrel::new();
    locked.insert(STONE, 10);
    assert_eq!(
        locked.extract(10),
        Some(Stack {
            item: STONE,
            count: 10
        })
    );
    assert_eq!(locked.kind(), Some(STONE));
    wall.connect([coord(1), coord(0), coord(0)], WallUnit::Bulk(locked))
        .unwrap();

    let mut free = Barrel::new();
    free.set_lock_open(true);
    wall.connect([coord(2), coord(0), coord(0)], WallUnit::Bulk(free))
        .unwrap();

    let report = wall.deposit_inventory(&[
        Stack {
            item: LOG,
            count: 4,
        },
        Stack {
            item: STONE,
            count: 7,
        },
    ]);
    assert_eq!(
        report,
        DepositReport {
            stored: vec![Stack {
                item: STONE,
                count: 7
            }],
            voided: vec![],
            remaining: vec![Stack {
                item: LOG,
                count: 4
            }],
        }
    );
    assert_eq!(wall.total_available(STONE), 7);
    assert_eq!(wall.total_available(LOG), 0);
}

#[test]
fn wall_one_click_deposit_handles_compress_and_bulk_together() {
    let mut wall = StorageWall::new([coord(0), coord(0), coord(0)]);
    wall.connect(
        [coord(1), coord(0), coord(0)],
        WallUnit::Compress(CompressBarrel::new(iron_ladder(), 200)),
    )
    .unwrap();
    wall.connect(
        [coord(2), coord(0), coord(0)],
        bulk_with(STONE, 4090, false, true),
    )
    .unwrap();

    let report = wall.deposit_inventory(&[
        Stack {
            item: BLOCK,
            count: 2,
        },
        Stack {
            item: INGOT,
            count: 3,
        },
        Stack {
            item: NUGGET,
            count: 20,
        },
        Stack {
            item: STONE,
            count: 10,
        },
        Stack {
            item: SAND,
            count: 5,
        },
    ]);
    assert_eq!(
        report,
        DepositReport {
            stored: vec![
                Stack {
                    item: BLOCK,
                    count: 2
                },
                Stack {
                    item: INGOT,
                    count: 3
                },
                Stack {
                    item: NUGGET,
                    count: 11
                },
                Stack {
                    item: STONE,
                    count: 6
                },
            ],
            voided: vec![Stack {
                item: STONE,
                count: 4
            }],
            remaining: vec![
                Stack {
                    item: NUGGET,
                    count: 9
                },
                Stack {
                    item: SAND,
                    count: 5
                },
            ],
        }
    );
    assert_eq!(wall.total_available(NUGGET), 200);
    assert_eq!(wall.total_available(INGOT), 22);
    assert_eq!(wall.total_available(BLOCK), 2);
    assert_eq!(wall.extract_item(INGOT, 5), 5);
    assert_eq!(wall.total_available(NUGGET), 155);
}
