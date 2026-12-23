//! 不开世界的工厂台架：默认装配的方块与物品，只喂方块事件、按游戏时间推进 `FactoryState`。
#![allow(dead_code)]

use mw_factory_host::FactoryState;
use mw_machine::Dropped;
use mw_mod_logistics::site::Containers;
use mw_play::{default_blocks, default_items};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

pub struct Site {
    pub reg: Registry,
    pub world: World,
    pub state: FactoryState,
    pub chests: Containers,
}

impl Site {
    pub fn open(seed: i64) -> Self {
        let reg = default_blocks().unwrap();
        let (items, recipes) = default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, seed, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    pub fn set(&mut self, at: BlockPos, name: &str) {
        let id = self.reg.lookup(name).unwrap_or_else(|| panic!("{name}"));
        self.world.set_block(at, id);
    }

    pub fn clear(&mut self, at: BlockPos) {
        self.world.set_block(at, AIR);
    }

    /// 把积下的方块事件交给容器和工厂，返回退出来的货物。
    pub fn flush(&mut self) -> Vec<Dropped> {
        let events = self.world.drain_events();
        let mut out = self.chests.on_events(&self.world, &events);
        out.extend(self.state.on_events(&self.world, &events, &mut self.chests));
        out
    }

    /// 先交事件，再推进 `ms` 毫秒。
    pub fn step(&mut self, ms: u64) -> Vec<Dropped> {
        let out = self.flush();
        self.state.advance(ms).unwrap();
        out
    }

    /// 走 `n` 个 50 毫秒的步。
    pub fn beats(&mut self, n: usize) {
        for _ in 0..n {
            self.step(50);
        }
    }

    /// 机器窗口的状态行，和准星信息、联机窗口用同一套文字。
    pub fn status(&self, at: BlockPos) -> String {
        let window = self.state.machine_window(at, 0).expect("那里应是机器");
        mw_play::window_text::status_text(&window, &|key| key.to_owned())
    }
}
