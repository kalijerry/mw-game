//! 无核心下落体配额隔离（不被载具残骸挤占）、快速停稳回收与非整格阻挡防漂移回归测试。
mod common;

use common::{Yard, FLOOR};
use mw_fleet::{Heading, Stop, LOOSE_MOST};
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
fn vehicle_wrecks_do_not_consume_loose_quota() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let wood = y.id("base:planks");
    let core = BlockPos::new(-24, coord(FLOOR + 3), -24);
    y.set(core, y.id("base:vehicle_core"));
    y.set(core.offset([1, 0, 0]), wood);
    let car = y.launch(core, Heading::North).unwrap();
    // 删掉核心使其成为无核心载具残骸（`core.is_none() && !loose`）。
    let core_in_space = y.fleet.core(car).unwrap();
    y.spaces.get_mut(car).unwrap().set(core_in_space, AIR);
    y.fleet
        .edited(&mut y.spaces, &y.catalog, car, core_in_space);
    assert_eq!(y.fleet.core(car), None);

    // 即使存在未清理的载具残骸，仍可完整创建 LOOSE_MOST 个无核心下落体。
    for i in 0..LOOSE_MOST {
        let p = BlockPos::new(
            coord((i as i32 % 16) * 2 - 16),
            coord(FLOOR + 10),
            coord((i as i32 / 16) * 2 - 4),
        );
        y.set(p, sand);
        y.fleet
            .loose(&mut y.world, &mut y.spaces, &y.catalog, &[(p, sand)])
            .expect("载具残骸不得挤占无核心下落体配额");
    }
    let extra = BlockPos::new(22, coord(FLOOR + 10), 22);
    y.set(extra, sand);
    assert_eq!(
        y.fleet
            .loose(&mut y.world, &mut y.spaces, &y.catalog, &[(extra, sand)]),
        Err(Stop::Busy)
    );
}

#[test]
fn single_torch_at_landing_breaks_loose_sand_without_drifting_or_overwriting() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let torch = y.id("base:torch");
    let spot = BlockPos::new(4, coord(FLOOR + 1), 4);
    let start = BlockPos::new(4, coord(FLOOR + 6), 4);
    // 仅在正落点放一根火把，四周全空气。
    y.set(spot, torch);
    y.set(start, sand);
    let key = y
        .fleet
        .loose(&mut y.world, &mut y.spaces, &y.catalog, &[(start, sand)])
        .unwrap();

    for _ in 0..40 {
        y.run(0.05);
        if y.fleet.wrecks().contains(&key) {
            break;
        }
    }
    assert!(
        y.fleet.wrecks().contains(&key),
        "沙块应在落地后迅速停稳休眠"
    );
    // 即便宿主传入类似 fluid::replaceable（对火把返回 true）的放行回调，
    // 无核心下落体仍只允许落入空气/液体且不漂移，直接转成 Lost 并保留火把。
    let permissive = |b: BlockId| !y.registry.is_solid(b);
    let cleared = y
        .fleet
        .clear_wrecks(&mut y.world, &mut y.spaces, &y.catalog, &permissive);
    assert!(cleared.parked.is_empty(), "落到火把上不得漂移放回世界");
    assert_eq!(cleared.lost.len(), 1);
    assert_eq!(cleared.lost[0].block, sand);
    assert_eq!(y.block(4, FLOOR + 1, 4), torch, "原火把应完好保留");
    for dx in -1..=1 {
        for dz in -1..=1 {
            for dy in 1..=3 {
                if (dx, dy, dz) == (0, 1, 0) {
                    continue;
                }
                assert_ne!(
                    y.block(4 + dx, FLOOR + dy, 4 + dz),
                    sand,
                    "沙块不得漂移到邻格 ({dx}, {dy}, {dz})"
                );
            }
        }
    }
}

#[test]
fn loose_sand_sleeps_promptly_after_landing() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let start = BlockPos::new(6, coord(FLOOR + 2), 6);
    y.set(start, sand);
    let key = y
        .fleet
        .loose(&mut y.world, &mut y.spaces, &y.catalog, &[(start, sand)])
        .unwrap();
    // 1 格高下落约 0.32 s + 休眠等待 0.15 s，总计应在 0.65 s 内进入 wrecks。
    let mut settled_ms = None;
    for step in 1..=15 {
        y.run(0.05);
        if y.fleet.wrecks().contains(&key) {
            settled_ms = Some(step * 50);
            break;
        }
    }
    assert!(
        settled_ms.is_some_and(|ms| ms <= 650),
        "无核心下落体落地后应迅速休眠释放配额，实测 {settled_ms:?} ms"
    );
}

#[test]
fn locked_cell_returns_stop_locked_without_touching_world() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let locked = BlockPos::new(8, coord(FLOOR + 6), 8);
    y.set(locked, sand);
    y.world.set_edit_check(move |p| p != locked);
    assert_eq!(
        y.fleet
            .loose(&mut y.world, &mut y.spaces, &y.catalog, &[(locked, sand)]),
        Err(Stop::Locked(locked))
    );
    assert_eq!(y.block(8, FLOOR + 6, 8), sand, "受锁失败不得改动世界");
    assert!(y.fleet.is_empty());
}
