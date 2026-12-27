//! 随地形出力的电力分片：水车数周围的水，地热井数周围的熔岩。
#![cfg(feature = "factory")]

mod power_support;

use mw_play::Industry;
use mw_world::Registry;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use power_support::{at, blocks};

fn world() -> World {
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.drain_events();
    w
}

fn put(reg: &Registry, w: &mut World, pos: BlockPos, name: &str) {
    w.set_block(
        pos,
        reg.lookup(name).unwrap_or_else(|| panic!("缺少 {name}")),
    );
}

fn output(ind: &Industry, x: i32) -> u64 {
    ind.generator_status(at(x)).unwrap().available
}

/// 把水车放在 `x`，周围放 `water` 格水，返回运行态与世界。
fn wheel_with_water(reg: &Registry, block: &str, water: usize) -> (Industry, World) {
    let mut ind = Industry::new(reg).unwrap();
    let mut w = world();
    put(reg, &mut w, at(5), block);
    let around = [
        (4, 1, 1),
        (6, 1, 1),
        (5, 2, 1),
        (5, 0, 1),
        (5, 1, 0),
        (5, 1, 2),
        (4, 2, 1),
        (6, 2, 1),
    ];
    for &(x, y, z) in around.iter().take(water) {
        put(reg, &mut w, BlockPos::new(x, y, z), "base:water");
    }
    let events = w.drain_events();
    ind.apply(&w, &events);
    ind.tick(0.1);
    (ind, w)
}

#[test]
fn waterwheel_output_follows_the_water_around_it() {
    let reg = blocks();
    let (dry, _) = wheel_with_water(&reg, "base:waterwheel_t1", 0);
    assert_eq!(output(&dry, 5), 0, "没有水不出力");
    let (wet, _) = wheel_with_water(&reg, "base:waterwheel_t1", 4);
    assert_eq!(output(&wet, 5), 6, "每格水 1.5 单位，四格 6");
    let (full, _) = wheel_with_water(&reg, "base:waterwheel_t1", 8);
    assert_eq!(output(&full, 5), 12);
}

#[test]
fn waterwheel_follows_water_added_and_removed_later() {
    let reg = blocks();
    let (mut ind, mut w) = wheel_with_water(&reg, "base:waterwheel_t1", 2);
    assert_eq!(output(&ind, 5), 3);
    put(&reg, &mut w, BlockPos::new(5, 1, 0), "base:water");
    let events = w.drain_events();
    ind.apply(&w, &events);
    ind.tick(0.1);
    assert_eq!(output(&ind, 5), 4);
    w.set_block(BlockPos::new(4, 1, 1), AIR);
    let events = w.drain_events();
    ind.apply(&w, &events);
    ind.tick(0.1);
    assert_eq!(output(&ind, 5), 3);
}

#[test]
fn waterwheel_charges_a_battery_over_a_cable() {
    let reg = blocks();
    let mut ind = Industry::new(&reg).unwrap();
    let mut w = world();
    put(&reg, &mut w, at(3), "base:waterwheel_t1");
    put(&reg, &mut w, at(4), "base:cable_t1");
    put(&reg, &mut w, at(5), "base:battery");
    for p in [
        (3, 2, 1),
        (3, 0, 1),
        (3, 1, 0),
        (3, 1, 2),
        (2, 1, 1),
        (2, 2, 1),
        (2, 0, 1),
        (3, 2, 2),
    ] {
        put(&reg, &mut w, BlockPos::new(p.0, p.1, p.2), "base:water");
    }
    let events = w.drain_events();
    ind.apply(&w, &events);
    for _ in 0..100 {
        ind.tick(0.1);
    }
    // 十秒，每秒 12 单位，存入 120 单位。
    let stored = ind.storage_status(at(5)).unwrap().stored;
    assert_eq!(stored, 120_000);
}

#[test]
fn a_flywheel_fills_within_minutes_and_a_salt_store_keeps_taking() {
    let reg = blocks();
    let mut stored = Vec::new();
    for (block, tier) in [("base:flywheel_t2", 2), ("base:salt_heat_store_t3", 3)] {
        let mut ind = Industry::new(&reg).unwrap();
        let mut w = world();
        put(&reg, &mut w, at(3), &format!("base:solar_panel_t{tier}"));
        put(&reg, &mut w, at(4), &format!("base:cable_t{tier}"));
        put(&reg, &mut w, at(5), block);
        let events = w.drain_events();
        ind.apply(&w, &events);
        for _ in 0..600 {
            ind.tick(1.0);
        }
        stored.push(ind.storage_status(at(5)).unwrap().stored);
    }
    // 同档光伏板晒十分钟后：飞轮停在 3600 单位的上限附近（还在漏），熔盐罐远没装满。
    assert!(
        stored[0] <= 3_600_000 && stored[0] > 3_000_000,
        "{stored:?}"
    );
    assert!(stored[1] > 3_600_000, "{stored:?}");
}

#[test]
fn geothermal_well_follows_the_lava_beside_it() {
    let reg = blocks();
    let block = "base:geothermal_well_t1";
    let (mut ind, mut w) = wheel_with_water(&reg, block, 8);
    assert_eq!(output(&ind, 5), 0, "水不是热源");
    let mut step = |w: &mut World, cell: BlockPos, name: &str| {
        put(&reg, w, cell, name);
        let events = w.drain_events();
        ind.apply(w, &events);
        ind.tick(0.1);
        output(&ind, 5)
    };
    assert_eq!(step(&mut w, BlockPos::new(4, 1, 1), "base:lava"), 10);
    assert_eq!(step(&mut w, BlockPos::new(6, 1, 1), "base:lava_flow1"), 20);
    assert_eq!(step(&mut w, BlockPos::new(5, 1, 0), "base:lava"), 30);
    assert_eq!(
        step(&mut w, BlockPos::new(5, 1, 2), "base:lava"),
        30,
        "封顶 30"
    );
}
