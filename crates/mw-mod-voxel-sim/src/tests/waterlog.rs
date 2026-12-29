//! 物理域含水方块一致性测试：校验伴生水源不被覆盖、不触发额外无限水源柱、
//! 底面遮挡不漏水，以及失去支撑时恢复水源。

use super::{bp, Host, STONE};
use crate::{PhysicsState, FLUID_STEP_MS};
use mw_world::{Aabb, BlockAccess, BlockDef, BlockId, Chunk, ChunkPos, FluidSim, StateKind};

fn setup_world() -> (Host, BlockId, BlockId) {
    let mut h = Host::new();
    let slab = h
        .reg
        .register_stateful(BlockDef::solid("base:plank_slab", 20), StateKind::Slab)
        .unwrap();
    let lantern_shape = h.reg.intern_shape(vec![Aabb::new([8, 0, 8], [24, 26, 24])]);
    let lantern = h
        .reg
        .register(BlockDef {
            solid: false,
            opaque: false,
            needs_support: true,
            stacks: false,
            emission: 14,
            shape: lantern_shape,
            ..BlockDef::solid("base:lantern", 21)
        })
        .unwrap();
    for z in -1..=1 {
        for x in -1..=1 {
            h.world
                .insert_chunk(ChunkPos::new(x, 1, z), Chunk::default());
        }
    }
    (h, slab, lantern)
}

#[test]
fn voxel_sim_matches_mw_world_fluid_sim_for_waterlogged_blocks() {
    let (mut h, slab, _) = setup_world();
    let water = h.source();
    let wl_pos = [4, 0, 5];
    let mid = [5, 0, 5];
    let single_src = [6, 0, 5];
    h.world.set_block_with(bp(wl_pos), water, &h.reg);
    h.world.set_block_with(bp(wl_pos), slab, &h.reg);
    h.world.set_block_with(bp(single_src), water, &h.reg);

    let mut s = PhysicsState::new();
    s.notify_changed(&h, wl_pos);
    s.notify_changed(&h, single_src);
    let mut now = 0;
    for _ in 0..80 {
        now += FLUID_STEP_MS;
        let out = s.advance(&h, now);
        for (pos, id) in out.sets {
            h.world.set_block_with(bp(pos), id, &h.reg);
        }
    }
    assert_eq!(h.get(wl_pos), slab);
    assert!(h.world.waterlog(bp(wl_pos)).is_some());
    assert_ne!(
        mw_world::fluid_at(&h.world, &h.reg, bp(mid)).map(|f| f.level),
        Some(8)
    );

    // 与 `mw_world::FluidSim` 逐格对照：悬空含水下半砖底面不漏水。
    let mut ref_world = Host::new();
    ref_world
        .reg
        .register_stateful(BlockDef::solid("base:plank_slab", 20), StateKind::Slab)
        .unwrap();
    ref_world
        .world
        .insert_chunk(ChunkPos::new(0, 1, 0), Chunk::default());
    let hang = [4, 5, 5];
    h.world.set_block_with(bp(hang), water, &h.reg);
    h.world.set_block_with(bp(hang), slab, &h.reg);
    s.notify_changed(&h, hang);
    now += FLUID_STEP_MS * 4;
    let out = s.advance(&h, now);
    for (pos, id) in out.sets {
        h.world.set_block_with(bp(pos), id, &h.reg);
    }
    let mut fsim = FluidSim::new();
    ref_world
        .world
        .set_block_with(bp(hang), water, &ref_world.reg);
    ref_world
        .world
        .set_block_with(bp(hang), slab, &ref_world.reg);
    fsim.notify(&ref_world.world, &ref_world.reg, bp(hang), 0);
    for t in 0..20 {
        fsim.step(&mut ref_world.world, &ref_world.reg, t, usize::MAX);
    }
    assert_eq!(h.get([4, 4, 5]), ref_world.get([4, 4, 5]));
    assert_eq!(h.get([4, 4, 5]), mw_world::AIR);
}

#[test]
fn breaking_support_under_waterlogged_lantern_restores_water_source() {
    let (mut h, _, lantern) = setup_world();
    let water = h.source();
    let floor = [3, 4, 3];
    let at = [3, 5, 3];
    h.world.set_block_with(bp(floor), STONE, &h.reg);
    h.world.set_block_with(bp(at), water, &h.reg);
    h.world.set_block_with(bp(at), lantern, &h.reg);

    let mut s = PhysicsState::new();
    h.world.set_block_with(bp(floor), mw_world::AIR, &h.reg);
    s.notify_changed(&h, floor);
    s.notify_changed(&h, at);
    let out = s.advance(&h, 120);
    assert!(out.broke.contains(&(at, lantern)));
    assert!(out.sets.contains(&(at, water)));
}
