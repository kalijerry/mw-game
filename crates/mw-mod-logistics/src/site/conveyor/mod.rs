//! 世界里的传送带与机械臂。
//!
//! 搬运规则在 [`mw_logistics::conveyor`]，本模块只做接线：按方块事件记下格子和朝向，
//! 给两头的箱子、机器开句柄（与直插方块相同），挂到工厂时钟上，拆掉时交还带上的货。
//! 哪些格子被传动直接碰到由宿主经 [`Conveyor::power`] 告诉它。

use super::containers::ChestAccess;
use super::endpoint::{open_device, open_store};
use mw_logistics::client::Shared;
use mw_logistics::conveyor::Cell;
use mw_machine::{Dropped, Factory};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod dig;
mod probe;
pub use probe::Survey;
mod run;
mod save;
mod view;

/// 状态变体序号对应的货物去向：背对放下它的玩家。
const DIRS: [[i32; 3]; 4] = [[0, 0, 1], [-1, 0, 0], [0, 0, -1], [1, 0, 0]];
const NEAR: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];
/// （方块名，是不是机械臂，是不是采石机）。
const KINDS: [(&str, bool, bool); 3] = [
    ("base:conveyor", false, false),
    ("base:robot_arm", true, false),
    ("base:quarry", true, true),
];

/// 刷石机：和采石机一样往前递货，但不用传动，也不往下挖。
const MAKER: &str = "base:cobble_maker";
/// 矿井设备，下标即 [`mw_mine::Services`] 里的顺序。
const GEAR: [&str; 5] = [
    "base:mine_fan",
    "base:mine_pump",
    "base:mine_hoist",
    "base:mine_crusher",
    "base:mine_probe",
];
/// 探矿钻在 [`GEAR`] 里的下标。
const PROBE: usize = 4;

/// 世界里所有传送带、机械臂、采石机与刷石机。
pub struct Conveyor {
    blocks: BTreeMap<BlockId, (bool, bool, u8)>,
    /// 刷石机各个朝向的方块。
    makers: BTreeSet<BlockId>,
    /// 采石机挖得动的方块和挖出的物品键。
    ground: dig::Ground,
    /// 矿井设备方块和它在 [`GEAR`] 里的下标。
    gear: BTreeMap<BlockId, usize>,
    /// 版本规则：不分层限产、不用房柱法，深部只在垫了充填料时挖。
    simple_mining: bool,
    shared: Shared<run::RunSet>,
    item_count: u32,
    dirty: bool,
}

impl Conveyor {
    /// 把运行集挂到工厂时钟上。
    pub fn new(factory: &mut Factory, item_count: usize) -> Self {
        let shared: Shared<run::RunSet> = Arc::default();
        factory
            .plant
            .add_client(Box::new(run::SharedRuns(shared.clone())));
        Self {
            blocks: BTreeMap::new(),
            makers: BTreeSet::new(),
            ground: dig::Ground::default(),
            gear: BTreeMap::new(),
            simple_mining: false,
            shared,
            item_count: item_count as u32,
            dirty: false,
        }
    }

    /// 从方块表认出传送带和机械臂的各个朝向。
    pub fn bind_blocks(&mut self, registry: &dyn BlockRegistry) {
        self.ground = dig::Ground::bind(registry);
        let gear = GEAR.iter().enumerate();
        self.gear = gear
            .filter_map(|(i, name)| Some((registry.lookup(name)?, i)))
            .collect();
        for (name, arm, digs) in KINDS {
            let Some(first) = registry.lookup(name) else {
                continue;
            };
            for i in 0..DIRS.len() as u8 {
                if let Some(id) = registry.variant(first, i) {
                    self.blocks.insert(id, (arm, digs, i));
                }
            }
        }
        let Some(first) = registry.lookup(MAKER) else {
            return;
        };
        for i in 0..DIRS.len() as u8 {
            if let Some(id) = registry.variant(first, i) {
                self.blocks.insert(id, (true, true, i));
                self.makers.insert(id);
            }
        }
    }

