//! 跨模块联动集成测试：空间撤出与 `leave_frame` 隔离、`PhysicsRegistry` 材质分流、
//! 原地碎裂与液体覆盖、64 位 `Coord` 队列往返、损坏存档拒绝、调色板重映射与步数上限。
mod common;

use common::{paved_ring_space, ring_env_at, TestBlocks};
use mw_coord::Coord;
use mw_motion::{Drive, Pose, Quat};
use mw_physics::{
    leave_frame, FrameSample, MaterialDef, MaterialId, PhysicsRegistryBuilder, DEFAULT_BASE_GRAVITY,
};
use mw_ring::RingShape;
use mw_space::{Grid, Mover, Placed};
use mw_space_fall::{decode_v1, encode_v1, CodecError, SpaceEnv, SpaceFall, MAX_STEPS_PER_ADVANCE};
use mw_space_store::{Space, SpaceKey};
use mw_world::{BlockDef, BlockPos, Registry, AIR};

fn bp(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn env_at(pose: Pose, sample: FrameSample) -> SpaceEnv<'static> {
    let grid = Grid::Straight;
    SpaceEnv::new(Placed { grid, pose }, sample)
}

fn rest_sample() -> FrameSample {
    FrameSample::stationary(0, [0.0, -DEFAULT_BASE_GRAVITY, 0.0])
}

#[test]
fn remove_space_isolates_hosts_and_matches_leave_frame() {
    let b = TestBlocks::new();
    let shape = RingShape::legacy();
    let drive = Drive::steady(0, 0.0, shape.rated_rev_per_sec(DEFAULT_BASE_GRAVITY));
    let env_ring = ring_env_at(shape, drive, 0, [0.0; 3]);
    let (ring_key, ship_key) = (SpaceKey(20), SpaceKey(21));

    let mut ring_space = paved_ring_space(shape, b.stone);
    let (r_start, r_dormant) = (bp(100, 10, 10), bp(102, 0, 10));
    ring_space.set(r_start, b.sand);
    ring_space.set(r_dormant, b.sand);

    let mut ship = Space::default();
    ship.set(bp(0, 10, 0), b.sand);
    let ship_pose = Pose {
        at: [5.0, 2.0, -3.0],
        turn: Quat::IDENTITY,
        velocity: [12.0, 0.0, -4.0],
        spin: [0.0; 3],
    };
    let env_ship = env_at(ship_pose, rest_sample());

    let mut fall = SpaceFall::new();
    fall.notify_changed_many(ring_key, Some(&ring_space), &[r_start, r_dormant]);
    fall.notify_changed(ship_key, Some(&ship), bp(0, 10, 0));
    for _ in 0..20 {
        fall.step_space_once(ring_key, &mut ring_space, &b.reg, &env_ring);
        fall.step_space_once(ship_key, &mut ship, &b.reg, &env_ship);
    }
    assert_eq!((fall.body_count(), fall.dormant_count(ring_key)), (2, 1));

    let rb = fall.bodies_in(ring_key).next().unwrap().clone();
    let sb = fall.bodies_in(ship_key).next().unwrap().clone();
    let mv = Mover {
        at: rb.center_of_mass(),
        velocity: rb.vel,
    };
    let expect = leave_frame(&env_ring.placed, mv);

    let out_r = fall.remove_space(ring_key, Some(&env_ring.placed));
    assert_eq!(out_r.len(), 1);
    assert_eq!((out_r[0].host, out_r[0].body_id), (ring_key, rb.id));
    let com = out_r[0].pose.point_out(rb.local_com_offset());
    for (i, c) in com.iter().enumerate() {
        assert!((out_r[0].pose.velocity[i] - expect.velocity[i]).abs() <= 1e-6);
        assert!((*c - expect.at[i]).abs() <= 1e-6);
    }
    assert_eq!(fall.dormant_count(ring_key), 0);
    assert_eq!(fall.pending_count(ring_key), 0);
    assert_eq!((fall.body_count(), fall.body(sb.id)), (1, Some(&sb)));

    let out_s = fall.remove_space(ship_key, None);
    assert_eq!(out_s.len(), 1);
    assert_eq!((out_s[0].pose.at, out_s[0].pose.velocity), (sb.pos, sb.vel));
    assert_eq!(fall.body_count(), 0);
}

