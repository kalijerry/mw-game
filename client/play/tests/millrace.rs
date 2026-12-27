//! 水渠带轮子：引水口比轮子高，上射水轮就带得动挨着的石磨；渠挖平了不转。
#![cfg(feature = "factory")]

mod power_support;

use mw_play::Industry;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use power_support::{at, blocks};

/// 水源、两段衬砌渠、轮子、石磨排成一行；`fall` 是轮子比渠低几格。返回磨出的铁粉。
fn ground(fall: i64) -> u32 {
    let reg = blocks();
    let mut ind = Industry::new(&reg).unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.drain_events();
    let origin = at(3);
    let cell = |dx: i64, dy: i64| BlockPos::new(origin.x + dx, origin.y + 5 + dy, origin.z);
    let mill = cell(4, -fall);
    for (pos, name) in [
        (cell(0, 0), "base:water"),
        (cell(1, 0), "base:lined_race"),
        (cell(2, 0), "base:lined_race"),
        (cell(3, -fall), "base:overshot_wheel"),
        (mill, "base:water_mill"),
    ] {
        w.set_block(
            pos,
            reg.lookup(name).unwrap_or_else(|| panic!("缺少 {name}")),
        );
    }
    let events = w.drain_events();
    ind.apply(&w, &events);
    ind.tick(0.1);
    let ore = ind.items().id("iron_ore").unwrap();
    ind.with_machine(mill, |m| m.input.insert(ore.0, 8))
        .unwrap();
    for _ in 0..100 {
        ind.tick(0.1);
    }
    let dust = ind.items().id("iron_dust").unwrap();
    ind.read_machine(mill, |m| m.output.count(dust.0)).unwrap()
}

#[test]
fn water_falling_onto_the_wheel_runs_the_mill() {
    assert_eq!(ground(0), 0, "平渠没有落差");
    assert!(ground(1) > 0, "落一格就转");
}
