//! 畜力转盘：旁边有牲口才转，带动挨着的石磨；牲口走开就停。
#![cfg(feature = "factory")]

mod power_support;

use mw_play::Industry;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use power_support::{at, blocks};

#[test]
fn the_mill_turns_only_while_an_animal_is_close() {
    let reg = blocks();
    let mut ind = Industry::new(&reg).unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.drain_events();
    for (pos, name) in [(at(5), "base:animal_capstan"), (at(6), "base:water_mill")] {
        w.set_block(
            pos,
            reg.lookup(name).unwrap_or_else(|| panic!("缺少 {name}")),
        );
    }
    let events = w.drain_events();
    ind.apply(&w, &events);
    ind.tick(0.1);
    let ore = ind.items().id("iron_ore").unwrap();
    ind.with_machine(at(6), |m| m.input.insert(ore.0, 8))
        .unwrap();
    let dust = ind.items().id("iron_dust").unwrap();
    let mut after = |ind: &mut Industry, animals: &[BlockPos]| {
        ind.shop.factory.report_animals(animals);
        for _ in 0..30 {
            ind.tick(0.1);
        }
        ind.read_machine(at(6), |m| m.output.count(dust.0)).unwrap()
    };
    let near = at(5);
    let beside = BlockPos::new(near.x, near.y, near.z + 3);
    let far = BlockPos::new(near.x, near.y, near.z + 4);
    assert_eq!(after(&mut ind, &[]), 0, "没有牲口");
    assert_eq!(after(&mut ind, &[far]), 0, "四格外拉不到");
    let ground = after(&mut ind, &[far, beside]);
    assert!(ground > 0, "三格内就转");
    // 手上那一批磨完之后不再增加。
    let stopped = after(&mut ind, &[]);
    assert_eq!(after(&mut ind, &[]), stopped, "牲口走开就停");
}
