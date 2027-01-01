//! 舰炮挂载、炮塔识别、姿态预画、地形分类与损伤分流跨模块联调测试。

use mw_gun_deck::*;
use mw_gunnery::*;
use mw_space_store::Space;
use mw_world::{
    BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, FluidClass, FluidSpec,
    LocalPos, Registry, TextureLayout, AIR,
};

const FAR: Coord = 1000;
const HUGE: Coord = 1_000_000_000_000;

fn setup() -> (Registry, [BlockId; 7]) {
    let mut reg = Registry::new();
    let mut s = |n| {
        let d = reg.texture_slots().solid(n, TextureLayout::Cube).unwrap();
        reg.register(d).unwrap()
    };
    let (l, h) = (s("base:gun_ring_light"), s("base:gun_ring_heavy"));
    let (b, d, st) = (s("base:gun_barrel"), s("base:gun_loader"), s("base:stone"));
    let mut mist = BlockDef::solid("base:mist", 0);
    mist.solid = false;
    let mist = reg.register(mist).unwrap();
    reg.register_fluid(FluidSpec {
        name: "base:lava".into(),
        texture: 0,
        class: FluidClass::Lava,
        max_flow: 3,
        tick_interval: 10,
        infinite: false,
        translucent: false,
        emission: 15,
        light_filter: 0,
    })
    .unwrap();
    let lava = reg.lookup("base:lava").unwrap();
    (reg, [l, h, b, d, st, mist, lava])
}

fn pos(dx: Coord, dy: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(FAR + dx, 64 + dy, -FAR + dz)
}

fn place(
    sp: &mut Space,
    ring: BlockPos,
    ids: &[BlockId; 7],
    heavy: bool,
    dir: (Coord, Coord),
    len: Coord,
) {
    sp.set(ring.offset([0, -1, 0]), ids[3]);
    sp.set(ring, if heavy { ids[1] } else { ids[0] });
    for k in 1..=len {
        let c = BlockPos::new(ring.x + dir.0 * k, ring.y + 1, ring.z + dir.1 * k);
        sp.set(c, ids[2]);
    }
}

#[test]
fn gun_blocks_and_turret_sorting_reject_invalid_mounts() {
    let mut partial = Registry::new();
    for name in ["base:gun_ring_light", "base:gun_barrel", "base:gun_loader"] {
        let d = partial
            .texture_slots()
            .solid(name, TextureLayout::Cube)
            .unwrap();
        partial.register(d).unwrap();
    }
    assert!(GunBlocks::read(&partial).is_none());

    let (reg, ids) = setup();
    let blocks = GunBlocks::read(&reg).unwrap();
    assert_eq!(blocks.ring(ids[0]), Some(Caliber::Light));
    assert_eq!(blocks.ring(ids[1]), Some(Caliber::Heavy));
    for other in [ids[2], ids[3], ids[4], AIR] {
        assert_eq!(blocks.ring(other), None);
    }

    let mut sp = Space::default();
    let (l_ring, h_ring) = (pos(5, 1, 0), pos(-4, 1, 2));
    place(&mut sp, l_ring, &ids, false, (0, 1), 3);
    place(&mut sp, h_ring, &ids, true, (-1, 0), 4);
    place(&mut sp, pos(0, 1, 20), &ids, true, (1, 0), 11);
    let fork = pos(0, 1, -20);
    place(&mut sp, fork, &ids, false, (1, 0), 2);
    sp.set(fork.offset([0, 1, 1]), ids[2]);

    let first = turrets(&sp, &blocks, pos(0, 0, 0));
    assert_eq!(first, turrets(&sp, &blocks, pos(0, 0, 0)));
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].ring, h_ring);
    assert_eq!(first[0].mount.caliber(), Caliber::Heavy);
    assert_eq!(first[0].mount.facing(), Facing::NegX);
    assert_eq!(first[0].mount.pivot(), [-3.5, 2.5, 2.5]);
    assert!(first[0].mount.owns([-4, 1, 2]));
    assert_eq!(first[1].ring, l_ring);
    assert_eq!(first[1].mount.facing(), Facing::PosZ);
    assert_eq!(first[1].mount.barrel(), 3);
    assert_eq!(first[1].mount.pivot(), [5.5, 2.5, 0.5]);
}

