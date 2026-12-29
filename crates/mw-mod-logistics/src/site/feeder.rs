//! 漏斗给机器喂料、从机器下方接走成品。
//!
//! 漏斗与箱子、熔炉、合成器之间的搬运由宿主按底座规则做，它们不认识工业机器；本模块只补上
//! 一头是机器的搬运，所以同一件货不会被两边各搬一次。节拍与底座漏斗相同：每个周期先向出口
//! 送一件，再从正上方取一件，都在工厂时钟上，单机与服务端结果一致。货始终在漏斗或机器里，
//! 仅记录最近一个周期搬动的货供画面显示，不参与生产也不存档。

use super::containers::ChestAccess;
use super::endpoint::open_store;
use super::pipes::CargoPlace;
use mw_logistics::client::Shared;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::Factory;
use mw_power::{LoadReq, Power, PowerClient};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, World, WorldEvent};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 两次搬运之间的游戏毫秒数，与底座漏斗相同。
pub const FEEDER_PERIOD_MS: u64 = 400;

/// 漏斗各朝向的方块名与出口方向。
const SPOUTS: [(&str, [i32; 3]); 5] = [
    ("base:hopper", [0, 0, -1]),
    ("base:hopper_east", [1, 0, 0]),
    ("base:hopper_south", [0, 0, 1]),
    ("base:hopper_west", [-1, 0, 0]),
    ("base:hopper_floor", [0, -1, 0]),
];
const UP: [i32; 3] = [0, 1, 0];

type Store = Shared<dyn ItemStore>;

/// 一次搬运：漏斗格、来源格、去处格、句柄、是不是从机器里取成品。
pub(super) struct Link {
    pub(super) hopper: BlockPos,
    pub(super) from_pos: BlockPos,
    pub(super) to_pos: BlockPos,
    pub(super) from: Store,
    pub(super) to: Store,
    pub(super) product: bool,
}

type MoveKey = (BlockPos, BlockPos, BlockPos);

#[derive(Default)]
pub(super) struct RunSet {
    pub(super) links: Vec<Link>,
    /// 上次走到哪个时刻，同一时刻不走两次。
    last_ms: u64,
    /// 最近一次接走成品的时刻。
    product_ms: Option<u64>,
    /// 最近一个周期搬动过的货（物品编号，搬运时刻），仅用于画面，不存档。
    moves: BTreeMap<MoveKey, (u32, u64)>,
}

/// 搬一件：按来源的次序找第一种对方肯收的物品，成功返回物品编号。
fn pass(link: &Link) -> Option<u32> {
    if Arc::ptr_eq(&link.from, &link.to) {
        return None;
    }
    let mut from = link.from.write().unwrap_or_else(|e| e.into_inner());
    let mut to = link.to.write().unwrap_or_else(|e| e.into_inner());
    let mut refused = Vec::new();
    while let Some(Stack { item, .. }) = from.peek(&|i| !refused.contains(&i)) {
        if to.give(Stack { item, count: 1 }) == 1 {
            if from.take(1, &|i| i == item).is_none() {
                // 看得见却取不出：把刚放进去的收回来。
                to.take(1, &|i| i == item);
                return None;
            }
            return Some(item);
        }
        refused.push(item);
    }
    None
}

pub(super) struct SharedRuns(pub(super) Shared<RunSet>);

impl PowerClient for SharedRuns {
    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let set = self.0.read().unwrap_or_else(|e| e.into_inner());
        (!set.links.is_empty()).then(|| (now_ms / FEEDER_PERIOD_MS + 1) * FEEDER_PERIOD_MS)
    }

    fn step(&mut self, now_ms: u64, _granted: &[Power]) {
        // 只在周期边界走，别的客户端把时间切得多细都一样。
        let mut set = self.0.write().unwrap_or_else(|e| e.into_inner());
        if now_ms % FEEDER_PERIOD_MS != 0 || now_ms == set.last_ms {
            return;
        }
        let set = &mut *set;
        set.last_ms = now_ms;
        set.moves
            .retain(|_, &mut (_, at)| at <= now_ms && now_ms - at < FEEDER_PERIOD_MS);
        let mut product = false;
        for link in &set.links {
            if let Some(item) = pass(link) {
                set.moves
                    .insert((link.hopper, link.from_pos, link.to_pos), (item, now_ms));
                product |= link.product;
            }
        }
        if product {
            set.product_ms = Some(now_ms);
        }
    }
}

/// 世界里挨着机器的漏斗。
pub struct Feeders {
    blocks: BTreeMap<BlockId, [i32; 3]>,
    /// 每个漏斗的出口方向。
    cells: BTreeMap<BlockPos, [i32; 3]>,
    pub(super) shared: Shared<RunSet>,
    item_count: u32,
    dirty: bool,
}

