//! 火焰与雷暴避雷针规则集成测试。

use mw_world::{
    copper_deoxidize_name, find_nearest_rod, fire_damage_for, fire_step, fire_steps, flammability,
    ignite_at, is_permanent_fire, lightning_transform_for, resolve_lightning, thunder_strike,
    BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, FireStepCtx, FluidClass, FluidSpec,
    IgniteSource, LightningTransform, Precipitation, Registry, RodPulses, ThunderCtx, World, AIR,
    FIRE_BLOCK, FIRE_DAMAGE_NORMAL, FIRE_DAMAGE_SOUL, LIGHTNING_ROD_BLOCK, LIGHTNING_ROD_PULSE_MS,
    LIGHTNING_ROD_RADIUS, LIGHTNING_ROD_SIGNAL, SOUL_FIRE_BLOCK,
};

fn build_reg() -> Registry {
    let mut reg = Registry::new();
    for name in [
        "base:stone",
        "base:planks",
        "base:log",
        "base:leaves",
        "base:cloth_white",
        "base:fence_wood",
        "base:soul_soil",
        "base:copper_block",
        "base:exposed_copper_block",
        "base:weathered_copper_block",
        "base:oxidized_copper_block",
        LIGHTNING_ROD_BLOCK,
    ] {
        reg.register(BlockDef::solid(name, 1)).unwrap();
    }
    reg.register_fluid(FluidSpec {
        name: "base:lava".into(),
        texture: 3,
        class: FluidClass::Lava,
        max_flow: 3,
        tick_interval: 30,
        infinite: false,
        translucent: false,
        emission: 15,
        light_filter: 0,
    })
    .unwrap();
    for name in [FIRE_BLOCK, SOUL_FIRE_BLOCK] {
        let mut d = BlockDef::solid(name, 4);
        (d.solid, d.opaque) = (false, false);
        reg.register(d).unwrap();
    }
    reg
}

fn world_with(chunks: &[ChunkPos]) -> World {
    let mut w = World::new();
    for &c in chunks {
        w.insert_chunk(c, Chunk::default());
    }
    w
}

#[test]
fn fire_flammability_soul_fire_rain_and_gate() {
    let reg = build_reg();
    for name in [
        "base:planks",
        "base:log",
        "base:leaves",
        "base:cloth_white",
        "base:fence_wood",
    ] {
        assert!(flammability(name).is_some(), "{name} should burn");
    }
    assert!(flammability("base:stone").is_none());
    assert_eq!(fire_damage_for(FIRE_BLOCK), FIRE_DAMAGE_NORMAL);
    assert_eq!(fire_damage_for(SOUL_FIRE_BLOCK), FIRE_DAMAGE_SOUL);
    assert!(fire_damage_for(SOUL_FIRE_BLOCK) > fire_damage_for(FIRE_BLOCK));

    let chunk = ChunkPos::new(0, 0, 0);
    let mut w = world_with(&[chunk]);
    let soul_soil = reg.lookup("base:soul_soil").unwrap();
    let planks = reg.lookup("base:planks").unwrap();
    let soul_fire = reg.lookup(SOUL_FIRE_BLOCK).unwrap();
    let fire = reg.lookup(FIRE_BLOCK).unwrap();
    w.set_block(BlockPos::new(1, 0, 1), soul_soil);
    let (_, ignited) = ignite_at(&w, &reg, BlockPos::new(1, 1, 1), IgniteSource::Igniter).unwrap();
    assert_eq!(ignited, soul_fire);
    w.set_block(BlockPos::new(1, 1, 1), soul_fire);
    assert!(is_permanent_fire(&w, &reg, BlockPos::new(1, 1, 1)));

    w.set_block(BlockPos::new(4, 0, 4), planks);
    w.set_block(BlockPos::new(4, 1, 4), fire);
    assert!(!is_permanent_fire(&w, &reg, BlockPos::new(4, 1, 4)));

    let gate_off = FireStepCtx {
        do_fire_tick: false,
        raining: true,
    };
    for step in 0..32 {
        assert!(fire_step(&w, &reg, 9, step, [chunk], gate_off, |_, _| {
            Precipitation::Rain
        })
        .is_empty());
    }

    let rain_ctx = FireStepCtx {
        do_fire_tick: true,
        raining: true,
    };
    let mut extinguished = false;
    for step in 0..1_024 {
        for (p, b) in fire_step(&w, &reg, 9, step, [chunk], rain_ctx, |_, _| {
            Precipitation::Rain
        }) {
            assert_ne!(p, BlockPos::new(1, 1, 1), "永久蓝焰不被雨扑灭");
            if p == BlockPos::new(4, 1, 4) && b == AIR {
                extinguished = true;
            }
        }
    }
    assert!(extinguished);
    assert_eq!(fire_steps(0, 100_000).count(), 10);
}

