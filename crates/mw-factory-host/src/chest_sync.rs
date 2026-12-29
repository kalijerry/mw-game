//! 服务端箱子与工厂物品管之间的同步。
//!
//! 服务端的箱子是容器域里的数据（可含带附加数据的物品、按坐标计修订），物品管要的是
//! 共享句柄形式的 `Chest`。工厂线按下面的节奏借用服务端箱子：
//!
//! 1. 推进前，用服务端的当前内容刷新物品管用到的箱子（玩家在两刻之间改过的内容因此生效）；
//! 2. 推进；
//! 3. 推进后，只把相对刷新时有变化的格子写回服务端。
//!
//! 两边都没变过的箱子不看，静止时的开销与箱子数无关。
//!
//! 带附加数据的物品物品管取不了：它在句柄里以占位物品出现，写回时原样保留。工厂的搬运不经交接日志，
//! 崩溃重放时由 [重算](../../../docs/design/foundation/tick-input-log.md) 再次发生，所以写回不改容器域修订。

mod source;
pub use source::{ChestSource, SourceSlot, WriteBack};

use mw_logistics::client::Shared;
use mw_logistics::store::{Chest, Lane};
use mw_logistics::Stack;
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, Coord};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock, RwLockReadGuard, Weak};

/// 占位物品编号：服务端箱子里物品管取不了的格子（带附加数据的物品）。
const FOREIGN: u32 = mw_logistics::store::SEALED;

/// 已刷新箱子的句柄身份与基线槽位。
type Entry = (Weak<RwLock<Chest>>, Vec<Option<Stack>>);

/// 记着刷新时每个箱子的内容，写回时据此找出变化。
///
/// 两边都没变过的箱子不看。物品管一侧由 [`Containers::take_changed`] 报告，所以一份
/// `Containers` 只能配一个 `ChestSync`；服务端一侧由宿主每轮用 [`ChestSync::note_source`] 报告，
/// 不报告就逐个核对全部箱子，结果相同。
#[derive(Debug, Default)]
pub struct ChestSync {
    loaded: BTreeMap<BlockPos, Entry>,
    /// 上次由本同步器原样写回的服务端变化序号；未再被外部改动时跳过重复清空与刷新。
    written: BTreeMap<BlockPos, u64>,
    /// 至少完整核对过一轮。
    started: bool,
    /// 本轮只看 `pending`，宿主已报告服务端的变化。
    narrow: bool,
    /// 上次刷新以后有过一次不知道哪些变了，刷新之前都要逐个核对。
    unsure: bool,
    /// 还要核对的箱子，可能重复。
    pending: Vec<BlockPos>,
    /// 写回变化缓冲，跨箱复用避免反复分配。
    changes: Vec<(usize, Option<(u32, u32)>)>,
}

fn arr(pos: BlockPos) -> [Coord; 3] {
    [pos.x, pos.y, pos.z]
}

fn stacks(chest: &Chest) -> Vec<Option<Stack>> {
    chest.slots().to_vec()
}

/// 什么都不收、只让取最后一格成品的规则。
fn closed(slots: usize) -> Vec<Lane> {
    let mut lanes = vec![Lane::default(); slots];
    if let Some(out) = lanes.last_mut() {
        out.gives = true;
    }
    lanes
}

fn read(handle: &Shared<Chest>) -> RwLockReadGuard<'_, Chest> {
    handle.read().unwrap_or_else(|e| e.into_inner())
}

fn replace(handle: &Shared<Chest>, chest: Chest) {
    let mut held = handle.write().unwrap_or_else(|e| e.into_inner());
    held.replace(chest);
}

impl ChestSync {
    /// 每轮最先调用，刷新之前可以多次：服务端自上次调用以来变过的箱子。`None` 表示不知道，本轮逐个核对。
    pub fn note_source(&mut self, changed: Option<Vec<[Coord; 3]>>) {
        self.written.clear();
        self.unsure |= changed.is_none();
        self.narrow = self.started && !self.unsure;
        let changed = changed.unwrap_or_default().into_iter();
        self.pending
            .extend(changed.map(|[x, y, z]| BlockPos::new(x, y, z)));
    }

    /// 同 [`Self::note_source`]，带变化序号：与 [`ChestSource::write_stamped`] 记录一致的箱子
    /// 表明此后未被服务端改动，可直接跳过重复核对。
    pub fn note_source_stamped(&mut self, changed: Option<Vec<([Coord; 3], u64)>>) {
        if changed.is_none() {
            self.written.clear();
        }
        self.unsure |= changed.is_none();
        self.narrow = self.started && !self.unsure;
        for ([x, y, z], seq) in changed.unwrap_or_default() {
            let pos = BlockPos::new(x, y, z);
            if self.written.get(&pos) == Some(&seq) {
                continue;
            }
            self.written.remove(&pos);
            self.pending.push(pos);
        }
    }

