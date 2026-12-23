//! 无损掉落可用前，所有逐格写入口都受同一保护。只有主动拆除能先把数据栈转入背包。
use crate::chests::{Chest, SharedChest};
use crate::furnaces::FurnaceCell;
use crate::furnaces::{SharedFurnace, FURNACE_SLOTS};
use crate::survival::Survival;
use crate::VoxelGame;
use mw_items::{ItemRegistry, ItemStack};
use mw_world::{BlockAccess, BlockId, BlockPos, World, WorldEvent, AIR};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock, Weak};

/// 流送可能在分派事件之前驱逐整个区块。此时只能用本批最后一次写入来判断是否拆除了容器。
pub(crate) fn after_events(world: &World, events: &[WorldEvent], at: BlockPos) -> Option<BlockId> {
    world.block(at).or_else(|| {
        events.iter().rev().find_map(|e| match *e {
            WorldEvent::BlockChanged { pos, new, .. } if pos == at => Some(new),
            _ => None,
        })
    })
}

enum Entry {
    Chest(Weak<RwLock<Chest>>),
    Furnace(Weak<FurnaceCell>),
}

fn plain(stack: &ItemStack) -> bool {
    stack.data.is_none()
}

#[derive(Default, Clone)]
pub(crate) struct Guards(Arc<RwLock<BTreeMap<BlockPos, Entry>>>, Arc<AtomicBool>);
impl Guards {
    pub fn install(&self, world: &mut World, locks: &mw_mod_containers::Locks) {
        let ports = locks.ports().clone();
        let guards = self.clone();
        world.set_edit_check(move |pos| {
            if ports.locked(pos) {
                return false;
            }
            if guards.1.load(Ordering::Relaxed) {
                return true;
            }
            let map = guards.0.read().unwrap_or_else(|e| e.into_inner());
            match map.get(&pos) {
                Some(Entry::Chest(c)) => c.upgrade().is_none_or(|c| {
                    c.try_read()
                        .is_ok_and(|c| c.slots().iter().flatten().all(plain))
                }),
                Some(Entry::Furnace(f)) => f.upgrade().is_none_or(|f| {
                    f.try_read().is_ok_and(|f| {
                        (0..FURNACE_SLOTS)
                            .filter_map(|i| f.slot(i))
                            .all(|s| plain(&s))
                    })
                }),
                None => true,
            }
        });
    }
    /// 为真时内容会跟着方块一起搬走，不再核对箱子里有什么，只核对锁。
    pub fn carrying(&self, on: bool) {
        self.1.store(on, Ordering::Relaxed);
    }
    pub fn chest(&self, p: BlockPos, c: &SharedChest) {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(p, Entry::Chest(Arc::downgrade(c)));
    }
    pub fn furnace(&self, p: BlockPos, f: &SharedFurnace) {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(p, Entry::Furnace(Arc::downgrade(f)));
    }
    // 同一帧可能先替换方块、再打开新窗口。旧事件只能移除自己登记的检查。
    pub fn remove_chest(&self, p: BlockPos, old: &SharedChest) {
        let mut entries = self.0.write().unwrap_or_else(|e| e.into_inner());
        if matches!(entries.get(&p), Some(Entry::Chest(c)) if c.as_ptr() == Arc::as_ptr(old)) {
            entries.remove(&p);
        }
    }
    pub fn remove_furnace(&self, p: BlockPos, old: &SharedFurnace) {
        let mut entries = self.0.write().unwrap_or_else(|e| e.into_inner());
        if matches!(entries.get(&p), Some(Entry::Furnace(f)) if f.as_ptr() == Arc::as_ptr(old)) {
            entries.remove(&p);
        }
    }
}

/// 外部宿主的背包可能来自另一份表，不能直接复制短编号。
pub(crate) fn transfer(
    stack: ItemStack,
    from: &ItemRegistry,
    to: &ItemRegistry,
) -> Option<ItemStack> {
    if std::ptr::eq(from, to) {
        return Some(stack);
    }
    let item = to.id(&from.get(stack.item).key)?;
    let data = match stack.data {
        None => None,
        Some(d) => to.intern_data((*from.try_item_data(d)?).clone()),
    };
    Some(ItemStack {
        item,
        data,
        ..stack
    })
}

impl crate::dimension::DimensionInstance {
    /// 让本维度的世界在写入容器格前核对锁和带数据的物品。每个维度各有一份世界，都要装。
    pub(crate) fn install_container_guards(&mut self) {
        let base = &self.simulation.state().base;
        base.chests
            .guards
            .install(self.streamer.world_mut(), &base.locks);
    }
}

