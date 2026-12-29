//! 粘液块/蜂蜜块粘附规划单元测试。

use super::*;
use crate::{plan_sticky_piston_push, StickyKind, PISTON_PUSH_LIMIT};
use mw_coord::Coord;
use std::collections::BTreeMap;

const STONE: u32 = 1;
const SLIME: u32 = 2;
const HONEY: u32 = 3;
const OBSIDIAN: u32 = 99;

fn c(x: Coord, y: Coord, z: Coord) -> Cell {
    [x, y, z]
}

fn kind_of(id: u32) -> StickyKind {
    match id {
        SLIME => StickyKind::Slime,
        HONEY => StickyKind::Honey,
        _ => StickyKind::None,
    }
}

fn movable(id: u32) -> bool {
    id != OBSIDIAN
}

#[test]
fn slime_and_honey_do_not_stick_to_each_other() {
    let mut world = BTreeMap::new();
    world.insert(c(1, 0, 0), SLIME);
    world.insert(c(1, 0, 1), HONEY);
    world.insert(c(1, 0, -1), STONE);
    world.insert(c(1, 0, -2), STONE); // 非粘性方块不继续传播粘性

    let plan = plan_sticky_piston_push(
        c(0, 0, 0),
        0,
        true,
        true,
        false,
        |p| world.get(&p).copied(),
        movable,
        kind_of,
    )
    .unwrap()
    .unwrap();

    let moved: Vec<Cell> = plan.moves.iter().map(|m| m.from).collect();
    assert_eq!(moved, vec![c(1, 0, -1), c(1, 0, 0)]);
    assert!(!moved.contains(&c(1, 0, 1)));
    assert!(!moved.contains(&c(1, 0, -2)));

    // 反向测试蜂蜜轨道不会带走相邻粘液块。
    let mut honey_world = BTreeMap::new();
    honey_world.insert(c(1, 0, 0), HONEY);
    honey_world.insert(c(1, 0, 1), HONEY);
    honey_world.insert(c(1, 0, -1), SLIME);
    let plan2 = plan_sticky_piston_push(
        c(0, 0, 0),
        0,
        true,
        true,
        false,
        |p| honey_world.get(&p).copied(),
        movable,
        kind_of,
    )
    .unwrap()
    .unwrap();
    let moved2: Vec<Cell> = plan2.moves.iter().map(|m| m.from).collect();
    assert_eq!(moved2, vec![c(1, 0, 0), c(1, 0, 1)]);
}

#[test]
fn side_immovable_does_not_block_but_front_immovable_does() {
    let mut world = BTreeMap::new();
    world.insert(c(1, 0, 0), SLIME);
    world.insert(c(1, 1, 0), OBSIDIAN);
    world.insert(c(1, -1, 0), STONE);

    let ok = plan_sticky_piston_push(
        c(0, 0, 0),
        0,
        false,
        true,
        false,
        |p| world.get(&p).copied(),
        movable,
        kind_of,
    )
    .unwrap()
    .unwrap();
    assert_eq!(ok.moves.len(), 2);

    // 被粘液带动的侧块正前方有不可推动方块时拒绝。
    world.insert(c(2, -1, 0), OBSIDIAN);
    let err = plan_sticky_piston_push(
        c(0, 0, 0),
        0,
        false,
        true,
        false,
        |p| world.get(&p).copied(),
        movable,
        kind_of,
    )
    .unwrap_err();
    assert_eq!(
        err,
        PistonReject::ImmovableBlock {
            cell: c(2, -1, 0),
            block_id: OBSIDIAN
        }
    );
}

#[test]
fn sticky_retract_pulls_group_and_respects_back_obstacle() {
    let mut world = BTreeMap::new();
    world.insert(c(2, 0, 0), SLIME);
    world.insert(c(2, 1, 0), STONE);
    world.insert(c(3, 0, 0), SLIME);
    world.insert(c(2, 0, 1), HONEY);

    let plan = plan_sticky_piston_push(
        c(0, 0, 0),
        0,
        true,
        false,
        true,
        |p| world.get(&p).copied(),
        movable,
        kind_of,
    )
    .unwrap()
    .unwrap();
    assert_eq!(plan.action, PistonAction::Retract);
    // 沿 -x 移动，因此 x=2（最靠 -x）必须排在 x=3 之前。
    assert_eq!(
        plan.moves,
        vec![
            PistonMove {
                from: c(2, 0, 0),
                to: c(1, 0, 0),
                block_id: SLIME
            },
            PistonMove {
                from: c(2, 1, 0),
                to: c(1, 1, 0),
                block_id: STONE
            },
            PistonMove {
                from: c(3, 0, 0),
                to: c(2, 0, 0),
                block_id: SLIME
            },
        ]
    );

    // 侧挂块拉回路径被不可推动方块挡住时，活塞空收回而不卡死。
    world.insert(c(1, 1, 0), OBSIDIAN);
    let safe_retract = plan_sticky_piston_push(
        c(0, 0, 0),
        0,
        true,
        false,
        true,
        |p| world.get(&p).copied(),
        movable,
        kind_of,
    )
    .unwrap()
    .unwrap();
    assert!(safe_retract.moves.is_empty());
}

#[test]
fn sticky_push_limit_and_large_64bit_coords() {
    let base: Coord = 1 << 45;
    let mut world = BTreeMap::new();
    for i in 0..(PISTON_PUSH_LIMIT as i64) {
        world.insert(c(base + 1, base + i, -base), SLIME);
    }
    let ok = plan_sticky_piston_push(
        c(base, base, -base),
        0,
        true,
        true,
        false,
        |p| world.get(&p).copied(),
        movable,
        kind_of,
    )
    .unwrap()
    .unwrap();
    assert_eq!(ok.moves.len(), PISTON_PUSH_LIMIT);

    world.insert(c(base + 1, base + PISTON_PUSH_LIMIT as i64, -base), STONE);
    let err = plan_sticky_piston_push(
        c(base, base, -base),
        0,
        true,
        true,
        false,
        |p| world.get(&p).copied(),
        movable,
        kind_of,
    )
    .unwrap_err();
    assert_eq!(
        err,
        PistonReject::PushLimitExceeded {
            count: PISTON_PUSH_LIMIT + 1
        }
    );
}
