//! 无核心下落体穿过恰好 1 格宽的体素缝隙时不能被棱边托住，须落底停稳。
mod common;

use common::{Yard, FLOOR};
use mw_world::{coord, BlockDef, BlockId, BlockPos, BlockRegistry, HarvestReq, ToolKind, AIR};

fn sand_block(y: &mut Yard) -> BlockId {
    if let Some(id) = y.registry.lookup("base:sand") {
        return id;
    }
    let mut def = BlockDef::solid("base:sand", 0);
    def.harvest = Some(HarvestReq {
        kind: ToolKind::Shovel,
        min_tier: 0,
    });
    def.falling = true;
    let id = y.registry.register(def).unwrap();
    let ground = [y.id("base:grass"), y.id("base:stone"), id];
    y.catalog = mw_fleet::Catalog::read(&y.registry, y.registry.len(), |b| ground.contains(&b));
    id
}

#[test]
fn two_sand_blocks_drop_cleanly_through_one_block_wide_voxel_slot() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let stone = y.id("base:stone");
    let slot_y = coord(FLOOR + 1);
    let start_y = coord(FLOOR + 2);
    // 复现 #3109 的真实地形几何：z = 11 为恰好 1 格宽的空槽，
    // 两侧石头分别在 (29, slot_y, 10)、(30, slot_y, 10) 与 (28, slot_y, 12) 与槽壁共面。
    y.set(BlockPos::new(29, slot_y, 10), stone);
    y.set(BlockPos::new(30, slot_y, 10), stone);
    y.set(BlockPos::new(28, slot_y, 12), stone);
    let left = BlockPos::new(28, start_y, 11);
    let right = BlockPos::new(29, start_y, 11);
    y.set(left, sand);
    y.set(right, sand);

    let key = y
        .fleet
        .loose(
            &mut y.world,
            &mut y.spaces,
            &y.catalog,
            &[(left, sand), (right, sand)],
        )
        .unwrap();
    let free = |b| b == AIR;
    let mut parked = 0;
    for _ in 0..80 {
        y.run(0.1);
        let c = y
            .fleet
            .clear_wrecks(&mut y.world, &mut y.spaces, &y.catalog, &free);
        parked += c.parked.len();
        assert!(c.lost.is_empty(), "落槽不应丢失方块");
        if y.fleet.is_empty() {
            break;
        }
    }
    assert!(y.fleet.is_empty(), "剩余姿态={:?}", y.fleet.pose(key));
    assert_eq!(parked, 1);
    assert_eq!(y.block(28, slot_y, 11), sand);
    assert_eq!(y.block(29, slot_y, 11), sand);
    assert_eq!(y.block(28, start_y, 11), AIR);
    assert_eq!(y.block(29, start_y, 11), AIR);
}

#[test]
fn single_sand_drops_cleanly_through_four_walled_shaft() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let stone = y.id("base:stone");
    let shaft_x = 12;
    let shaft_z = 12;
    for dy in 1..=4 {
        let yy = coord(FLOOR + dy);
        for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            y.set(BlockPos::new(shaft_x + dx, yy, shaft_z + dz), stone);
        }
    }
    let start = BlockPos::new(shaft_x, coord(FLOOR + 5), shaft_z);
    y.set(start, sand);
    y.fleet
        .loose(&mut y.world, &mut y.spaces, &y.catalog, &[(start, sand)])
        .unwrap();
    let free = |b| b == AIR;
    for _ in 0..80 {
        y.run(0.1);
        let c = y
            .fleet
            .clear_wrecks(&mut y.world, &mut y.spaces, &y.catalog, &free);
        assert!(c.lost.is_empty());
        if y.fleet.is_empty() {
            break;
        }
    }
    assert!(y.fleet.is_empty());
    assert_eq!(y.block(shaft_x, FLOOR + 1, shaft_z), sand);
    assert_eq!(y.block(shaft_x, FLOOR + 5, shaft_z), AIR);
}
