//! 车队端到端回归：经 `Fleet::launch` 的装配方块与经 `Fleet::loose` 的无核心体贴墙/竖井顺滑下落并精准回格。
mod common;

use common::{Yard, FLOOR};
use mw_fleet::Heading;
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
fn launched_assembled_block_drops_smoothly_alongside_wall_and_parks() {
    let mut y = Yard::new();
    let stone = y.id("base:stone");
    let core = y.id("base:vehicle_core");
    // 在 x = 11 搭 5 格高石墙，装配方块从 x = 10、高出墙顶 4 格处齐平贴墙自由落体。
    for dy in 1..=5 {
        y.set(BlockPos::new(11, coord(FLOOR + dy), 10), stone);
    }
    let start = BlockPos::new(10, coord(FLOOR + 9), 10);
    y.set(start, core);
    let key = y.launch(start, Heading::North).unwrap();

    let mut prev_y = start.y as f64;
    let mut max_dx = 0.0f64;
    let mut max_spin = 0.0f64;
    for _ in 0..80 {
        y.run(0.04);
        let p = y.fleet.pose(key).unwrap();
        // 仅在贴墙下落阶段检查无反跳；着地瞬间允许 Rapier 求解器在 1cm 量级内完成落平。
        if prev_y > f64::from(FLOOR + 1) + 0.05 {
            assert!(
                p.at[1] <= prev_y + 1e-3,
                "下落不应反跳：{} -> {}",
                prev_y,
                p.at[1]
            );
        }
        if p.at[1] > f64::from(FLOOR + 2) {
            max_dx = max_dx.max((p.at[0] - start.x as f64).abs());
            let spin = (p.spin[0].powi(2) + p.spin[1].powi(2) + p.spin[2].powi(2)).sqrt();
            max_spin = max_spin.max(spin);
        }
        prev_y = p.at[1];
        if y.fleet.status(key).is_some_and(|s| s.asleep) {
            break;
        }
    }
    assert!(max_dx < 0.02, "贴墙下落横向偏移过高：{max_dx:.4}");
    assert!(max_spin < 0.02, "贴墙下落不应产生翻滚角速度：{max_spin:.4}");
    let settled = y.fleet.pose(key).unwrap();
    assert!(
        (settled.at[1] - f64::from(FLOOR + 1)).abs() < 0.02,
        "应落至地面 y={}，实得 {:?}",
        FLOOR + 1,
        settled.at
    );
    let parked = y.park(key).unwrap();
    assert_eq!(parked, BlockPos::new(10, coord(FLOOR + 1), 10));
    assert_eq!(y.block(10, FLOOR + 1, 10), core);
}

#[test]
fn launched_assembled_block_falls_through_four_walled_shaft() {
    let mut y = Yard::new();
    let stone = y.id("base:stone");
    let core = y.id("base:vehicle_core");
    let (sx, sz) = (15, 15);
    for dy in 1..=4 {
        let yy = coord(FLOOR + dy);
        for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            y.set(BlockPos::new(sx + dx, yy, sz + dz), stone);
        }
    }
    let start = BlockPos::new(sx, coord(FLOOR + 7), sz);
    y.set(start, core);
    let key = y.launch(start, Heading::North).unwrap();
    for _ in 0..80 {
        y.run(0.05);
        if y.fleet.status(key).is_some_and(|s| s.asleep) {
            break;
        }
    }
    let settled = y.fleet.pose(key).unwrap();
    assert!(
        (settled.at[1] - f64::from(FLOOR + 1)).abs() < 0.02,
        "装配体穿过四壁 1 格竖井应落底，实得 {:?}",
        settled.at
    );
    let parked = y.park(key).unwrap();
    assert_eq!(parked, BlockPos::new(sx, coord(FLOOR + 1), sz));
    assert_eq!(y.block(sx, FLOOR + 1, sz), core);
}

#[test]
fn loose_sand_drops_without_inset_sinking_in_slot_and_along_wall() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let stone = y.id("base:stone");
    for dy in 1..=5 {
        y.set(BlockPos::new(21, coord(FLOOR + dy), 10), stone);
    }
    let start = BlockPos::new(20, coord(FLOOR + 8), 10);
    y.set(start, sand);
    let key = y
        .fleet
        .loose(&mut y.world, &mut y.spaces, &y.catalog, &[(start, sand)])
        .unwrap();
    for _ in 0..80 {
        y.run(0.05);
        if y.fleet.status(key).is_some_and(|s| s.asleep) {
            break;
        }
    }
    let settled = y.fleet.pose(key).unwrap();
    // 精确 1.0 Voxels 碰撞体不应出现旧 LOOSE_INSET = 0.01 的沉陷。
    assert!(
        (settled.at[1] - f64::from(FLOOR + 1)).abs() < 0.005,
        "落底高度不应沉陷：{:?}",
        settled.at
    );
    let free = |b| b == AIR;
    let cleared = y
        .fleet
        .clear_wrecks(&mut y.world, &mut y.spaces, &y.catalog, &free);
    assert!(cleared.lost.is_empty());
    assert_eq!(cleared.parked.len(), 1);
    assert_eq!(y.block(20, FLOOR + 1, 10), sand);
}