#[test]
fn gun_state_launch_checks_limits_and_matches_heavy_fire() {
    let (reg, ids) = setup();
    let blocks = GunBlocks::read(&reg).unwrap();
    let spec = Caliber::Heavy.spec();
    let base = GunState {
        space: 7,
        ring: [FAR, 65, -FAR],
        breech: 1,
        heavy: true,
        facing: Facing::PosX.yaw(),
        barrel: 4,
        ..GunState::default()
    };
    let pose = Pose {
        at: [10., 2., -6.],
        velocity: [1.5, 0., -0.5],
        spin: [0., 0.02, 0.],
        ..Pose::REST
    };
    for f in [Facing::PosX, Facing::PosZ, Facing::NegX, Facing::NegZ] {
        assert!(GunState {
            facing: f.yaw(),
            ..base
        }
        .launch(pose)
        .is_some());
    }
    for (yaw, pitch) in [
        (-spec.half_arc, spec.min_pitch),
        (spec.half_arc, spec.max_pitch),
    ] {
        assert!(GunState { yaw, pitch, ..base }.launch(pose).is_some());
    }
    let bad_states = [
        (45_000, 0, 0, 4),
        (0, spec.half_arc + 1, 0, 4),
        (0, -spec.half_arc - 1, 0, 4),
        (0, 0, spec.min_pitch - 1, 4),
        (0, 0, spec.max_pitch + 1, 4),
        (0, 0, 0, spec.min_barrel - 1),
        (0, 0, 0, spec.max_barrel + 1),
    ];
    for (facing, yaw, pitch, barrel) in bad_states {
        let s = GunState {
            facing,
            yaw,
            pitch,
            barrel,
            ..base
        };
        assert!(s.launch(pose).is_none());
    }

    let mut sp = Space::default();
    place(&mut sp, pos(0, 1, 0), &ids, true, (1, 0), 4);
    let zero = BlockPos::new(0, 0, 0);
    let seat = turrets(&sp, &blocks, zero)[0];
    let aimed = GunState {
        yaw: 4_000,
        pitch: 2_500,
        ..base
    };
    let preview = aimed.launch(pose).unwrap();
    let ship = CraftHull::new(7, &sp, zero, pose, 0);
    let empty = mw_world::World::default();
    let land = Land {
        world: &empty,
        registry: &reg,
    };
    let mut guns = Gunnery::new();
    let id = TurretId(9);
    guns.add_turret(id, ship.id(), seat.mount).unwrap();
    guns.supply(
        ship.id(),
        Round {
            caliber: Caliber::Heavy,
            ammo: Ammo::Ap,
        },
        1,
    );
    guns.load(id, Ammo::Ap).unwrap();
    guns.aim(id, aimed.yaw, aimed.pitch).unwrap();
    guns.advance_to(12_000, &land, &[&ship]);
    let cur = CraftHull::new(7, &sp, zero, pose, guns.step());
    guns.fire(id, &cur).unwrap();
    let (_, _, actual) = guns.shells().next().unwrap();
    assert_eq!(actual.at.cell, preview.at.cell);
    for a in 0..3 {
        assert!((actual.velocity[a] - preview.velocity[a]).abs() < 1e-10);
        assert!((actual.at.off[a] - preview.at.off[a]).abs() < 1e-10);
    }
}