    /// 本步要核对的箱子，按坐标升序。变了大半时直接全看，比逐个查找便宜，结果相同。
    fn due(&mut self, cache: &Containers) -> Vec<(BlockPos, Shared<Chest>)> {
        self.pending.extend(cache.take_changed());
        if !self.narrow {
            return cache.cached_chests();
        }
        if self.pending.is_empty() {
            return Vec::new();
        }
        self.pending.sort_unstable();
        self.pending.dedup();
        if self.pending.len() > cache.cached_count() / 2 {
            return cache.cached_chests();
        }
        let due = self.pending.iter();
        due.filter_map(|&p| Some((p, cache.cached_chest(p)?.clone())))
            .collect()
    }

    /// 推进前、处理方块事件之前：服务端已经没有的箱子（被拆掉）把句柄清空，
    /// 免得物品管一侧的拆箱再掉一遍，服务端那边拆箱时已经掉过了。
    pub fn clear_removed(&mut self, cache: &Containers, source: &dyn ChestSource) {
        for (pos, handle) in self.due(cache) {
            if !source.has_chest(arr(pos)) && self.loaded.remove(&pos).is_some() {
                self.written.remove(&pos);
                let empty = {
                    let c = read(&handle);
                    Chest::new(c.slots().len(), c.stack_limit())
                        .with_unique_kind(c.is_unique_kind())
                };
                replace(&handle, empty);
            }
        }
    }

    /// 推进前：用服务端的当前内容刷新变过的箱子。
    pub fn refresh(&mut self, cache: &Containers, source: &dyn ChestSource) {
        let due = self.due(cache);
        // 刷新过的两边已经一致。服务端没有的箱子留着，写回时还要看。
        self.pending.clear();
        for (pos, handle) in due {
            let Some(slots) = source.slots(arr(pos)) else {
                self.pending.push(pos);
                continue;
            };
            // 抽屉柜每格容量与普通箱不同，沿用句柄原有的格容量。
            let cap = source.slot_cap(arr(pos));
            let (limit, drawer, ruled) = {
                let c = read(&handle);
                (
                    cap.unwrap_or(c.stack_limit()),
                    cap.is_some() || c.is_unique_kind(),
                    c.has_lanes(),
                )
            };
            let mut chest = Chest::new(slots.len(), limit)
                .with_unique_kind(drawer)
                .with_conversion(source.conversion(arr(pos)))
                .with_rank(source.rank(arr(pos)))
                // 合成器清掉配方后仍然只让取成品。
                .with_lanes(
                    source
                        .lanes(arr(pos))
                        .or_else(|| ruled.then(|| closed(slots.len()))),
                );
            for (i, slot) in slots.iter().enumerate() {
                let stack = match slot {
                    None => continue,
                    Some(SourceSlot::Plain(item, count)) => Stack {
                        item: *item,
                        count: *count,
                    },
                    Some(SourceSlot::Foreign) => Stack {
                        item: FOREIGN,
                        count: 1,
                    },
                };
                chest.set_slot(i, Some(stack));
            }
            self.loaded
                .insert(pos, (Arc::downgrade(&handle), stacks(&chest)));
            self.written.remove(&pos);
            replace(&handle, chest);
        }
        self.started = true;
        self.unsure = false;
    }

    /// 推进后：把相对刷新时有变化的格子写回服务端。占位格子不可改，改了也原样保留。
    pub fn write_back(&mut self, cache: &Containers, source: &mut dyn ChestSource) -> WriteBack {
        let mut out = WriteBack::default();
        let due = self.due(cache);
        self.pending.clear();
        let mut changes = std::mem::take(&mut self.changes);
        for (pos, handle) in due {
            changes.clear();
            let mut has_foreign = false;
            let now_len;
            let entry = self.loaded.get_mut(&pos);
            let same_handle = entry
                .as_ref()
                .is_some_and(|(w, _)| std::ptr::eq(w.as_ptr(), Arc::as_ptr(&handle)));
            let same_len = {
                let held = read(&handle);
                let now = held.slots();
                now_len = now.len();
                let b = entry.as_ref().map(|(_, s)| s.as_slice());
                for (i, slot) in now.iter().enumerate() {
                    let before = b.and_then(|s| s.get(i)).copied().flatten();
                    if before.is_some_and(|s| s.item == FOREIGN) {
                        has_foreign = true;
                        continue;
                    }
                    if *slot != before {
                        changes.push((i, slot.map(|s| (s.item, s.count))));
                    }
                }
                b.is_some_and(|s| s.len() == now_len)
            };
            if changes.is_empty() {
                if has_foreign || !same_len || !same_handle {
                    self.written.remove(&pos);
                    self.pending.push(pos);
                }
                continue;
            }
            let (overflow, seq) = source.write_stamped(arr(pos), now_len, &changes);
            let clean = overflow.is_empty() && !has_foreign && same_len && same_handle;
            for (item, count) in overflow {
                out.overflow.push((pos, item, count));
            }
            out.touched = true;
            match (same_len, entry) {
                (true, Some((_, slots))) => {
                    for &(i, val) in &changes {
                        slots[i] = val.map(|(item, count)| Stack { item, count });
                    }
                }
                _ => {
                    let snap = stacks(&read(&handle));
                    self.loaded.insert(pos, (Arc::downgrade(&handle), snap));
                }
            }
            if let (true, Some(seq)) = (clean, seq) {
                self.written.insert(pos, seq);
            } else {
                self.written.remove(&pos);
                self.pending.push(pos);
            }
        }
        self.changes = changes;
        out
    }
}
