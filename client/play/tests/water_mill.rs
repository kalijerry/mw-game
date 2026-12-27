//! 水力石磨：挨着水车就转，没有水车不动；比手推磨坊多出一份。
#![cfg(feature = "factory")]

mod power_support;

use mw_play::Industry;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use power_support::{at, blocks};

fn put(reg: &Registry, w: &mut World, pos: BlockPos, name: &str) {
    let block = reg.lookup(name).unwrap_or_else(|| panic!("缺少 {name}"));
    w.set_block(pos, block);
}

/// 水车在 x=5、四面有水，石磨在它东边第 `machine - 5` 格。返回磨出的铁粉。
fn ground(wheel: bool, machine: i32) -> u32 {
    let reg = blocks();
    let mut ind = Industry::new(&reg).unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.drain_events();
    if wheel {
        put(&reg, &mut w, at(5), "base:waterwheel_t0");
        for (x, y, z) in [(5, 2, 1), (5, 0, 1), (5, 1, 0), (5, 1, 2), (4, 2, 1)] {
            put(&reg, &mut w, BlockPos::new(x, y, z), "base:water");
        }
    }
    put(&reg, &mut w, at(machine), "base:water_mill");
    let events = w.drain_events();
    ind.apply(&w, &events);
    ind.tick(0.1);
    let ore = ind.items().id("iron_ore").unwrap();
    ind.with_machine(at(machine), |m| m.input.insert(ore.0, 8))
        .unwrap();
    for _ in 0..100 {
        ind.tick(0.1);
    }
    let dust = ind.items().id("iron_dust").unwrap();
    ind.read_machine(at(machine), |m| m.output.count(dust.0))
        .unwrap()
}

#[test]
fn the_wheel_turns_the_water_mill() {
    assert_eq!(ground(true, 6), 12);
    assert_eq!(ground(false, 6), 0, "没有水车磨不动");
}
