//! 服务端容器域作为物品管的箱子来源：普通物品交给物品管，带附加数据的物品物品管不碰。
//! 写回不经暂存差量与交接日志：工厂的搬运由崩溃重放按游戏时间重新算出（见设计文档
//! `docs/design/foundation/tick-input-log.md` 第 3 节）。

use mw_coord::Coord;
use mw_factory_host::{ChestSource, Lane, SourceSlot};
use mw_items::{ItemId, ItemStack};
use mw_mod_containers::crafter::CRAFTER_OUTPUT;
use mw_mod_containers::{crafter_gives, Containers, RATIO};
use std::collections::BTreeMap;
use std::sync::Arc;

impl super::FactoryHost {
    /// 重建前把箱罐接到当前维度的权限表。只共享索引，运行中的管线持有单格的权限。
    pub(in crate::authority) fn bind_locks(&mut self, locks: &mw_mod_containers::Locks) {
        self.containers.tanks().ports = locks.ports().for_mirror();
        self.state.tanks.ports = locks.ports().for_mirror();
    }
}

/// 借用服务端容器域的箱子来源。
pub(in crate::authority) struct ServerChests<'a>(pub(in crate::authority) &'a mut Containers);

impl ChestSource for ServerChests<'_> {
    fn slots(&self, pos: [Coord; 3]) -> Option<Vec<Option<SourceSlot>>> {
        let chest = self.0.get(pos)?;
        // 熔炉不是箱子，物品管不接。
        if chest.is_furnace() {
            return None;
        }
        Some(
            chest
                .slots()
                .iter()
                .map(|s| {
                    s.map(|s| match s.data {
                        None => SourceSlot::Plain(s.item.0, s.count),
                        Some(_) => SourceSlot::Foreign,
                    })
                })
                .collect(),
        )
    }

    fn has_chest(&self, pos: [Coord; 3]) -> bool {
        self.0.get(pos).is_some_and(|c| !c.is_furnace())
    }

    fn slot_cap(&self, pos: [Coord; 3]) -> Option<u32> {
        self.0.get(pos)?.slot_cap()
    }

    fn rank(&self, pos: [Coord; 3]) -> i8 {
        self.0.get(pos).map_or(0, |c| c.rank())
    }

    fn conversion(&self, pos: [Coord; 3]) -> Option<Arc<BTreeMap<u32, u32>>> {
        self.0.get(pos).filter(|c| c.converting())?;
        let ids = self.0.pairs().iter().map(|(l, s)| (l.0, s.0));
        Some(Arc::new(ids.collect()))
    }

    fn lanes(&self, pos: [Coord; 3]) -> Option<Vec<Lane>> {
        let chest = self.0.get(pos)?;
        let memory = chest.memory()?;
        let items = self.0.items();
        let slots = chest.slots();
        let lane = |i: usize| {
            let key = memory.cells.get(i).and_then(Option::as_deref);
            let id = key.and_then(|k| items.id(k));
            Lane {
                wants: id.map(|id| (id.0, items.max_stack(id))),
                gives: crafter_gives(Some(memory), slots, i, items),
            }
        };
        // 成品格现在空着也算能取。
        let mut lanes: Vec<Lane> = (0..slots.len()).map(lane).collect();
        if let Some(out) = lanes.get_mut(CRAFTER_OUTPUT) {
            out.gives = true;
        }
        Some(lanes)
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
        let existed = self.0.get(pos).is_some_and(|c| !c.is_furnace());
        let mut overflow = Vec::new();
        let mut converting = false;
        let seq = self.0.modify_slots(pos, len, |chest, items, pairs| {
            let cap_of = chest.slot_cap();
            converting = chest.converting();
            let slots = chest.slots_mut();
            for &(i, new) in changes {
                let Some(slot) = slots.get_mut(i) else {
                    if let Some((item, count)) = new {
                        overflow.push((item, count));
                    }
                    continue;
                };
                match new {
                    None => *slot = None,
                    Some((mut item, mut count)) => {
                        // 换算抽屉里只存小件。
                        if converting {
                            if let Some(small) = pairs.get(&ItemId(item)) {
                                (item, count) = (small.0, count.saturating_mul(RATIO));
                            }
                        }
                        let cap = cap_of
                            .unwrap_or_else(|| items.max_stack(ItemId(item)))
                            .max(1);
                        let kept = count.min(cap);
                        *slot = Some(ItemStack::new(ItemId(item), kept));
                        if count > kept {
                            overflow.push((item, count - kept));
                        }
                    }
                }
            }
        });
        let stamp = (existed && !converting && overflow.is_empty()).then_some(seq);
        (overflow, stamp)
    }
}
