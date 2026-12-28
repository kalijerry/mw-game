//! 采石机和矿井设备测试共用的场地。
#![allow(dead_code)]

use super::power_support::blocks;
use mw_play::{Conduits, Containers, Industry};
use mw_world::Registry;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};

pub const AT: BlockPos = BlockPos::new(8, 20, 8);
pub const CHEST: BlockPos = BlockPos::new(9, 20, 8);
pub const WHEEL: BlockPos = BlockPos::new(8, 20, 9);

pub struct Fx {
    pub reg: Registry,
    pub world: World,
    pub ind: Industry,
    pub cond: Conduits,
    pub cont: Containers,
}

impl Fx {
    pub fn new(wheel: bool) -> Self {
        let reg = blocks();
        let ind = Industry::new(&reg).unwrap();
        let cond = Conduits::new(&reg);
        let cont = Containers::new(&reg, 64);
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 1, 0), Chunk::filled(AIR));
        world.drain_events();
        let mut fx = Self {
            reg,
            world,
            ind,
            cond,
            cont,
        };
        // 第一层：一圈石头里夹一块木板和一块铜矿。
        for x in 6..=10 {
            for z in 6..=10 {
                fx.put(BlockPos::new(x, 19, z), "base:stone");
            }
        }
        fx.put(BlockPos::new(7, 19, 6), "base:planks");
        fx.put(BlockPos::new(6, 19, 6), "base:ore_copper");
        fx.put(AT, "base:quarry:west");
        fx.put(CHEST, "base:chest");
        if wheel {
            fx.put(WHEEL, "base:waterwheel_t1");
            for (x, y, z) in [(8, 21, 9), (7, 20, 9), (9, 20, 9), (8, 20, 10)] {
                fx.put(BlockPos::new(x, y, z), "base:water");
            }
        }
        assert!(fx.settle().is_empty());
        fx
    }

    pub fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self
            .reg
            .lookup(name)
            .unwrap_or_else(|| panic!("缺少 {name}"));
        self.world.set_block(pos, id);
    }

    pub fn settle(&mut self) -> Vec<(u32, u32)> {
        let events = self.world.drain_events();
        self.cond.on_events(&self.world, &events);
        let mut drops = self.cont.on_events(&self.world, &events);
        drops.extend(self.ind.apply_with_pipes(
            &self.world,
            &mut self.cond,
            &mut self.cont,
            &events,
        ));
        drops.into_iter().flat_map(|d| d.items).collect()
    }

    pub fn run(&mut self, steps: u32) {
        for _ in 0..steps {
            self.ind.tick(0.1);
            for (pos, id) in self.ind.dig_quarries(&self.world) {
                self.world.set_block(pos, id);
            }
            self.settle();
        }
    }

    pub fn count(&mut self, key: &str) -> u32 {
        let item = self.ind.items().id(key).unwrap().0;
        let chest = self.cont.chest_at(&self.world, CHEST).unwrap();
        let n = chest.read().unwrap().count_of(item);
        n
    }

    pub fn is(&self, pos: BlockPos, name: &str) -> bool {
        self.world.block(pos) == self.reg.lookup(name)
    }
}

/// 采石机下面接上三层空区块。
pub fn deep_world() -> Fx {
    let mut fx = Fx::new(true);
    for y in [0, -1, -2] {
        fx.world
            .insert_chunk(ChunkPos::new(0, y, 0), Chunk::filled(AIR));
    }
    fx.world.drain_events();
    fx
}

/// 装一台设备和带它的水车，水车除设备那一面外浸在水里。
pub fn driven_gear(fx: &mut Fx, name: &str, at: BlockPos, wheel: BlockPos) {
    fx.put(at, name);
    fx.put(wheel, "base:waterwheel_t1");
    for [dx, dy, dz] in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, 0, 1], [0, 0, -1]] {
        let side = wheel.offset([dx, dy, dz]);
        if fx.world.block(side) == Some(AIR) {
            fx.put(side, "base:water");
        }
    }
}
