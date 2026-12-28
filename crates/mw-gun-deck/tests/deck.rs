//! 认炮塔、远处载具开火命中和打掉的格子。

use mw_gun_deck::*;
use mw_gunnery::*;
use mw_space_store::Space;
use mw_world::{BlockDef, BlockId, BlockPos, Coord, Registry};

const FAR: Coord = 1000;

fn table() -> (Registry, [BlockId; 4]) {
    let mut registry = Registry::new();
    let ids = [
        "base:gun_ring_light",
        "base:gun_barrel",
        "base:gun_loader",
        "base:gun_ring_heavy",
    ]
    .map(|name| {
        let def: BlockDef = registry
            .texture_slots()
            .solid(name, mw_world::TextureLayout::Cube)
            .unwrap();
        registry.register(def).unwrap()
    });
    (registry, ids)
}

fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(
        FAR + Coord::from(x),
        64 + Coord::from(y),
        Coord::from(z) - FAR,
    )
}

/// 一门朝 `+x` 的三节轻炮，座圈在 `(0, 1, 0)`。
fn gunboat() -> (Registry, Space) {
    let (registry, [ring, barrel, loader, _]) = table();
    let mut space = Space::default();
    space.set(at(0, 0, 0), loader);
    space.set(at(0, 1, 0), ring);
    for k in 1..=3 {
        space.set(at(k, 2, 0), barrel);
    }
    (registry, space)
}

#[test]
fn finds_the_turret_and_only_when_it_is_whole() {
    let (registry, mut space) = gunboat();
    let blocks = GunBlocks::read(&registry).unwrap();
    let found = turrets(&space, &blocks, at(0, 0, 0));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].ring, at(0, 1, 0));
    assert_eq!(found[0].mount.barrel(), 3);
    space.set(at(0, 0, 0), mw_world::AIR);
    assert!(turrets(&space, &blocks, at(0, 0, 0)).is_empty());
}

#[test]
fn a_shot_between_far_craft_breaks_the_cells_it_hits() {
    let (registry, space) = gunboat();
    let blocks = GunBlocks::read(&registry).unwrap();
    let origin = at(0, 0, 0);
    let mount = turrets(&space, &blocks, origin)[0].mount;
    let mut wall = Space::default();
    let stone = space.get(at(0, 0, 0));
    for x in 40..43 {
        for y in -5..6 {
            for z in -3..4 {
                wall.set(at(x, y, z), stone);
            }
        }
    }
    let sea = Pose {
        at: [1.0e11, 0.0, -1.0e11],
        ..Pose::REST
    };
    let ship = CraftHull::new(1, &space, origin, sea, 0);
    let target = CraftHull::new(2, &wall, at(40, 0, 0), sea, 0);
    let empty = mw_world::World::default();
    let land = Land {
        world: &empty,
        registry: &registry,
    };
    let round = Round {
        caliber: Caliber::Light,
        ammo: Ammo::Ap,
    };
    let mut guns = Gunnery::new();
    guns.add_turret(TurretId(1), ship.id(), mount).unwrap();
    guns.supply(ship.id(), round, 1);
    guns.load(TurretId(1), Ammo::Ap).unwrap();
    guns.advance_to(4000, &land, &[&ship, &target]);
    guns.fire(TurretId(1), &ship).unwrap();
    let events = guns.advance_to(8000, &land, &[&ship, &target]);
    let [Event::Hit { cell, impact, .. }] = events[..] else {
        panic!("{events:?}");
    };
    assert_eq!(cell[0], 0);
    let broken = broken_cells(&target, cell, &impact);
    assert_eq!(broken.len(), 1, "{broken:?}");
    assert_eq!(broken[0], cell);
    assert_eq!(target.cell(cell).x, FAR + 40);
}