#[test]
fn craft_hull_extrapolates_pose_and_saturates_cached_bounds() {
    let empty = Space::default();
    let base = pos(0, 0, 0);
    let pose = Pose {
        at: [12., 4., -8.],
        velocity: [12., -6., 24.],
        spin: [0., 0.1, 0.],
        ..Pose::REST
    };
    let hz = u64::from(STEP_HZ);
    let hull = CraftHull::new(3, &empty, base, pose, hz);
    assert!(!hull.solid([0, 0, 0]));
    assert_eq!(
        (hull.origin(), hull.cell([2, -3, 4])),
        (base, pos(2, -3, 4))
    );
    let (same, ahead, behind) = (hull.pose(hz), hull.pose(hz * 2), hull.pose(0));
    for a in 0..3 {
        assert!((ahead.at[a] - same.at[a] - same.velocity[a]).abs() < 1e-10);
        assert!((behind.at[a] - same.at[a] + same.velocity[a]).abs() < 1e-10);
    }
    assert_eq!(ahead.spin, pose.spin);
    let cached = CraftHull::cached(3, &empty, pose, 0, ([0, 0, 0], [i32::MAX, 5, 5]));
    assert_eq!(cached.bounds(), ([0, 0, 0], [i32::MAX, 6, 6]));
}

#[test]
fn land_classifies_unloaded_solid_air_and_lava_at_far_coords() {
    let (reg, ids) = setup();
    let mut world = mw_world::World::default();
    let mut chunk = Chunk::filled(AIR);
    chunk.set(LocalPos::new(0, 0, 0), ids[4]);
    chunk.set(LocalPos::new(1, 0, 0), ids[5]);
    chunk.set(LocalPos::new(2, 0, 0), ids[6]);
    world.insert_chunk(ChunkPos::new(0, 0, 0), chunk);
    let land = Land {
        world: &world,
        registry: &reg,
    };
    assert_eq!(land.medium([0, 0, 0]), Medium::Solid);
    assert_eq!(land.medium([1, 0, 0]), Medium::Air);
    assert_eq!(land.medium([2, 0, 0]), Medium::Solid);
    assert_eq!(land.medium([HUGE, 64, -HUGE]), Medium::Air);
    assert_eq!(land.medium([-HUGE, 0, 0]), Medium::Air);
}

#[test]
fn ap_skips_air_gaps_and_he_blast_is_deterministic_and_filtered() {
    let (_, ids) = setup();
    let mut wall = Space::default();
    for x in [0, 2, 3] {
        wall.set(pos(x, 0, 0), ids[4]);
    }
    let hull = CraftHull::new(5, &wall, pos(0, 0, 0), Pose::REST, 0);
    let ap = ShellImpact {
        kind: ShellKind::Ap,
        ray_origin: [-0.01, 0.5, 0.5],
        ray_dir: [1., 0., 0.],
        impulse_mag: 70.,
        penetration: 2.,
        blast_radius: 0.,
        contact_duration_s: 0.01,
    };
    let hit = hull_damage(&hull, [0, 0, 0], ap, |c| c == [3, 0, 0]);
    assert_eq!(hit.debris, vec![[0, 0, 0], [2, 0, 0]]);
    assert_eq!(hit.plate.unwrap().0, [3, 0, 0]);
    assert!((hit.plate.unwrap().1.penetration - 1.1).abs() < 1e-5);
    let from_air = hull_damage(&hull, [1, 0, 0], ap, |c| c == [3, 0, 0]);
    assert_eq!(from_air.debris, vec![[2, 0, 0]]);
    assert!((from_air.plate.unwrap().1.penetration - 1.55).abs() < 1e-5);
    let he0 = ShellImpact {
        kind: ShellKind::He,
        blast_radius: 0.,
        ..ap
    };
    assert_eq!(broken_cells(&hull, [0, 0, 0], &he0), vec![[0, 0, 0]]);
    assert!(hull_damage(&hull, [3, 0, 0], he0, |c| c == [3, 0, 0])
        .debris
        .is_empty());
    let he3 = ShellImpact {
        kind: ShellKind::He,
        blast_radius: 3.,
        ..ap
    };
    let a = broken_cells(&hull, [1, 0, 0], &he3);
    assert_eq!(a, broken_cells(&hull, [1, 0, 0], &he3));
    assert_eq!(a, vec![[0, 0, 0], [2, 0, 0], [3, 0, 0]]);
}
