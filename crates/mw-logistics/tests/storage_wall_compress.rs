//! 压缩桶（粒/锭/块双向无损换算、溢出销毁与 ItemStore 接口）测试。
//! 所有期望值按 1 粒 / 9 粒=1 锭 / 81 粒=1 块独立手算。

use mw_logistics::storage_wall::{CompressBarrel, CompressLadder, InsertOutcome};
use mw_logistics::store::ItemStore;
use mw_logistics::{ItemId, Stack};

const NUGGET: ItemId = 101;
const INGOT: ItemId = 102;
const BLOCK: ItemId = 103;
const STONE: ItemId = 201;

fn iron_ladder() -> CompressLadder {
    CompressLadder::triad(NUGGET, INGOT, BLOCK).unwrap()
}

#[test]
fn ladder_rejects_invalid_and_non_lossless_definitions() {
    assert!(CompressLadder::triad(1, 1, 3).is_none());
    assert!(CompressLadder::new(vec![(1, 1)]).is_none());
    assert!(CompressLadder::new(vec![(1, 2), (2, 18)]).is_none());
    assert!(CompressLadder::new(vec![(1, 1), (2, 4), (3, 10)]).is_none());
    assert!(CompressLadder::new(vec![(1, 1), (2, 9), (1, 81)]).is_none());
    let l = CompressLadder::new(vec![(1, 1), (2, 4), (3, 16)]).unwrap();
    assert_eq!(l.base_item(), 1);
    assert_eq!(l.unit_of(3), Some(16));
    assert_eq!(l.unit_of(99), None);
}

#[test]
fn compress_barrel_round_trips_nugget_ingot_block_losslessly() {
    // 容量 1000 粒。存入 2 块(162) + 5 锭(45) + 7 粒(7) = 214 粒。
    let mut cb = CompressBarrel::new(iron_ladder(), 1000);
    assert_eq!(
        cb.insert(BLOCK, 2),
        InsertOutcome {
            stored: 2,
            voided: 0,
            rejected: 0
        }
    );
    assert_eq!(cb.insert(INGOT, 5).stored, 5);
    assert_eq!(cb.insert(NUGGET, 7).stored, 7);
    assert_eq!(cb.total(), 214);
    // 214 / 81 = 2 余 52；214 / 9 = 23 余 7。
    assert_eq!(cb.shown(), vec![(NUGGET, 214), (INGOT, 23), (BLOCK, 2)]);

    // 按块取出 1 块(-81) -> 133 粒；按锭取出 10 锭(-90) -> 43 粒。
    assert_eq!(cb.extract(BLOCK, 1), 1);
    assert_eq!(cb.total(), 133);
    assert_eq!(cb.extract(INGOT, 10), 10);
    assert_eq!(cb.total(), 43);
    // 43 粒不够再取整块。
    assert_eq!(cb.extract(BLOCK, 1), 0);
    assert_eq!(cb.extract(NUGGET, 43), 43);
    assert_eq!(cb.total(), 0);
    // 非本阶梯物品被拒绝。
    assert_eq!(
        cb.insert(STONE, 5),
        InsertOutcome {
            stored: 0,
            voided: 0,
            rejected: 5
        }
    );
}

#[test]
fn compress_barrel_overflow_void_keeps_existing_stock() {
    // 容量 100 粒，先存 1 块(81)，余 19 粒。
    let mut cb = CompressBarrel::new(iron_ladder(), 100).with_void_overflow(true);
    assert_eq!(cb.insert(BLOCK, 1).stored, 1);
    // 再来 3 锭(27)：能存 2 锭(18)，余 1 锭(9) 被销毁，总量 99 粒。
    assert_eq!(
        cb.insert(INGOT, 3),
        InsertOutcome {
            stored: 2,
            voided: 1,
            rejected: 0
        }
    );
    assert_eq!(cb.total(), 99);
    assert_eq!(cb.destroyed(), 9);
    // 已有库存不会因溢出销毁而减少；外来物品不被吞掉。
    assert_eq!(cb.insert(STONE, 10).rejected, 10);
    assert_eq!(cb.destroyed(), 9);
    assert_eq!(cb.total(), 99);
}

#[test]
fn compress_barrel_respects_item_store_trait() {
    let mut cb = CompressBarrel::new(iron_ladder(), 500);
    assert_eq!(
        cb.give(Stack {
            item: BLOCK,
            count: 2
        }),
        2
    );
    assert_eq!(cb.held(INGOT), Some(18));
    assert_eq!(cb.held(NUGGET), Some(162));
    assert_eq!(cb.fill_level(), Some((162, 500)));
    assert_eq!(
        cb.peek(&|i| i == BLOCK),
        Some(Stack {
            item: BLOCK,
            count: 2
        })
    );
    assert_eq!(
        cb.take(1, &|i| i == BLOCK),
        Some(Stack {
            item: BLOCK,
            count: 1
        })
    );
    assert_eq!(cb.total(), 81);
}