#[test]
fn physics_registry_material_splits_static_hold_from_ice_slip() {
    let mut b = TestBlocks::new();
    let ice = b
        .reg
        .register(BlockDef::solid("base:slick_deck", 5))
        .unwrap();
    let mut builder = PhysicsRegistryBuilder::with_defaults();
    let slick = MaterialId("base:slick".to_owned());
    let def = MaterialDef {
        static_friction: 0.05,
        kinetic_friction: 0.04,
        restitution: 0.0,
    };
    builder
        .register_material(slick.clone(), def, "base")
        .unwrap();
    builder
        .register_block_material("base:slick_deck", slick, "base")
        .unwrap();
    let phys = builder.freeze().unwrap();

    let env = env_at(Pose::REST, FrameSample::stationary(0, [6.0, -20.0, 0.0])).with_physics(&phys);
    let (k_stone, k_ice) = (SpaceKey(30), SpaceKey(31));
    let (mut stone_sp, mut ice_sp) = (Space::default(), Space::default());
    for x in 0..=4 {
        stone_sp.set(bp(x, 0, 0), b.stone);
        ice_sp.set(bp(x, 0, 0), ice);
    }
    stone_sp.set(bp(1, 1, 0), b.sand);
    ice_sp.set(bp(1, 1, 0), b.sand);

    let mut fall = SpaceFall::new();
    fall.notify_changed(k_stone, Some(&stone_sp), bp(1, 1, 0));
    fall.notify_changed(k_ice, Some(&ice_sp), bp(1, 1, 0));

    // 切向加速度 6.0 位于默认石面静摩擦锥内，却击穿低摩擦冰面静摩擦锥。
    assert!(fall
        .step_space_once(k_stone, &mut stone_sp, &b.reg, &env)
        .is_empty());
    assert_eq!(fall.dormant_count(k_stone), 1);

    let out_ice = fall.step_space_once(k_ice, &mut ice_sp, &b.reg, &env);
    assert_eq!(out_ice.spawned.len(), 1);
    let body = fall.body(out_ice.spawned[0]).unwrap();
    assert!((body.mass() - 1.0).abs() < 1e-9);
    let (lo, hi) = body.aabb();
    assert_eq!(
        (lo, hi),
        (
            body.pos,
            [body.pos[0] + 1.0, body.pos[1] + 1.0, body.pos[2] + 1.0]
        )
    );
    assert_eq!(
        body.center_of_mass(),
        [body.pos[0] + 0.5, body.pos[1] + 0.5, body.pos[2] + 0.5]
    );

    for _ in 0..30 {
        fall.step_space_once(k_ice, &mut ice_sp, &b.reg, &env);
    }
    let slid = fall.body(out_ice.spawned[0]).unwrap();
    assert!(slid.pos[0] > 1.05, "冰面上沙块应滑出：{}", slid.pos[0]);

    fall.wake_space(k_stone);
    assert_eq!(fall.dormant_count(k_stone), 0);
    assert_eq!(fall.pending_count(k_stone), 1);
}

#[test]
fn in_place_break_on_slab_and_liquid_overwrite_on_landing() {
    let b = TestBlocks::new();
    let key = SpaceKey(40);
    let env = env_at(Pose::REST, rest_sample());
    let mut sp = Space::default();
    sp.set(bp(0, 0, 0), b.slab);
    sp.set(bp(0, 1, 0), b.sand);
    sp.set(bp(4, 0, 0), b.stone);
    sp.set(bp(4, 1, 0), b.water);
    sp.set(bp(4, 4, 0), b.sand);

    let mut fall = SpaceFall::new();
    fall.notify_changed_many(key, Some(&sp), &[bp(0, 1, 0), bp(4, 4, 0)]);
    let first = fall.step_space_once(key, &mut sp, &b.reg, &env);
    assert_eq!(first.broken.len(), 1);
    assert_eq!(first.broken[0].cell, bp(0, 1, 0));
    assert_eq!((sp.get(bp(0, 0, 0)), sp.get(bp(0, 1, 0))), (b.slab, AIR));
    assert_eq!(first.spawned.len(), 1);

    let mut settled = None;
    for _ in 0..240 {
        let out = fall.step_space_once(key, &mut sp, &b.reg, &env);
        if let Some(s) = out.settled.first() {
            settled = Some(s.cells[0]);
            break;
        }
    }
    assert_eq!(settled, Some((bp(4, 1, 0), b.sand)));
    assert_eq!((sp.get(bp(4, 1, 0)), sp.get(bp(4, 4, 0))), (b.sand, AIR));
}

