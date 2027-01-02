//! 细雪、1–8 层可叠加积雪与水冰互转的规则集成测试。

use mw_world::{
    can_freeze_water, frost_step, frost_steps, ice_break_replacement, is_powder_snow,
    pour_powder_snow, powder_snow_climb, powder_snow_collides, scoop_powder_snow, should_melt_ice,
    snow_layer_block, snow_layer_count, snow_layer_drop_count, snowfall, snowmelt_with_light,
    stack_snow_block, unstack_snow_block, BlockAccess, BlockDef, BlockPos, BlockRegistry, Chunk,
    ChunkPos, Coord, FluidClass, FluidSpec, FrostEnv, Precipitation, Registry, World, AIR,
    ICE_BLOCK, ICE_MELT_LIGHT, MAX_SNOW_LAYERS, POWDER_SNOW_BLOCK, SNOW_BLOCK, SNOW_LAYER_NAMES,
    WATER_BLOCK,
};

fn build_reg() -> Registry {
    let mut reg = Registry::new();
    for name in ["base:stone", SNOW_BLOCK, ICE_BLOCK] {
        reg.register(BlockDef::solid(name, 1)).unwrap();
    }
    reg.register_fluid(FluidSpec {
        name: WATER_BLOCK.into(),
        texture: 2,
        class: FluidClass::Water,
        max_flow: 7,
        tick_interval: 5,
        infinite: true,
        translucent: true,
        emission: 0,
        light_filter: 1,
    })
    .unwrap();
    let mut powder = BlockDef::solid(POWDER_SNOW_BLOCK, 4);
    (powder.solid, powder.opaque) = (false, false);
    reg.register(powder).unwrap();
    for &name in &SNOW_LAYER_NAMES[..7] {
        let mut d = BlockDef::solid(name, 5);
        (d.solid, d.opaque) = (false, false);
        reg.register(d).unwrap();
    }
    reg
}

#[test]
fn powder_snow_layered_snow_and_water_ice_transitions() {
    let reg = build_reg();
    let chunk = ChunkPos::new(1_000_000, 0, -500_000);
    let base = chunk.origin();
    let mut w = World::new();
    w.insert_chunk(chunk, Chunk::default());
    let stone = reg.lookup("base:stone").unwrap();
    let water = reg.lookup(WATER_BLOCK).unwrap();
    let ice = reg.lookup(ICE_BLOCK).unwrap();
    let powder = reg.lookup(POWDER_SNOW_BLOCK).unwrap();
    let snow_pos = BlockPos::new(base.x + 2, 1, base.z + 2);

    assert!(!powder_snow_collides(false, false, true));
    assert!(powder_snow_collides(true, false, true));
    assert!(!powder_snow_collides(true, true, true));
    assert!(powder_snow_climb(true));
    let (p, placed) = pour_powder_snow(&w, &reg, snow_pos, true).unwrap();
    assert_eq!(placed, powder);
    w.set_block(p, placed);
    assert!(is_powder_snow(&reg, w.block(snow_pos).unwrap()));
    assert_eq!(scoop_powder_snow(&w, &reg, snow_pos, false), None);
    assert_eq!(
        scoop_powder_snow(&w, &reg, snow_pos, true),
        Some((snow_pos, AIR))
    );

    let mut cur = snow_layer_block(&reg, 1).unwrap();
    assert_eq!(snow_layer_count(&reg, cur), Some(1));
    for expected in 2..=MAX_SNOW_LAYERS {
        cur = stack_snow_block(&reg, cur).unwrap();
        assert_eq!(snow_layer_count(&reg, cur), Some(expected));
    }
    assert_eq!(cur, reg.lookup(SNOW_BLOCK).unwrap());
    assert_eq!(stack_snow_block(&reg, cur), None);
    assert_eq!(snow_layer_drop_count(8, false), 0);
    assert_eq!(snow_layer_drop_count(8, true), 8);
    assert_eq!(
        snow_layer_count(&reg, unstack_snow_block(&reg, cur).unwrap()),
        Some(7)
    );

    let col = BlockPos::new(base.x + 5, 0, base.z + 5);
    w.set_block(col, stone);
    'fall: for step in 0..4_000 {
        for (p, b) in snowfall(&w, &reg, 3, step, [chunk], |_, _| Precipitation::Snow) {
            w.set_block(p, b);
            if p == BlockPos::new(col.x, 1, col.z) && snow_layer_count(&reg, b) == Some(4) {
                break 'fall;
            }
        }
    }
    let topped = w.block(BlockPos::new(col.x, 1, col.z)).unwrap();
    assert_eq!(snow_layer_count(&reg, topped), Some(4));
    let mut melted = false;
    for step in 0..4_000 {
        for (p, b) in snowmelt_with_light(&w, &reg, 3, step, [chunk], false, |_| ICE_MELT_LIGHT) {
            if p == BlockPos::new(col.x, 1, col.z) && snow_layer_count(&reg, b) == Some(3) {
                melted = true;
            }
        }
    }
    assert!(melted);

    let lake = BlockPos::new(base.x + 8, 2, base.z + 8);
    w.set_block(lake, water);
    let cold_open = FrostEnv {
        cold: true,
        sky_exposed: true,
        block_light: 0,
    };
    assert!(can_freeze_water(&w, &reg, lake, cold_open));
    let mut froze = false;
    for step in 0..1024 {
        for (p, b) in frost_step(&w, &reg, 11, step, [chunk], |_| cold_open) {
            if p == lake && b == ice {
                froze = true;
                w.set_block(p, b);
            }
        }
    }
    assert!(froze);
    assert!(should_melt_ice(&reg, ice, ICE_MELT_LIGHT));
    assert!(!should_melt_ice(&reg, ice, ICE_MELT_LIGHT - 1));
    assert_eq!(ice_break_replacement(&reg, ice, true), None);
    assert_eq!(ice_break_replacement(&reg, ice, false), Some(water));
    let warm = FrostEnv {
        cold: false,
        sky_exposed: true,
        block_light: ICE_MELT_LIGHT,
    };
    assert_eq!(frost_steps(0, 50_000).count(), 10);
    let mut thawed = false;
    for step in 0..1024 {
        for (p, b) in frost_step(&w, &reg, 11, step, [chunk], |_| warm) {
            if p == lake && b == water {
                thawed = true;
            }
        }
    }
    assert!(thawed);
    let _ = Coord::MAX;
}

