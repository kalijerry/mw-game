//! 从 `ports` 拆出：`import`、`export`、`plain`。

use super::*;
use mw_mod_containers::{crafter_gives, crafter_room};
use mw_vault::vault::Stock;

// 同一口相邻的箱子和站点共用一个额度。只从来源扣掉实际入库的件数。
fn accept(stock: &mut dyn Stock, items: &ItemRegistry, left: &mut u32, stack: ItemStack) -> u32 {
    // 带数据的物品按内容另算一种；数据太大记不下的留在来源。
    let Some(key) = items.resource_key(stack).filter(|_| *left > 0) else {
        return 0;
    };
    let want = stack.count.min(*left);
    let rest = stock.insert(Medium::Item, key, u64::from(want)).rest;
    let taken = want - rest as u32;
    *left -= taken;
    taken
}

impl VaultNet {
    pub(super) fn import(
        &mut self,
        pos: BlockPos,
        world: &mut dyn HopperWorld,
        items: &ItemRegistry,
        mut sites: Option<&mut Tanked<'_>>,
    ) -> bool {
        let batch = port_batch(self.port_cards(pos));
        let (list, invert) = (self.port_items(pos).to_vec(), self.port_inverted(pos));
        let admits = |item| Ports::admits(&list, invert, item);
        let Some(mut stock) = self.network.stock(pos) else {
            return false;
        };
        let here = [pos.x, pos.y, pos.z];
        let mut left = batch;
        for side in SIDES {
            if left == 0 {
                break;
            }
            let near = beside(here, side);
            let Some(name) = world.block_name(near) else {
                continue;
            };
            if !world.allows(here, near) {
                continue;
            }
            let Some(kind) = port(name) else {
                if let Some((factory, terrain)) = sites.as_deref_mut() {
                    let at = BlockPos::new(near[0], near[1], near[2]);
                    factory.ship_to_port(terrain, at, |key, count| {
                        let Some(id) = items.id(key).filter(|&id| admits(id)) else {
                            return 0;
                        };
                        accept(&mut stock, items, &mut left, ItemStack::new(id, count))
                    });
                }
                continue;
            };
            let Some(mut slots) = world.slots(near) else {
                continue;
            };
            let mut changed = false;
            let memory = world.memory(near);
            let gives: Vec<bool> = (0..slots.len())
                .map(|i| match kind {
                    Port::Furnace => i == FURNACE_OUTPUT_SLOT as usize,
                    Port::Crafter => crafter_gives(memory.as_ref(), &slots, i, items),
                    Port::Jukebox => world.jukebox_can_extract(near),
                    Port::Store => true,
                })
                .collect();
            for (i, slot) in slots.iter_mut().enumerate() {
                let Some(stack) = *slot else { continue };
                let output_only = !gives[i];
                if output_only || !admits(stack.item) {
                    continue;
                }
                let taken = accept(&mut stock, items, &mut left, stack);
                if taken > 0 {
                    changed = true;
                    *slot = (stack.count > taken).then(|| stack.with_count(stack.count - taken));
                }
            }
            if changed {
                world.set_slots(near, slots);
            }
        }
        left < batch
    }

    pub(super) fn export(
        &mut self,
        pos: BlockPos,
        world: &mut dyn HopperWorld,
        items: &ItemRegistry,
    ) -> bool {
        let wanted = self.wanted(pos, items);
        if wanted.is_empty() {
            return false;
        }
        let here = [pos.x, pos.y, pos.z];
        let batch = port_batch(self.port_cards(pos));
        let mut left = batch;
        for side in SIDES {
            let near = beside(here, side);
            let Some(kind) = world.block_name(near).and_then(port) else {
                continue;
            };
            if !world.allows(here, near) {
                continue;
            }
            let Some(mut slots) = world.slots(near) else {
                continue;
            };
            let mut changed = false;
            let memory = world.memory(near);
            while left > 0 {
                // 箱里数量最少的先送，几样东西轮着补齐；一样送不了换下一样。
                let held = |id| {
                    let same = slots.iter().flatten().filter(|s| s.item == id);
                    same.map(|s| u64::from(s.count)).sum::<u64>()
                };
                let mut order = wanted.clone();
                order.sort_by_key(|&(_, one)| held(one.item));
                let sent = order.into_iter().find_map(|(key, one)| {
                    // 燃料进熔炉的燃料槽，其余进原料槽。
                    let into_top = fuel_burn_ms(&items.get(one.item).key).is_none();
                    let j = match kind {
                        Port::Crafter => {
                            crafter_room(memory.as_ref(), &slots, &one, items).map(|s| s.0)
                        }
                        _ => room(&slots, kind, into_top, &one, items),
                    }?;
                    let taken = self.network.take(pos, Medium::Item, key, 1, 1);
                    matches!(taken, Some(Ok(1))).then_some((j, one))
                });
                let Some((j, one)) = sent else {
                    break;
                };
                let count = slots[j].map_or(0, |s| s.count) + 1;
                slots[j] = Some(one.with_count(count));
                left -= 1;
                changed = true;
            }
            if changed {
                world.set_slots(near, slots);
            }
        }
        left < batch
    }
}