#[test]
fn codec_rejects_corrupt_payloads_and_remaps_palette_ids() {
    let b = TestBlocks::new();
    let key = SpaceKey(50);
    let env = env_at(Pose::REST, rest_sample());
    let mut sp = Space::default();
    sp.set(bp(0, 8, 0), b.sand);

    let mut fall = SpaceFall::new();
    fall.notify_changed(key, Some(&sp), bp(0, 8, 0));
    fall.step_space_once(key, &mut sp, &b.reg, &env);
    let orig = fall.bodies_in(key).next().unwrap().clone();
    let encoded = encode_v1(&fall, &b.reg).unwrap();

    let mut trailing = encoded.clone();
    trailing.push(0xAA);
    assert_eq!(decode_v1(&trailing, &b.reg), Err(CodecError::Truncated));

    let mut empty = Registry::new();
    empty.register(BlockDef::solid("base:stone", 0)).unwrap();
    let err = decode_v1(&encoded, &empty);
    assert_eq!(err, Err(CodecError::UnknownBlock("base:sand".to_owned())));

    // 定位体记录：magic(4)+ver(2)+next_id(8)+pal_len(4)+name_len(2)+name(9)+body_len(4)。
    let body_start = 4 + 2 + 8 + 4 + 2 + b"base:sand".len() + 4;
    let pos_off = body_start + 8 + 4;
    let tag_off = pos_off + 24 + 24 + 2;

    let mut bad_nan = encoded.clone();
    bad_nan[pos_off..pos_off + 8].copy_from_slice(&f64::NAN.to_le_bytes());
    assert!(matches!(
        decode_v1(&bad_nan, &b.reg),
        Err(CodecError::InvalidData(_))
    ));

    let mut bad_tag = encoded.clone();
    bad_tag[tag_off] = 2;
    assert!(matches!(
        decode_v1(&bad_tag, &b.reg),
        Err(CodecError::InvalidData(_))
    ));

    let mut bad_norm = encoded.clone();
    bad_norm[tag_off] = 1;
    bad_norm.splice(tag_off + 1..tag_off + 1, [1u8, 1, 0]);
    assert!(matches!(
        decode_v1(&bad_norm, &b.reg),
        Err(CodecError::InvalidData(_))
    ));

    let body_end = tag_off + 1 + 4 + 16;
    let copy = encoded[body_start..body_end].to_vec();
    let mut dup = encoded.clone();
    dup[body_start - 4..body_start].copy_from_slice(&2u32.to_le_bytes());
    dup.splice(body_end..body_end, copy);
    assert!(matches!(
        decode_v1(&dup, &b.reg),
        Err(CodecError::InvalidData(_))
    ));

    // 调色板按名称重映射：新注册表中 base:sand 分配到不同 BlockId。
    let mut reg_b = Registry::new();
    reg_b.register(BlockDef::solid("base:filler_a", 0)).unwrap();
    reg_b.register(BlockDef::solid("base:filler_b", 1)).unwrap();
    let mut sand_def = BlockDef::solid("base:sand", 2);
    sand_def.falling = true;
    let sand_b = reg_b.register(sand_def).unwrap();
    assert_ne!(sand_b, b.sand);
    let rb = decode_v1(&encoded, &reg_b).unwrap();
    let rbody = rb.body(orig.id).unwrap();
    assert_eq!(rbody.cells[0].block, sand_b);
    assert_eq!((rbody.pos, rbody.vel), (orig.pos, orig.vel));
}

#[test]
fn coord_64bit_queue_round_trip_and_advance_step_cap() {
    let b = TestBlocks::new();
    let key = SpaceKey(60);
    let far = bp(i64::from(i32::MAX) + 12_345, 0, -5);
    assert!(far.x > i64::from(i32::MAX));

    let mut fall = SpaceFall::new();
    fall.notify_changed(key, None, far);
    assert_eq!(fall.pending_count(key), 7);
    let restored = decode_v1(&encode_v1(&fall, &b.reg).unwrap(), &b.reg).unwrap();
    assert_eq!(restored.pending_count(key), 7);

    let (mut sim, mut sp) = (SpaceFall::new(), Space::default());
    let env = env_at(Pose::REST, rest_sample());
    sim.reset_space_clock(key, 0);
    let mut calls = 0u64;
    sim.advance_space_to(key, &mut sp, &b.reg, 1_000_000, |_| {
        calls += 1;
        env
    });
    assert_eq!(calls, MAX_STEPS_PER_ADVANCE);

    sim.reset_space_clock(key, 1_000_000);
    let mut after = 0u64;
    sim.advance_space_to(key, &mut sp, &b.reg, 1_000_000, |_| {
        after += 1;
        env
    });
    assert_eq!(after, 0);
}
