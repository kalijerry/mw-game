//! 不开世界的工场台架：发电机、十六格电缆和破碎机横跨连续三个区块，
//! 直接驱动单机与服务端共用的工厂线。
#![allow(dead_code)]

use mw_factory_host::FactoryState;
use mw_machine::{Machine, MachineState};
use mw_mod_logistics::site::Containers;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR, CHUNK_SIZE};
use std::path::Path;

const END: i32 = CHUNK_SIZE + 1;
/// 发电机在第一个区块的最后一格。
const START: BlockPos = BlockPos::new(-1, 4, 8);

pub struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    /// 移出去的区块，回来时原样放回。
    away: Vec<(ChunkPos, Chunk)>,
}

fn state(reg: &Registry, store: Option<&mut DirStore>) -> FactoryState {
    let (items, recipes) = mw_play::default_items().unwrap();
    FactoryState::open(reg, items, &recipes, 1, store)
        .unwrap()
        .0
}

fn chunks() -> [ChunkPos; 3] {
    [
        ChunkPos::new(-1, 0, 0),
        ChunkPos::new(0, 0, 0),
        ChunkPos::new(1, 0, 0),
    ]
}

impl Site {
    /// 放好工场，加一块煤和六个铜矿。
    pub fn open() -> Self {
        let reg = mw_play::default_blocks().unwrap();
        let state = state(&reg, None);
        let mut world = World::new();
        for pos in chunks() {
            world.insert_chunk(pos, Chunk::filled(AIR));
        }
        world.drain_events();
        for dx in 0..=END {
            let name = match dx {
                0 => "base:generator",
                END => "base:crusher",
                _ => "base:cable",
            };
            let id = reg.lookup(name).unwrap();
            world.set_block(START.offset([dx, 0, 0]), id);
        }
        let chests = Containers::new(&reg, 64);
        let mut s = Self {
            reg,
            world,
            state,
            chests,
            away: Vec::new(),
        };
        s.feed();
        assert_eq!(s.state.industry.add_fuel(START, "coal", 1), 1);
        let ore = s.state.industry.items().id("copper_ore").unwrap().0;
        let crusher = START.offset([END, 0, 0]);
        let put = |m: &mut Machine| m.input.insert(ore, 6);
        assert_eq!(s.state.industry.with_machine(crusher, put), Some(6));
        s
    }

    fn feed(&mut self) {
        let events = self.world.drain_events();
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    /// 工场所在的三个区块全部移出。
    pub fn evict(&mut self) {
        for pos in chunks() {
            let chunk = self.world.remove_chunk(pos).expect("区块应在");
            self.away.push((pos, chunk));
        }
        self.feed();
    }

    /// 区块流回来。
    pub fn restore(&mut self) {
        for (pos, chunk) in std::mem::take(&mut self.away) {
            self.world.insert_chunk(pos, chunk);
        }
        self.feed();
    }

    /// 存进 `dir`，丢掉运行态再读回来；区块按服务端的做法重新喂给工厂线。
    pub fn reopen(&mut self, dir: &Path) {
        let _ = std::fs::remove_dir_all(dir);
        let now = self.state.industry.now_ms();
        let mut store = DirStore::create(dir, &self.reg, Default::default()).unwrap();
        store.begin_batch();
        assert!(self.state.save_domains(&mut store).is_empty());
        store.flush().unwrap();
        let evicted = !self.away.is_empty();
        self.restore();
        self.state = state(&self.reg, Some(&mut store));
        self.state.align(now, &mut store).unwrap();
        self.chests = Containers::new(&self.reg, 64);
        // 把区块移出再放回，新运行态由区块加载事件认领存下的机器。
        self.evict();
        self.restore();
        if evicted {
            self.evict();
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// 分 `steps` 步推进，每步之后喂这一刻的世界事件。
    pub fn run(&mut self, total_ms: u64, steps: u64, pool: Option<&mw_runtime::SimPool>) {
        assert_eq!(total_ms % steps, 0);
        for _ in 0..steps {
            self.state
                .advance_scheduled(total_ms / steps, pool, |_| {})
                .unwrap();
            self.feed();
        }
    }

    pub fn now_ms(&self) -> u64 {
        self.state.industry.now_ms()
    }

    pub fn crusher(&self) -> MachineState {
        let pos = START.offset([END, 0, 0]);
        self.state
            .industry
            .read_machine(pos, Machine::capture)
            .expect("区块不在时也应能读取已接单机器")
    }

    pub fn fuel(&self) -> u64 {
        self.state
            .industry
            .generator_fuel(START)
            .expect("发电机")
            .fuel
    }
}