    /// 靠传动走的方块（刷石机不用传动）。要先 [`Self::bind_blocks`]。
    pub fn driven_blocks(&self) -> impl Iterator<Item = BlockId> + '_ {
        let all = self.blocks.keys().copied();
        all.filter(|id| !self.makers.contains(id))
    }

    /// 按版本规则关掉矿井的分层限产和房柱法。
    pub fn set_simple_mining(&mut self, simple: bool) {
        self.simple_mining = simple;
    }

    /// 一格传送带或机械臂现在的样子。
    pub fn cell(&self, pos: BlockPos) -> Option<Cell> {
        self.read().cells.get(&pos).copied()
    }

    /// 一个都没有时宿主不必算传动。矿井设备也算：只摆一台探矿钻时照样要知道它接没接上。
    pub fn is_empty(&self) -> bool {
        let set = self.read();
        set.cells.is_empty() && set.gear.is_empty()
    }

    /// 宿主给出传动直接碰到的格子。
    pub fn power(&mut self, direct: &BTreeSet<BlockPos>) {
        self.write().power(direct);
    }

    /// 这个方块是不是传送带或机械臂。
    pub fn is_block(&self, block: BlockId) -> bool {
        self.blocks.contains_key(&block) || self.gear.contains_key(&block)
    }

    /// 世界事件：记下放置和朝向，拆掉的格子把带上的货交还。
    pub fn note(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let mut back = Vec::new();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    back.extend(self.place(pos, new));
                    let near = NEAR.iter().map(|s| pos.offset(*s));
                    let set = self.read();
                    let touched = near.into_iter().any(|p| set.cells.contains_key(&p));
                    drop(set);
                    self.dirty |= touched;
                }
                WorldEvent::ChunkLoaded(c) => back.extend(self.load_chunk(world, c)),
                _ => {}
            }
        }
        back
    }

    /// 让一格的记录与方块一致。
    fn place(&mut self, pos: BlockPos, block: BlockId) -> Option<Dropped> {
        let maker = self.makers.contains(&block);
        let mut set = self.write();
        let maker_changed = match maker {
            true => set.makers.insert(pos),
            false => set.makers.remove(&pos),
        };
        let gear_changed = match self.gear.get(&block) {
            Some(&kind) => set.gear.insert(pos, kind) != Some(kind),
            None => set.gear.remove(&pos).is_some(),
        };
        let (changed, back) = match self.blocks.get(&block) {
            Some(&(arm, digs, i)) => {
                let dir = DIRS[usize::from(i)];
                let cell = set.cells.entry(pos).or_insert(Cell::new(arm, dir));
                (cell.arm, cell.digs, cell.dir) = (arm, digs, dir);
                (true, None)
            }
            None => match set.cells.remove(&pos) {
                Some(cell) => (true, run::dropped(pos, &cell)),
                None => (false, None),
            },
        };
        if changed || maker_changed || gear_changed {
            set.turned_from = None;
            set.plan = None;
        }
        drop(set);
        self.dirty |= changed;
        back
    }

    /// 区块载入时按实际方块对一遍：载入前放下或拆掉的格子不会有改动事件。
    fn load_chunk(&mut self, world: &World, c: ChunkPos) -> Vec<Dropped> {
        self.dirty |= !self.is_empty();
        let Some(chunk) = world.chunk(c) else {
            return Vec::new();
        };
        let slab = mw_world::chunk_slab(c);
        let stale: Vec<BlockPos> = {
            let set = self.read();
            let cells = set.cells.range(slab.clone()).map(|(&p, _)| p);
            let gear = set.gear.range(slab).map(|(&p, _)| p);
            cells.chain(gear).filter(|p| p.chunk() == c).collect()
        };
        let has = chunk.present().any(|b| self.is_block(b));
        if !has && stale.is_empty() {
            return Vec::new();
        }
        let origin = c.origin();
        let mut cells = Vec::new();
        chunk.for_each_matching(
            |b| self.is_block(b),
            |l, b| cells.push((origin.offset([l.x.into(), l.y.into(), l.z.into()]), b)),
        );
        cells.extend(stale.into_iter().filter_map(|p| Some((p, world.block(p)?))));
        cells
            .into_iter()
            .filter_map(|(pos, block)| self.place(pos, block))
            .collect()
    }

    /// 重新给两头开句柄。没载入的区块里的格子连同货一起留着。
    pub fn rebuild<C: ChestAccess>(&mut self, world: &World, factory: &Factory, chests: &mut C) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let ends: Vec<(BlockPos, BlockPos, bool)> = {
            let set = self.read();
            let cells = &set.cells;
            let outside = move |p: BlockPos| !cells.contains_key(&p);
            set.cells
                .iter()
                .filter(|(&p, _)| world.block(p).is_some())
                .flat_map(|(&p, c)| {
                    let take =
                        (c.arm && !c.digs && outside(c.back(p))).then(|| (p, c.back(p), true));
                    let give = outside(c.front(p)).then(|| (p, c.front(p), false));
                    // 刷石机往挨着的任何一只容器出货，六面都开句柄。
                    let sides = set.makers.contains(&p).then_some(run::SIDES);
                    let sides = sides.into_iter().flatten().map(move |s| p.offset(s));
                    let sides = sides.filter(|&e| outside(e)).map(move |e| (p, e, false));
                    take.into_iter().chain(give).chain(sides)
                })
                .collect()
        };
        let mut stores = run::Stores::default();
        for (at, end, source) in ends {
            let from = source.then_some(self.item_count);
            let store = open_store(factory, chests, world, end, at, from)
                .or_else(|| open_device(chests, world, end, at));
            if let Some(store) = store {
                stores.insert((at, end), store);
            }
        }
        self.write().stores = stores;
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, run::RunSet> {
        self.shared.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, run::RunSet> {
        self.shared.write().unwrap_or_else(|e| e.into_inner())
    }
}
