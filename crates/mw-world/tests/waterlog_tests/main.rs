//! 通用含水方块集成测试夹具与规则测试：可含水判定、放置/破坏保水及流体模拟一致性。

use std::sync::Arc;

use mw_world::walk::walk_boxes;
use mw_world::*;

mod mesh_light_codec;

pub(crate) struct Env {
    pub(crate) reg: Registry,
    pub(crate) stone: BlockId,
    pub(crate) glass: BlockId,
    pub(crate) obsidian: BlockId,
    pub(crate) cobble: BlockId,
    pub(crate) slab: BlockId,
    pub(crate) stairs: BlockId,
    pub(crate) fence: BlockId,
    pub(crate) lantern: BlockId,
    pub(crate) leaves: BlockId,
    pub(crate) chest: BlockId,
    pub(crate) water_kind: u8,
    pub(crate) water: BlockId,
    pub(crate) lava: BlockId,
}

pub(crate) fn env() -> Env {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let obsidian = reg.register(BlockDef::solid("base:obsidian", 2)).unwrap();
    let cobble = reg.register(BlockDef::solid("base:cobble", 3)).unwrap();
    let glass = reg
        .register(BlockDef {
            opaque: false,
            translucent: true,
            ..BlockDef::solid("base:glass", 4)
        })
        .unwrap();
    let slab = reg
        .register_stateful(BlockDef::solid("base:plank_slab", 5), StateKind::Slab)
        .unwrap();
    let stairs = reg
        .register_stateful(BlockDef::solid("base:plank_stairs", 6), StateKind::Stairs)
        .unwrap();
    let fence = reg
        .register(BlockDef {
            opaque: false,
            shape: Shape::Parts(Arc::new(fence_shape([7; 6]))),
            ..BlockDef::solid("base:fence_wood", 7)
        })
        .unwrap();
    let lantern_shape = reg.intern_shape(vec![Aabb::new([8, 0, 8], [24, 26, 24])]);
    let lantern = reg
        .register(BlockDef {
            solid: false,
            opaque: false,
            needs_support: true,
            stacks: false,
            emission: 14,
            shape: lantern_shape,
            ..BlockDef::solid("base:lantern", 8)
        })
        .unwrap();
    let leaves = reg
        .register(BlockDef {
            opaque: false,
            ..BlockDef::solid("base:oak_leaves", 9)
        })
        .unwrap();
    let chest = reg.register(BlockDef::solid("base:chest", 10)).unwrap();
    let water_kind = reg
        .register_fluid(FluidSpec {
            name: "base:water".into(),
            texture: 11,
            class: FluidClass::Water,
            max_flow: 7,
            tick_interval: 5,
            infinite: true,
            translucent: true,
            emission: 0,
            light_filter: 2,
        })
        .unwrap();
    let lava_kind = reg
        .register_fluid(FluidSpec {
            name: "base:lava".into(),
            texture: 12,
            class: FluidClass::Lava,
            max_flow: 4,
            tick_interval: 20,
            infinite: false,
            translucent: false,
            emission: 15,
            light_filter: 2,
        })
        .unwrap();
    reg.set_fluid_contact(lava_kind, water_kind, obsidian, cobble)
        .unwrap();
    let water = reg.fluid_block(water_kind, FluidInfo::SOURCE).unwrap();
    let lava = reg.fluid_block(lava_kind, FluidInfo::SOURCE).unwrap();
    Env {
        reg,
        stone,
        glass,
        obsidian,
        cobble,
        slab,
        stairs,
        fence,
        lantern,
        leaves,
        chest,
        water_kind,
        water,
        lava,
    }
}