impl VoxelGame {
    pub(crate) fn with_container_guards(mut self) -> Self {
        self.dim.install_container_guards();
        self
    }

    pub(crate) fn mine_container(
        &mut self,
        at: BlockPos,
        player: Option<&mut Survival<'_>>,
    ) -> bool {
        let base = &self.dim.simulation.state().base;
        if base
            .locks
            .get([at.x, at.y, at.z])
            .is_some_and(|a| a.locked())
        {
            return false;
        }
        let world = self.dim.streamer.world();
        let c = base
            .chests
            .entries()
            .get(&at)
            .filter(|_| base.chests.is_chest(world, at))
            .cloned();
        let f = base
            .furnaces
            .peek(at)
            .filter(|_| base.furnaces.is_furnace(world, at));
        if c.is_none() && f.is_none() {
            return !self.commit_terrain_blocks(&[(at, AIR)]).is_empty();
        }
        let mut pending = Vec::new();
        if let Some(c) = &c {
            let Ok(c) = c.try_read() else { return false };
            pending.extend(
                c.slots()
                    .iter()
                    .copied()
                    .enumerate()
                    .filter_map(|(i, s)| s.map(|s| (i, s))),
            );
        } else if let Some(f) = &f {
            let Ok(f) = f.try_read() else { return false };
            pending.extend((0..FURNACE_SLOTS).filter_map(|i| f.slot(i).map(|s| (i, s))));
        }
        pending.retain(|(_, s)| s.data.is_some());
        if pending.is_empty() {
            return !self.commit_terrain_blocks(&[(at, AIR)]).is_empty();
        }
        let Some(s) = player else { return false };
        let mut staged = s.inv.clone();
        for &(_, stack) in &pending {
            let Some(stack) = transfer(stack, &base.items, s.items) else {
                return false;
            };
            if staged.give(s.items, stack).is_some() {
                return false;
            }
        }
        // 本地命令阶段独占世界写入。去除已预留栈后普通内容仍由方块事件掉落。
        let update = |restore: bool| {
            if let Some(c) = &c {
                let mut c = c.write().unwrap_or_else(|e| e.into_inner());
                for &(i, stack) in &pending {
                    c.slots[i] = restore.then_some(stack);
                }
            } else if let Some(f) = &f {
                let mut f = f.write().unwrap_or_else(|e| e.into_inner());
                for &(i, stack) in &pending {
                    f.set_slot(i, restore.then_some(stack), u32::MAX);
                }
            }
        };
        update(false);
        if self.commit_terrain_blocks(&[(at, AIR)]).is_empty() {
            update(true);
            return false;
        }
        *s.inv = staged;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::Host;
    use glam::Vec3;
    use mw_world::{BlockRegistry, Chunk, ChunkPos, ChunkSource};

    struct Empty;
    impl ChunkSource for Empty {
        fn generate(&self, _: ChunkPos) -> Chunk {
            Chunk::default()
        }
    }

    #[test]
    fn recycling_a_chest_does_not_unprotect_its_furnace_replacement() {
        // 只借它登记好的方块表和容器检查，不推进模拟。
        let mut game = VoxelGame::open_remote(
            &Default::default(),
            Arc::new(Empty),
            Vec3::ZERO,
            Default::default(),
            crate::PackConfig::sandbox_only(),
        )
        .unwrap();
        let p = BlockPos::new(1, 1, 1);
        game.dim
            .streamer
            .world_mut()
            .insert_chunk(p.chunk(), Chunk::default());
        let chest = game.registry().lookup("base:chest").unwrap();
        let furnace = game.registry().lookup("base:furnace").unwrap();
        game.set_block(p, chest).unwrap();
        let Host::Remote(state) = &mut game.dim.simulation else {
            panic!("远程局");
        };
        state
            .base
            .chests
            .chest_at(game.dim.streamer.world(), p)
            .unwrap();
        game.set_block(p, furnace).unwrap();
        let Host::Remote(state) = &mut game.dim.simulation else {
            panic!("远程局");
        };
        let items = state.base.items.clone();
        let tool = ItemStack::new(items.id("wooden_pick").unwrap(), 1);
        let tagged = items.with_entry(tool, "stamp", Some(vec![1]));
        let cell = state
            .base
            .furnaces
            .furnace_at(game.dim.streamer.world(), p)
            .unwrap();
        cell.write().unwrap().output = Some(tagged);
        let events = game.dim.streamer.world_mut().drain_events();
        state
            .base
            .chests
            .on_events(game.dim.streamer.world(), &events);
        assert!(state.base.chests.is_empty());
        assert!(game.set_block(p, AIR).is_none());
        assert_eq!(cell.read().unwrap().output, Some(tagged));
    }
}