#[test]
fn frost_step_skips_env_query_for_non_water_and_non_ice_cells() {
    let reg = build_reg();
    let chunk = ChunkPos::new(0, 0, 0);
    let mut w = World::new();
    w.insert_chunk(chunk, Chunk::default());
    let stone = reg.lookup("base:stone").unwrap();
    for x in 0..16 {
        for z in 0..16 {
            w.set_block(BlockPos::new(x, 0, z), stone);
        }
    }
    let calls = std::cell::Cell::new(0usize);
    for step in 0..128 {
        let out = frost_step(&w, &reg, 5, step, [chunk], |_| {
            calls.set(calls.get() + 1);
            FrostEnv::default()
        });
        assert!(out.is_empty());
    }
    assert_eq!(calls.get(), 0, "非水/冰格不得调用 env_at");

    // 放一格水源与一格冰后，env_at 只应针对这两种格触发。
    let water = reg.lookup(WATER_BLOCK).unwrap();
    let ice = reg.lookup(ICE_BLOCK).unwrap();
    w.set_block(BlockPos::new(3, 1, 3), water);
    w.set_block(BlockPos::new(5, 1, 5), ice);
    let hit_cells = std::cell::RefCell::new(Vec::new());
    for step in 0..512 {
        frost_step(&w, &reg, 5, step, [chunk], |pos| {
            hit_cells.borrow_mut().push(pos);
            FrostEnv::default()
        });
    }
    let hits = hit_cells.into_inner();
    assert!(!hits.is_empty());
    assert!(hits
        .iter()
        .all(|&p| p == BlockPos::new(3, 1, 3) || p == BlockPos::new(5, 1, 5)));
}

#[test]
fn open_ocean_interior_does_not_freeze_without_non_water_edge() {
    let reg = build_reg();
    let chunk = ChunkPos::new(0, 0, 0);
    let mut w = World::new();
    w.insert_chunk(chunk, Chunk::default());
    let water = reg.lookup(WATER_BLOCK).unwrap();
    let ice = reg.lookup(ICE_BLOCK).unwrap();
    for x in 4..=6 {
        for z in 4..=6 {
            w.set_block(BlockPos::new(x, 2, z), water);
        }
    }
    let cold_open = FrostEnv {
        cold: true,
        sky_exposed: true,
        block_light: 0,
    };
    let center = BlockPos::new(5, 2, 5);
    let edge = BlockPos::new(4, 2, 5);
    assert!(!can_freeze_water(&w, &reg, center, cold_open));
    assert!(can_freeze_water(&w, &reg, edge, cold_open));
    w.set_block(edge, ice);
    assert!(can_freeze_water(&w, &reg, center, cold_open));
}
