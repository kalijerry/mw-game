//! 带单调变化序号的服务端与全量参照实现，供 `chest_sync_stamped` 测试复用。

use mw_factory_host::{ChestSource, SourceSlot, WriteBack};
use mw_logistics::client::Shared;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_mod_logistics::site::{ChestAccess, Containers};
use mw_world::{BlockPos, Chunk, ChunkPos, Coord, Registry, World, AIR};
use std::cell::Cell;
use std::collections::BTreeMap;

pub const FOREIGN: u32 = u32::MAX;

pub type Slots = Vec<Option<SourceSlot>>;
pub type Op = (u64, BlockPos, u64, u64);

pub fn arr(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

/// 带单调变化序号的服务端。物品 9 每格最多 16 件，偶数坐标是每格 200 件的抽屉柜。
#[derive(Default, Clone, Debug)]
pub struct StampedServer {
    pub chests: BTreeMap<[Coord; 3], Slots>,
    seq: u64,
    pub changed: BTreeMap<[Coord; 3], u64>,
    pub writes: Vec<[Coord; 3]>,
    pub slots_reads: Cell<usize>,
    pub has_reads: Cell<usize>,
}

impl StampedServer {
    pub fn mark(&mut self, pos: [Coord; 3]) -> u64 {
        self.seq += 1;
        self.changed.insert(pos, self.seq);
        self.seq
    }

    pub fn take_stamped(&mut self) -> Vec<([Coord; 3], u64)> {
        std::mem::take(&mut self.changed).into_iter().collect()
    }
}

impl ChestSource for StampedServer {
    fn slots(&self, pos: [Coord; 3]) -> Option<Slots> {
        self.slots_reads.set(self.slots_reads.get() + 1);
        self.chests.get(&pos).cloned()
    }

    fn has_chest(&self, pos: [Coord; 3]) -> bool {
        self.has_reads.set(self.has_reads.get() + 1);
        self.chests.contains_key(&pos)
    }

    fn slot_cap(&self, pos: [Coord; 3]) -> Option<u32> {
        (self.chests.contains_key(&pos) && pos[0] % 2 == 0).then_some(200)
    }

    fn write(
        &mut self,
        pos: [Coord; 3],
        len: usize,
        changes: &[(usize, Option<(u32, u32)>)],
    ) -> Vec<(u32, u32)> {
        self.write_stamped(pos, len, changes).0
    }

    fn write_stamped(
        &mut self,
        pos: [Coord; 3],
        len: usize,
        changes: &[(usize, Option<(u32, u32)>)],
    ) -> (Vec<(u32, u32)>, Option<u64>) {
        self.writes.push(pos);
        let existed = self.chests.contains_key(&pos);
        let slots = self.chests.entry(pos).or_insert_with(|| vec![None; len]);
        let mut overflow = Vec::new();
        for &(i, new) in changes {
            slots[i] = new.map(|(item, count)| {
                let kept = count.min(if item == 9 { 16 } else { 200 });
                if count > kept {
                    overflow.push((item, count - kept));
                }
                SourceSlot::Plain(item, kept)
            });
        }
        let seq = self.mark(pos);
        let stamp = (existed && overflow.is_empty()).then_some(seq);
        (overflow, stamp)
    }
}

#[derive(Default)]
pub struct Full(BTreeMap<BlockPos, Vec<Option<Stack>>>);

impl Full {
    pub fn clear_removed(&mut self, cache: &Containers, source: &dyn ChestSource) {
        for (pos, handle) in cache.cached_chests() {
            if source.slots(arr(pos)).is_none() && self.0.remove(&pos).is_some() {
                let mut c = handle.write().unwrap();
                *c = Chest::new(c.slots().len(), c.stack_limit())
                    .with_unique_kind(c.is_unique_kind());
            }
        }
    }

    pub fn refresh(&mut self, cache: &Containers, source: &dyn ChestSource) {
        for (pos, handle) in cache.cached_chests() {
            let Some(slots) = source.slots(arr(pos)) else {
                continue;
            };
            let mut held = handle.write().unwrap();
            let cap = source.slot_cap(arr(pos));
            let mut chest = Chest::new(slots.len(), cap.unwrap_or(held.stack_limit()))
                .with_unique_kind(cap.is_some() || held.is_unique_kind());
            for (i, slot) in slots.iter().enumerate() {
                let stack = slot.map(|s| match s {
                    SourceSlot::Plain(item, count) => Stack { item, count },
                    SourceSlot::Foreign => Stack {
                        item: FOREIGN,
                        count: 1,
                    },
                });
                chest.set_slot(i, stack);
            }
            self.0.insert(pos, chest.slots().to_vec());
            *held = chest;
        }
    }

    pub fn write_back(&mut self, cache: &Containers, source: &mut dyn ChestSource) -> WriteBack {
        let mut out = WriteBack::default();
        for (pos, handle) in cache.cached_chests() {
            let now = handle.read().unwrap().slots().to_vec();
            let base = self.0.get(&pos);
            let mut changes = Vec::new();
            for (i, slot) in now.iter().enumerate() {
                let before = base.and_then(|b| b.get(i)).copied().flatten();
                if *slot != before && before.is_none_or(|s| s.item != FOREIGN) {
                    changes.push((i, slot.map(|s| (s.item, s.count))));
                }
            }
            if !changes.is_empty() {
                for (item, count) in source.write(arr(pos), now.len(), &changes) {
                    out.overflow.push((pos, item, count));
                }
                out.touched = true;
                self.0.insert(pos, now);
            }
        }
        out
    }
}

pub struct Side {
    pub world: World,
    pub cache: Containers,
    pub server: StampedServer,
}

impl Side {
    pub fn new(reg: &Registry) -> Self {
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        Self {
            world,
            cache: Containers::new(reg, 64),
            server: StampedServer::default(),
        }
    }

    pub fn contents(&self) -> Vec<(BlockPos, Chest)> {
        self.cache
            .cached_chests()
            .into_iter()
            .map(|(p, c)| (p, c.read().unwrap().clone()))
            .collect()
    }

    pub fn handle(&self, pos: BlockPos) -> Option<Shared<Chest>> {
        self.cache.cached_chest(pos).cloned()
    }
}

pub fn server_op(side: &mut Side, chest: mw_world::BlockId, (kind, pos, a, b): Op) {
    let at = arr(pos);
    let slot = match b % 5 {
        0 => None,
        1 => Some(SourceSlot::Foreign),
        n => Some(SourceSlot::Plain(3 * n as u32, 1 + (a % 16) as u32)),
    };
    match kind {
        0 => {
            side.world.set_block(pos, chest);
            side.server.chests.entry(at).or_insert(vec![None; 27]);
        }
        1 => {
            side.world.set_block(pos, AIR);
            side.server.chests.remove(&at);
        }
        2 => drop(side.server.chests.remove(&at)),
        3 => drop(side.world.set_block(pos, chest)),
        4 => drop(side.world.set_block(pos, AIR)),
        _ => {
            if let Some(slots) = side.server.chests.get_mut(&at) {
                slots[(a % 27) as usize] = slot;
            }
        }
    }
    side.server.mark(at);
}

pub fn pipe_op(side: &mut Side, (kind, pos, a, b): Op) {
    if kind == 0 {
        side.cache.chest_endpoint(&side.world, pos);
        return;
    }
    let Some(handle) = side.handle(pos) else {
        return;
    };
    let mut chest = handle.write().unwrap();
    let stack = Stack {
        item: 3 * (b % 4) as u32,
        count: 1 + (a % 40) as u32,
    };
    match kind {
        1 | 2 => drop(chest.give(stack)),
        3 | 4 => drop(chest.take(stack.count, &|i| i != stack.item)),
        _ => drop(chest.set_slot((a % 27) as usize, (b % 3 > 0).then_some(stack))),
    }
}
