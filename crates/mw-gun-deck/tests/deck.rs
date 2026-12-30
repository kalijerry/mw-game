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

fn at(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(FAR + x, 64 + y, z - FAR)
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

#[test]
fn cached_inclusive_bounds_and_preview_match_a_moving_turret() {
    let (registry, space) = gunboat();
    let blocks = GunBlocks::read(&registry).unwrap();
    let origin = BlockPos::new(0, 0, 0);
    let seat = turrets(&space, &blocks, origin)[0];
    let pose = Pose {
        at: [20.0, 16.0, -22.0],
        velocity: [1.0, 0.0, -2.0],
        spin: [0.0, 0.04, 0.0],
        ..Pose::REST
    };
    let bounds = ([1000, 64, -1000], [1003, 66, -1000]);
    let ship = CraftHull::cached(2, &space, pose, 0, bounds);
    assert_eq!(
        ship.bounds(),
        CraftHull::new(2, &space, origin, pose, 0).bounds()
    );
    let state = GunState {
        space: 2,
        ring: [FAR, 65, -FAR],
        barrel: 3,
        yaw: 3000,
        pitch: -2500,
        ..GunState::default()
    };
    let launch = state.launch(pose).unwrap();
    assert!(GunState { barrel: 1, ..state }.launch(pose).is_none());
    let mut guns = Gunnery::new();
    let id = TurretId(1);
    guns.add_turret(id, ship.id(), seat.mount).unwrap();
    guns.aim(id, state.yaw, state.pitch).unwrap();
    let round = Round {
        caliber: Caliber::Light,
        ammo: Ammo::Ap,
    };
    guns.supply(ship.id(), round, 1);
    guns.load(id, round.ammo).unwrap();
    let empty = mw_world::World::default();
    let land = Land {
        world: &empty,
        registry: &registry,
    };
    guns.advance_to(4000, &land, &[&ship]);
    let current = CraftHull::cached(2, &space, pose, guns.step(), bounds);
    guns.fire(id, &current).unwrap();
    let (_, _, actual) = guns.shells().next().unwrap();
    assert_eq!(actual.at.cell, launch.at.cell);
    for a in 0..3 {
        assert!((actual.velocity[a] - launch.velocity[a]).abs() < 1e-10);
        assert!((actual.at.off[a] - launch.at.off[a]).abs() < 1e-10);
    }
}

#[test]
fn underwater_ap_pierces_an_unarmored_wall_after_splash() {
    use mw_world::{Chunk, ChunkPos};
    let (mut registry, [_, barrel, loader, ring]) = table();
    // 简化方块表也按液体分类识别水，不依赖具体的液位编号。
    let mut water = BlockDef::solid("base:water", 0);
    water.solid = false;
    water.liquid = true;
    let water = registry.register(water).unwrap();
    let mut world = mw_world::World::default();
    for x in 0..=2 {
        world.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::filled(water));
    }
    let land = Land {
        world: &world,
        registry: &registry,
    };
    assert_eq!(land.medium([15, 15, 0]), Medium::Water);
    let mut ship = Space::default();
    let origin = BlockPos::new(0, 0, 0);
    ship.set(origin, loader);
    ship.set(BlockPos::new(0, 1, 0), ring);
    for x in 1..=4 {
        ship.set(BlockPos::new(x, 2, 0), barrel);
    }
    let mut wall = Space::default();
    wall.set(origin, loader);
    let mut guns = Gunnery::new();
    let gun = TurretId(4);
    let blocks = GunBlocks::read(&registry).unwrap();
    let mount = turrets(&ship, &blocks, origin)[0].mount;
    let pose = |at| Pose { at, ..Pose::REST };
    let boat = CraftHull::new(1, &ship, origin, pose([0., 15., 0.]), 0);
    let target = CraftHull::new(2, &wall, origin, pose([23., 15., 0.]), 0);
    let round = Round {
        caliber: Caliber::Heavy,
        ammo: Ammo::Ap,
    };
    guns.add_turret(gun, boat.id(), mount).unwrap();
    guns.supply(boat.id(), round, 1);
    guns.load(gun, Ammo::Ap).unwrap();
    guns.aim(gun, 0, -5000).unwrap();
    guns.advance_to(12000, &land, &[&boat, &target]);
    guns.fire(gun, &boat).unwrap();
    let events = guns.advance_to(13000, &land, &[&boat, &target]);
    let [Event::Splash { shell, .. }, Event::Hit {
        shell: next,
        hull,
        cell,
        impact,
        ..
    }] = events[..]
    else {
        panic!("{events:?}")
    };
    assert_eq!(shell, next);
    assert_eq!(hull, target.id());
    assert_eq!(broken_cells(&target, cell, &impact), vec![[0, 0, 0]]);
    assert_eq!(guns.tally(round).spent, 1);
}

