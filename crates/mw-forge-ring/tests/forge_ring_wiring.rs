//! Cross-module wiring integration tests for `mw-forge-ring`.

use mw_forge_ring::{
    decode_owner, decorate, encode_owner, furnish, pave, takes, wrap, Facing, Forge, GardenRing,
    Orphans, Owner, Upkeep, LAP_SECONDS,
};
use mw_motion::{Drive, Quat, Seat};
use mw_physics::UniformGravity;
use mw_ring::{Cell, RingShape};
use mw_space_store::{Space, Spaces, Wrap};
use mw_space_walk::Ring;
use mw_structure::star_forge_blueprint::STAR_FORGE_CORE;
use mw_world::{coord, BlockDef, BlockId, BlockPos, BlockRegistry, Coord, Registry, AIR};
use std::collections::BTreeMap;

const DECK_BLOCKS: [&str; 10] = [
    "base:deco_star_ceramic_brick",
    "base:line_casing_t5",
    "base:deco_stellar_alloy_block",
    "base:deco_vault_pillar",
    "base:deco_stellar_alloy_grate",
    "base:deco_star_lamp",
    "base:deco_void_glass_block",
    "base:deco_star_forge_graviton_panel",
    "base:deco_star_ceramic_pillar",
    "base:fence_steel",
];

fn register_all(names: &[&str]) -> Registry {
    let mut reg = Registry::new();
    for name in names {
        reg.register(BlockDef::solid(name, 0)).unwrap();
    }
    reg
}

fn snapshot(space: &Space) -> BTreeMap<(Coord, Coord, Coord), BlockId> {
    space
        .cells()
        .into_iter()
        .map(|(p, b)| ((p.x, p.y, p.z), b))
        .collect()
}

#[test]
fn forge_ring_uses_64bit_coord_and_matches_legacy_wrap() {
    let far_x: Coord = (1_i64 << 35) + 17;
    let far_z: Coord = -(1_i64 << 34) - 9;
    let controller = BlockPos::new(far_x, 128, far_z);

    for facing in Facing::ALL {
        let forge = Forge { controller, facing };
        let ring = forge.ring();
        let core = controller.offset(facing.rotate(STAR_FORGE_CORE));
        let want_at = [core.x, core.y, core.z].map(|v| v as f64 + 0.5);
        let want_axis = facing.rotate([0, 0, 1]);
        let axis = ring.seat.turn.apply(Ring::AXIS);
        for i in 0..3 {
            assert!((ring.seat.at[i] - want_at[i]).abs() < 1e-6);
            assert!((axis[i] - f64::from(want_axis[i])).abs() < 1e-9);
        }
        assert_eq!(ring.drive, Drive::steady(0, 0.0, 1.0 / LAP_SECONDS));
        assert_eq!(Forge::of_ring(controller, &ring), Some(forge));
        assert_eq!(
            Forge::of_ring(BlockPos::new(far_x + 1, 128, far_z), &ring),
            None
        );

        let mut moved = ring;
        moved.seat.at[1] += 0.01;
        assert_eq!(Forge::of_ring(controller, &moved), None);

        let tilted = Ring {
            seat: Seat {
                at: want_at,
                turn: Quat::about([1.0, 0.0, 0.0], std::f64::consts::FRAC_PI_4),
            },
            drive: Drive::steady(0, 0.0, 1.0 / LAP_SECONDS),
        };
        assert_eq!(Forge::of_ring(controller, &tilted), None);
    }

    let legacy = RingShape::legacy();
    let w = wrap().expect("legacy wrap must be valid");
    assert_eq!(w, Wrap::new(legacy.along(), legacy.around()).unwrap());
    let folded = w.fold(BlockPos::new(
        Coord::from(legacy.along()),
        0,
        Coord::from(legacy.around()),
    ));
    assert_eq!(folded, BlockPos::new(0, 0, 0));
}

