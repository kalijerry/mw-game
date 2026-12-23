//! 电力分片测试共用的小工具：开局、方块行、内存存档。
#![cfg(feature = "factory")]
#![allow(dead_code)]

use mw_save::{SaveError, StateStore};
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};
use std::collections::HashMap;

/// 游戏默认装配出的方块表。
pub fn blocks() -> Registry {
    mw_play::default_blocks().unwrap()
}

pub fn at(x: i32) -> BlockPos {
    BlockPos::new(coord(x), 1, 1)
}

pub fn row(reg: &Registry, put: &[(i32, &str)]) -> (World, Vec<WorldEvent>) {
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    for &(x, name) in put {
        world.set_block(
            at(x),
            reg.lookup(name).unwrap_or_else(|| panic!("缺少 {name}")),
        );
    }
    let events = world.drain_events();
    (world, events)
}

#[derive(Default)]
pub struct Mem(HashMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, d: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(d).cloned())
    }
    fn write_state(&mut self, d: &str, b: &[u8]) -> Result<(), SaveError> {
        self.0.insert(d.to_string(), b.to_vec());
        Ok(())
    }
}
