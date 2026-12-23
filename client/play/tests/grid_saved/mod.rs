//! 带存档的工场台架：发电机、十六格电缆和破碎机横跨连续三个区块，
//! 地形与工场状态同一代存盘，读回时一个区块都不在场。

use mw_factory_host::FactoryState;
use mw_machine::{Machine, MachineState};
use mw_mod_logistics::site::Containers;
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR, CHUNK_SIZE};
use std::path::{Path, PathBuf};

const END: i32 = CHUNK_SIZE + 1;
/// 发电机在第一个区块的最后一格。
const START: BlockPos = BlockPos::new(-1, 4, 8);
/// 破碎机在第三个区块。
pub fn crusher_at() -> BlockPos {
    START.offset([END, 0, 0])
}

#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub crusher: MachineState,
    pub fuel: u64,
    pub stored: u64,
    pub terminals: usize,
    pub machines: usize,
}

pub struct Site {
    pub reg: Registry,
    pub world: World,
    pub state: FactoryState,
    chests: Containers,
    /// 移出去的区块，回来时原样放回。
    away: Vec<(ChunkPos, Chunk)>,
}

pub fn state(reg: &Registry, store: Option<&mut DirStore>) -> Result<FactoryState, String> {
    let (items, recipes) = mw_play::default_items().unwrap();
    FactoryState::open(reg, items, &recipes, 1, store).map(|s| s.0)
}

fn chunks() -> [ChunkPos; 3] {
    [-1, 0, 1].map(|x| ChunkPos::new(x, 0, 0))
}

pub fn temp(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("mw-grid-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    path
}

impl Site {
    /// 放好工场，加一块煤和六个铜矿。
    pub fn open() -> Self {
        let reg = mw_play::default_blocks().unwrap();
        let state = state(&reg, None).unwrap();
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
            world.set_block(START.offset([dx, 0, 0]), reg.lookup(name).unwrap());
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
        let put = |m: &mut Machine| m.input.insert(ore, 6);
        assert_eq!(s.state.industry.with_machine(crusher_at(), put), Some(6));
        s
    }

    pub fn feed(&mut self) {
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

    /// 地形与工场状态同一代写进 `dir`。
    pub fn save(&mut self, dir: &Path) {
        let mut store = match dir.join("world.txt").exists() {
            true => DirStore::open(dir, &self.reg).unwrap(),
            false => DirStore::create(dir, &self.reg, Default::default()).unwrap(),
        };
        store.begin_batch();
        for pos in chunks() {
            let away = self.away.iter().find(|c| c.0 == pos).map(|c| &c.1);
            if let Some(chunk) = away.or_else(|| self.world.chunk(pos)) {
                store.put(pos, chunk);
            }
        }
        assert!(self.state.save_domains(&mut store).is_empty());
        // 真实宿主总会写运行时域；工场位置索引以它为准判断是不是完整的一代。
        store.write_state("runtime_local", &[0]).unwrap();
        store.flush().unwrap();
    }

    /// 丢掉运行态，从 `dir` 读回来。读回时一个区块都不在场。
    pub fn load(&mut self, dir: &Path) {
        let now = self.state.industry.now_ms();
        let mut store = DirStore::open(dir, &self.reg).unwrap();
        self.state = state(&self.reg, Some(&mut store)).unwrap();
        self.state.align(now, &mut store).unwrap();
        self.chests = Containers::new(&self.reg, 64);
        self.world = World::new();
        self.away = chunks()
            .into_iter()
            .map(|pos| {
                let saved = store.get(pos).unwrap();
                (pos, saved.unwrap_or_else(|| Chunk::filled(AIR)))
            })
            .collect();
    }

    /// 分 `steps` 步推进，每步之后喂这一刻的世界事件。
    pub fn run(&mut self, total_ms: u64, steps: u64) {
        assert_eq!(total_ms % steps, 0);
        for _ in 0..steps {
            self.state
                .advance_scheduled(total_ms / steps, None, |_| {})
                .unwrap();
            self.feed();
        }
    }

    pub fn snapshot(&self, now: u64) -> Snapshot {
        assert_eq!(self.state.industry.now_ms(), now);
        let crusher = self
            .state
            .industry
            .read_machine(crusher_at(), Machine::capture)
            .expect("地形未流入时也应能读取已接单机器");
        let factory = &self.state.industry.shop.factory;
        let (power, plant) = (&factory.power, &factory.plant);
        let terminals = power.positions();
        let (mut fuel, mut stored) = (0u64, 0u64);
        for &at in &terminals {
            if let Some(g) = power.generator_view(plant.grid(), plant.flows(), at) {
                fuel = fuel.saturating_add(g.fuel);
            }
            if let Some(b) = power.storage_view(plant.grid(), plant.flows(), at) {
                stored = stored.saturating_add(b.stored);
            }
        }
        Snapshot {
            crusher,
            fuel,
            stored,
            terminals: terminals.len(),
            machines: factory.machines.positions().len(),
        }
    }
}