#[test]
fn armor_stops_direct_removal_even_when_the_shell_can_break_several_cells() {
    let (_, [block, ..]) = table();
    let mut wall = Space::default();
    for x in 0..4 {
        wall.set(at(x, 0, 0), block);
    }
    let target = CraftHull::new(2, &wall, at(0, 0, 0), Pose::REST, 0);
    let shot = ShellImpact {
        kind: ShellKind::Ap,
        ray_origin: [-0.01, 0.5, 0.5],
        ray_dir: [1.0, 0.0, 0.0],
        impulse_mag: 70.0,
        penetration: 2.4,
        blast_radius: 0.0,
        contact_duration_s: 0.01,
    };
    let plain = hull_damage(&target, [0; 3], shot, |_| false);
    assert_eq!(plain.debris.len(), 4);
    assert_eq!(plain.plate, None);

    let mixed = hull_damage(&target, [0; 3], shot, |p| p[0] == 1);
    assert_eq!(mixed.debris, [[0; 3]]);
    let (cell, load) = mixed.plate.unwrap();
    assert_eq!(cell, [1, 0, 0]);
    assert!((load.penetration - 1.95).abs() < 1e-5);
    assert_eq!(load.ray_origin, shot.ray_origin);
    assert_eq!(load.ray_dir, shot.ray_dir);
    let light = ShellImpact {
        penetration: 0.8,
        ..shot
    };
    let partial = hull_damage(&target, [0; 3], light, |p| p[0] == 1);
    assert_eq!(partial.debris, [[0; 3]]);
    assert!((partial.plate.unwrap().1.penetration - 0.35).abs() < 1e-5);
    let spent = ShellImpact {
        penetration: 0.45,
        ..shot
    };
    assert!(hull_damage(&target, [0; 3], spent, |p| p[0] == 1)
        .plate
        .is_none());
    let weak = ShellImpact {
        penetration: 0.1,
        ..shot
    };
    let direct = hull_damage(&target, [0; 3], weak, |_| true);
    assert!(direct.debris.is_empty());
    assert_eq!(direct.plate, Some(([0; 3], weak)));
}

#[test]
fn blast_only_passes_the_struck_plate_to_armor_once() {
    let (_, [block, ..]) = table();
    let mut wall = Space::default();
    for x in -1..=1 {
        wall.set(at(x, 0, 0), block);
    }
    let target = CraftHull::new(2, &wall, at(0, 0, 0), Pose::REST, 0);
    let shot = ShellImpact {
        kind: ShellKind::He,
        ray_origin: [0.5, 0.5, -0.01],
        ray_dir: [0.0, 0.0, 1.0],
        impulse_mag: 25.0,
        penetration: 0.2,
        blast_radius: 1.5,
        contact_duration_s: 0.02,
    };
    let direct = hull_damage(&target, [0; 3], shot, |p| p[0] >= 0);
    assert_eq!(direct.debris, [[-1, 0, 0]]);
    assert_eq!(direct.plate, Some(([0; 3], shot)));
    let adjacent = hull_damage(&target, [0; 3], shot, |p| p[0] != 0);
    assert_eq!(adjacent.debris, [[0; 3]]);
    assert_eq!(adjacent.plate, None);
}