pub(crate) fn world() -> World {
    let mut w = World::new();
    for y in -1..=1 {
        for z in -1..=1 {
            for x in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    w
}

#[test]
fn waterloggable_classification_matches_contract() {
    let e = env();
    let r = &e.reg;
    let water_info = FluidInfo {
        kind: e.water_kind,
        level: FluidInfo::SOURCE,
    };
    let lava_info = r.fluid(e.lava).unwrap();
    for ok in [
        e.slab,
        BlockId(e.slab.0 + 1),
        e.stairs,
        e.fence,
        e.lantern,
        e.leaves,
        e.chest,
    ] {
        assert!(r.is_waterloggable(ok), "应可含水: {:?}", r.def(ok));
        assert!(r.can_waterlog(ok, water_info));
        assert!(!r.can_waterlog(ok, lava_info));
    }
    for no in [AIR, e.stone, e.glass, BlockId(e.slab.0 + 2), e.water] {
        assert!(!r.is_waterloggable(no), "不应可含水: {:?}", r.def(no));
    }
    for name in [
        "base:hatch_wood",
        "base:ladder_wood",
        "base:oak_sign",
        "base:rail",
        "base:chain",
        "base:scaffold",
        "base:copper_bell",
        "base:campfire",
        "base:brain_coral",
        "base:stalactite",
        "base:icicle",
    ] {
        let mut def = BlockDef::solid(name, 1);
        def.opaque = false;
        assert!(is_waterloggable_def(&def), "{name}");
    }
    assert!(!is_waterloggable_def(&BlockDef::solid(
        "base:plant_wall",
        1
    )));
    let ice = BlockDef {
        opaque: false,
        translucent: true,
        ..BlockDef::solid("base:ice", 1)
    };
    assert!(!is_waterloggable_def(&ice));
}

#[test]
fn underwater_place_preserves_water_and_break_restores_source() {
    let e = env();
    let mut w = world();
    let p = BlockPos::new(5, 0, 5);
    w.set_block_with(p, e.water, &e.reg);
    w.set_block_with(p, e.stairs, &e.reg);
    assert_eq!(w.block(p), Some(e.stairs));
    assert_eq!(
        fluid_at(&w, &e.reg, p),
        Some(FluidInfo {
            kind: e.water_kind,
            level: FluidInfo::SOURCE
        })
    );
    assert!(submerged_in(&w, &e.reg, [5.5, 0.5, 5.5]).is_some());
    assert!(walk_boxes(&w, &e.reg, p).is_some());

    w.set_block_with(p, e.fence, &e.reg);
    assert!(w.waterlog(p).is_some());
    w.set_block_with(p, e.stairs, &e.reg);
    assert!(w.waterlog(p).is_some());

    w.set_block_with(p, AIR, &e.reg);
    assert_eq!(w.block(p), Some(e.water));
    assert_eq!(w.waterlog(p), None);

    w.set_block_with(p, e.stairs, &e.reg);
    w.set_block_with(p, e.stone, &e.reg);
    assert_eq!(w.waterlog(p), None);
}

#[test]
fn fluid_sim_keeps_waterlogged_block_and_avoids_extra_infinite_column() {
    let e = env();
    let mut w = world();
    let mut sim = FluidSim::new();
    for x in 0..10 {
        for z in 0..10 {
            w.set_block(BlockPos::new(x, -1, z), e.stone);
        }
    }
    let wl_pos = BlockPos::new(4, 0, 5);
    let mid = BlockPos::new(5, 0, 5);
    let single_src = BlockPos::new(6, 0, 5);
    w.set_block_with(wl_pos, e.water, &e.reg);
    w.set_block_with(wl_pos, e.slab, &e.reg);
    w.set_block_with(single_src, e.water, &e.reg);
    sim.notify(&w, &e.reg, wl_pos, 0);
    sim.notify(&w, &e.reg, single_src, 0);
    for t in 0..200 {
        sim.step(&mut w, &e.reg, t, usize::MAX);
    }
    assert_eq!(w.block(wl_pos), Some(e.slab));
    assert!(w.waterlog(wl_pos).is_some());
    assert_ne!(fluid_at(&w, &e.reg, mid).map(|f| f.level), Some(8));

    let hang = BlockPos::new(4, 5, 5);
    w.set_block_with(hang, e.water, &e.reg);
    w.set_block_with(hang, e.slab, &e.reg);
    sim.notify(&w, &e.reg, hang, 200);
    for t in 200..300 {
        sim.step(&mut w, &e.reg, t, usize::MAX);
    }
    assert_eq!(w.block(hang.offset([0, -1, 0])), Some(AIR));

    let lava_pos = BlockPos::new(4, 0, 6);
    w.set_block_with(lava_pos, e.lava, &e.reg);
    sim.notify(&w, &e.reg, lava_pos, 300);
    for t in 300..400 {
        sim.step(&mut w, &e.reg, t, usize::MAX);
    }
    assert_eq!(w.block(lava_pos), Some(e.obsidian));
    let _ = e.cobble;
}