#[test]
fn thunder_rod_attracts_within_128_pulses_and_deoxidizes_copper() {
    let reg = build_reg();
    let rod = reg.lookup(LIGHTNING_ROD_BLOCK).unwrap();
    let stone = reg.lookup("base:stone").unwrap();
    let ox = reg.lookup("base:oxidized_copper_block").unwrap();
    let weath = reg.lookup("base:weathered_copper_block").unwrap();
    let c0 = ChunkPos::new(0, 0, 0);
    let c_far = ChunkPos::new(6, 0, 0);
    let mut w = world_with(&[c0, c_far]);
    let rod_pos = BlockPos::new(4, 2, 4);
    for x in 0..16 {
        for z in 0..16 {
            w.set_block(BlockPos::new(x, 0, z), stone);
        }
    }
    w.set_block(rod_pos, rod);
    w.set_block(BlockPos::new(5, 2, 4), ox);
    w.set_block(BlockPos::new(96, 1, 4), stone);

    let within = BlockPos::new(4 + LIGHTNING_ROD_RADIUS, 2, 4);
    assert_eq!(
        find_nearest_rod(&w, &reg, within, &[c0, c_far]),
        Some(rod_pos)
    );
    let outside = BlockPos::new(5 + LIGHTNING_ROD_RADIUS, 2, 4);
    assert_eq!(find_nearest_rod(&w, &reg, outside, &[c0, c_far]), None);

    let strike = resolve_lightning(&w, &reg, BlockPos::new(96, 2, 4), &[c0, c_far], true);
    assert_eq!(strike.rod, Some(rod_pos));
    assert_eq!(strike.pos, BlockPos::new(4, 3, 4));
    assert_eq!(strike.signal_strength, LIGHTNING_ROD_SIGNAL);
    assert_eq!(strike.pulse_ms, LIGHTNING_ROD_PULSE_MS);
    assert!(strike.deoxidize.contains(&(BlockPos::new(5, 2, 4), weath)));

    let mut pulses = RodPulses::default();
    pulses.trigger(rod_pos, 1_000);
    assert_eq!(pulses.signal_at(rod_pos, 1_399), 15);
    assert_eq!(pulses.signal_at(rod_pos, 1_400), 0);

    let clear = ThunderCtx {
        thunder: false,
        do_fire_tick: true,
        chance_den: 1,
    };
    assert!(thunder_strike(&w, &reg, 55, 1, &[c0], clear).is_none());
    let storm = ThunderCtx {
        thunder: true,
        do_fire_tick: true,
        chance_den: 1,
    };
    assert_eq!(
        thunder_strike(&w, &reg, 55, 1, &[c0], storm),
        thunder_strike(&w, &reg, 55, 1, &[c0], storm)
    );
    assert_eq!(
        copper_deoxidize_name("base:exposed_copper_block").as_deref(),
        Some("base:copper_block")
    );
    assert_eq!(
        lightning_transform_for("base:spark_burst"),
        LightningTransform::ChargedBurst
    );
    assert_eq!(
        lightning_transform_for("base:unknown"),
        LightningTransform::None
    );
    assert_eq!(
        lightning_transform_for("base:mob_wanderer"),
        LightningTransform::ArcaneWanderer
    );
}

#[test]
fn find_nearest_rod_handles_extreme_coords_without_overflow() {
    let reg = build_reg();
    let rod = reg.lookup(LIGHTNING_ROD_BLOCK).unwrap();
    let far_neg = ChunkPos::new(-1_000_000_000, 0, 0);
    let mut w = world_with(&[far_neg]);
    let base = far_neg.origin();
    w.set_block(BlockPos::new(base.x + 1, 1, base.z + 1), rod);
    let target = BlockPos::new(i64::MAX, 1, 0);
    assert_eq!(find_nearest_rod(&w, &reg, target, &[far_neg]), None);
}

#[test]
fn thunder_strike_ignores_unloaded_vertical_gap() {
    let reg = build_reg();
    let stone = reg.lookup("base:stone").unwrap();
    let c0 = ChunkPos::new(0, 0, 0);
    let c2 = ChunkPos::new(0, 2, 0); // 故意留空未加载的 y=1 区块
    let mut w = world_with(&[c0, c2]);
    for x in 0..16 {
        for z in 0..16 {
            w.set_block(BlockPos::new(x, 0, z), stone);
        }
    }
    let storm = ThunderCtx {
        thunder: true,
        do_fire_tick: false,
        chance_den: 1,
    };
    let strike = thunder_strike(&w, &reg, 55, 1, &[c0, c2], storm).expect("应穿透未加载空洞落地");
    assert_eq!(strike.pos.y, 1, "不得停在未加载空洞上方的空中");
}