#[test]
fn furnish_requires_skin_blocks_and_is_deterministic() {
    for missing in ["base:deco_star_ceramic_brick", "base:deco_vault_pillar"] {
        let present: Vec<&str> = DECK_BLOCKS
            .iter()
            .copied()
            .filter(|&n| n != missing)
            .collect();
        let reg = register_all(&present);
        let mut space = Space::looped(wrap().unwrap());
        let err = furnish(&mut space, &reg).unwrap_err();
        assert!(err.contains(missing), "unexpected error: {err}");
        assert!(space.cells().is_empty(), "must stay untouched on error");
    }

    let reg = register_all(&DECK_BLOCKS);
    let mut a = Space::looped(wrap().unwrap());
    let mut b = Space::looped(wrap().unwrap());
    furnish(&mut a, &reg).unwrap();
    furnish(&mut b, &reg).unwrap();
    assert_eq!(snapshot(&a), snapshot(&b));

    let shape = RingShape::legacy();
    for (pos, block) in a.cells() {
        assert_ne!(block, AIR);
        if pos.y >= 0 {
            let cell = Cell {
                u: pos.x as i32,
                h: pos.y as i32,
                s: pos.z as i32,
            };
            assert!(shape.buildable(cell), "upright off deck at {pos:?}");
        }
    }

    let glass = reg.lookup("base:deco_void_glass_block").unwrap();
    let glow = reg.lookup("base:deco_star_lamp").unwrap();
    let glass_count = a
        .cells()
        .into_iter()
        .filter(|&(p, b)| p.y == -1 && b == glass)
        .inspect(|&(p, _)| assert_eq!(a.get(BlockPos::new(p.x, coord(-2), p.z)), glow))
        .count();
    assert!(glass_count > 0, "expected porthole glass blocks on rim");
}

#[test]
fn pave_lays_three_skin_layers_only() {
    let reg = register_all(&["base:top", "base:mid", "base:low"]);
    let skin = ["base:top", "base:mid", "base:low"].map(|n| reg.lookup(n).unwrap());
    let mut space = Space::looped(wrap().unwrap());
    pave(&mut space, skin);

    for (depth, expected) in (1_i64..=3).zip(skin) {
        assert_eq!(space.get(BlockPos::new(0, -depth, 0)), expected);
        assert_eq!(space.get(BlockPos::new(479, -depth, 79)), expected);
    }
    assert_eq!(space.get(BlockPos::new(0, 0, 0)), AIR);
    assert_eq!(space.get(BlockPos::new(0, -4, 0)), AIR);
}

#[test]
fn garden_ring_ahead_checks_skin_and_decorate_is_deterministic() {
    let required = ["base:grass", "base:dirt", "base:stone"];
    for missing in required {
        let present: Vec<&str> = required.iter().copied().filter(|&n| n != missing).collect();
        let reg = register_all(&present);
        let err = GardenRing::ahead([0.0, 64.0, 0.0], &reg).unwrap_err();
        assert!(err.contains(missing), "unexpected error: {err}");
    }

    let reg = register_all(&required);
    let feet = [12.0, 70.0, -40.0];
    let garden = GardenRing::ahead(feet, &reg).unwrap();
    let shape = RingShape::standard();
    let rise = shape.radius() + shape.rim() + 38.0;
    assert_eq!(garden.center[0], feet[0]);
    assert!((garden.center[1] - (feet[1] + rise)).abs() < 1e-9);
    assert_eq!(garden.center[2], feet[2] - 130.0);
    assert!((garden.heading - std::f64::consts::FRAC_PI_4).abs() < 1e-9);
    let period = shape.rated_period(UniformGravity::overworld().magnitude());
    assert!((garden.lap_seconds - period).abs() < 1e-9);
    assert_eq!(garden.skin, required.map(|n| reg.lookup(n).unwrap()));

    let w = Wrap::new(shape.along(), shape.around()).unwrap();
    let (mut a, mut b) = (Space::looped(w), Space::looped(w));
    decorate(&mut a, &reg);
    decorate(&mut b, &reg);
    assert_eq!(snapshot(&a), snapshot(&b));
}

#[test]
fn takes_rejects_unknown_id_and_fluid_definition() {
    let mut reg = Registry::new();
    let plain = reg.register(BlockDef::solid("base:plate", 0)).unwrap();
    let mut with_fluid = BlockDef::solid("base:coolant_cell", 1);
    with_fluid.fluid = Some(mw_world::FluidInfo {
        kind: 0,
        level: mw_world::FluidInfo::SOURCE,
    });
    let fluid_id = reg.register(with_fluid).unwrap();

    assert!(takes(&reg, plain));
    assert!(!takes(&reg, fluid_id));
    assert!(!takes(&reg, BlockId(999)));
}