impl Feeders {
    /// 把运行集挂到工厂时钟上。
    pub fn new(factory: &mut Factory, item_count: usize) -> Self {
        let shared: Shared<RunSet> = Arc::default();
        factory
            .plant
            .add_client(Box::new(SharedRuns(shared.clone())));
        Self {
            blocks: BTreeMap::new(),
            cells: BTreeMap::new(),
            shared,
            item_count: item_count as u32,
            dirty: false,
        }
    }

    /// 从方块表认出漏斗的各个朝向。
    pub fn bind_blocks(&mut self, registry: &dyn BlockRegistry) {
        self.blocks = SPOUTS
            .iter()
            .filter_map(|&(name, out)| Some((registry.lookup(name)?, out)))
            .collect();
    }

    /// 最近一次从机器里接走成品是工厂时钟的哪个时刻。
    pub fn last_product_ms(&self) -> Option<u64> {
        let set = self.shared.read().unwrap_or_else(|e| e.into_inner());
        set.product_ms
    }

    /// 最近一个周期内漏斗搬动过的货，按时刻 `now_ms` 给出画面位置；过期自动消失。
    pub fn cargo_places(&self, now_ms: u64) -> Vec<CargoPlace> {
        let arr = |p: BlockPos| [p.x, p.y, p.z];
        let set = self.shared.read().unwrap_or_else(|e| e.into_inner());
        set.moves
            .iter()
            .filter_map(|(&(hopper, from, to), &(item, moved_at))| {
                let elapsed = now_ms.checked_sub(moved_at)?;
                (elapsed < FEEDER_PERIOD_MS).then(|| CargoPlace {
                    cell: arr(hopper),
                    from: Some(arr(from)),
                    to: Some(arr(to)),
                    permille: (elapsed * 1000 / FEEDER_PERIOD_MS) as u32,
                    rate: (1_000_000 / FEEDER_PERIOD_MS) as u32,
                    item,
                    count: 1,
                })
            })
            .collect()
    }

    /// 世界事件：记下漏斗，它和邻格有变化就重新找两头。
    pub fn note(&mut self, world: &World, events: &[WorldEvent]) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    self.place(pos, new);
                    let near = |s: [i32; 3]| self.cells.contains_key(&pos.offset(s));
                    self.dirty |=
                        near([0, -1, 0]) || SPOUTS.iter().any(|(_, o)| near(o.map(|v| -v)));
                }
                WorldEvent::ChunkLoaded(c) => self.load_chunk(world, c),
                _ => {}
            }
        }
    }

    fn place(&mut self, pos: BlockPos, block: BlockId) {
        self.dirty |= match self.blocks.get(&block) {
            Some(&out) => self.cells.insert(pos, out) != Some(out),
            None => self.cells.remove(&pos).is_some(),
        };
    }

    /// 区块载入时按实际方块对一遍：载入前放下或拆掉的漏斗不会有改动事件。
    fn load_chunk(&mut self, world: &World, c: ChunkPos) {
        let Some(chunk) = world.chunk(c) else {
            return;
        };
        self.cells.retain(|p, _| p.chunk() != c);
        if chunk.palette().iter().any(|b| self.blocks.contains_key(b)) {
            let origin = c.origin();
            for (l, b) in chunk.iter() {
                if let Some(&out) = self.blocks.get(&b) {
                    let at = origin.offset([l.x.into(), l.y.into(), l.z.into()]);
                    self.cells.insert(at, out);
                }
            }
        }
        // 机器可能在刚载入的区块里，漏斗在隔壁。
        self.dirty = true;
    }

    /// 重新给两头开句柄。两头都要有，且一头是机器。
    pub fn rebuild<C: ChestAccess>(&mut self, world: &World, factory: &Factory, chests: &mut C) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let mut links = Vec::new();
        for (&pos, &out) in &self.cells {
            // 没载入的区块里的漏斗先停着，载入时会再重建。
            if world.block(pos).is_none() {
                continue;
            }
            for (end, product) in [(pos.offset(out), false), (pos.offset(UP), true)] {
                if factory.machines.machine_at(end).is_none() {
                    continue;
                }
                let source = product.then_some(self.item_count);
                let machine = open_store(factory, chests, world, end, pos, source);
                let hopper = open_store(factory, chests, world, pos, end, None);
                let (Some(machine), Some(hopper)) = (machine, hopper) else {
                    continue;
                };
                let (from, to, from_pos, to_pos) = if product {
                    (machine, hopper, end, pos)
                } else {
                    (hopper, machine, pos, end)
                };
                links.push(Link {
                    hopper: pos,
                    from_pos,
                    to_pos,
                    from,
                    to,
                    product,
                });
            }
        }
        let kept: std::collections::BTreeSet<_> = links
            .iter()
            .map(|l| (l.hopper, l.from_pos, l.to_pos))
            .collect();
        let mut set = self.shared.write().unwrap_or_else(|e| e.into_inner());
        set.links = links;
        set.moves.retain(|k, _| kept.contains(k));
    }
}