#[test]
fn orphans_lifecycle_handles_riding_digging_building_touch_and_missing_skin() {
    let reg = register_all(&DECK_BLOCKS);
    let brick = reg.lookup("base:deco_star_ceramic_brick").unwrap();
    let lamp = reg.lookup("base:deco_star_lamp").unwrap();

    let mut spaces = Spaces::new();
    let clean = spaces.create(wrap());
    furnish(spaces.get_mut(clean).unwrap(), &reg).unwrap();

    let dug = spaces.create(wrap());
    furnish(spaces.get_mut(dug).unwrap(), &reg).unwrap();
    spaces
        .get_mut(dug)
        .unwrap()
        .set(BlockPos::new(0, -1, 0), AIR);

    let built = spaces.create(wrap());
    furnish(spaces.get_mut(built).unwrap(), &reg).unwrap();
    let extra = BlockPos::new(2, 0, 10);
    spaces.get_mut(built).unwrap().set(extra, lamp);

    let mut orphans = Orphans::default();
    assert!(orphans.is_empty());
    orphans.set([clean, dug, built]);
    assert!(!orphans.is_empty());

    assert!(orphans.take_due(&spaces, &reg, |_| true).is_empty());
    assert_eq!(orphans.take_due(&spaces, &reg, |_| false), vec![clean, dug]);

    // Cached decision stays until touched is called.
    spaces.get_mut(built).unwrap().set(extra, AIR);
    assert!(orphans.take_due(&spaces, &reg, |_| false).is_empty());
    orphans.touched(built);
    assert_eq!(orphans.take_due(&spaces, &reg, |_| false), vec![built]);
    assert!(orphans.is_empty());

    // Restoring controller clears pending orphan.
    orphans.set([clean]);
    orphans.set([]);
    assert!(orphans.is_empty());

    // Missing skin blocks fail safe and keep the ring.
    let empty = Registry::new();
    orphans.set([clean]);
    assert!(orphans.take_due(&spaces, &empty, |_| false).is_empty());

    // Replacing a block with a different block counts as built on.
    let rep = spaces.create(wrap());
    let rs = spaces.get_mut(rep).unwrap();
    furnish(rs, &reg).unwrap();
    let alt = if rs.get(BlockPos::new(0, -1, 0)) == brick {
        lamp
    } else {
        brick
    };
    rs.set(BlockPos::new(0, -1, 0), alt);
    orphans.set([rep]);
    assert!(orphans.take_due(&spaces, &reg, |_| false).is_empty());
}

#[test]
fn owner_codec_and_check_handle_64bit_coords_and_malformed_notes() {
    let at = BlockPos::new(1_i64 << 40, -64, -(1_i64 << 41) + 3);
    for upkeep in [Upkeep::Whole, Upkeep::Broken, Upkeep::Gone] {
        let mut owner = Owner::new(at);
        if upkeep != Upkeep::Whole {
            owner.check(&[(at, Facing::East, false)], |_| true);
        }
        if upkeep == Upkeep::Gone {
            owner.check(&[], |_| true);
        }
        let mut note = b"seat 1 2 3\n".to_vec();
        note.extend_from_slice(&encode_owner(owner));
        note.extend_from_slice(b"extra meta\n");
        let decoded = decode_owner(&note).expect("valid owner note");
        assert_eq!((decoded.controller, decoded.upkeep), (at, upkeep));
    }

    for bad in [
        &[0xff, 0xfe][..],
        b"forge 1 2\n",
        b"forge x 2 3 whole\n",
        b"forge 1 2 3 unknown\n",
    ] {
        assert_eq!(decode_owner(bad), None);
    }

    let other = BlockPos::new(at.x + 1, at.y, at.z);
    let mut owner = decode_owner(&encode_owner(Owner::new(at))).unwrap();
    assert!(!owner.check(&[(other, Facing::North, true)], |_| false));
    assert!(!owner.check(&[(at, Facing::North, false)], |_| true));
    assert!(!owner.check(&[(at, Facing::North, true)], |_| true));
    assert!(owner.check(&[(at, Facing::North, false)], |_| true));
    assert_eq!(owner.upkeep, Upkeep::Broken);
    assert!(!owner.check(&[], |_| false));
    assert!(owner.check(&[], |_| true));
    assert_eq!(owner.upkeep, Upkeep::Gone);
}
