//! 从 `ports` 拆出：`import`、`export`、`plain`。

use super::*;

/// 只有不带耐久和附加数据的物品能按种类记数。
pub(crate) fn plain(stack: &ItemStack, items: &ItemRegistry) -> bool {
    stack.data.is_none() && items.max_stack(stack.item) > 1
}

impl VaultNet {
    pub(super) fn import(
        &mut self,
        pos: BlockPos,
        world: &mut dyn HopperWorld,
        items: &ItemRegistry,
    ) -> bool {
        let here = [pos.x, pos.y, pos.z];
        let mut left = PORT_BATCH;
        for side in SIDES {
            if left == 0 {
                break;
            }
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
            let Some(mut stock) = self.network.stock(pos) else {
                return false;
            };
            let mut changed = false;
            for (i, slot) in slots.iter_mut().enumerate() {
                let Some(stack) = *slot else { continue };
                let output_only = kind == Port::Furnace && i != FURNACE_OUTPUT_SLOT as usize;
                if output_only || left == 0 || !plain(&stack, items) {
                    continue;
                }
                let want = stack.count.min(left);
                let rest = mw_vault::vault::Stock::insert(
                    &mut stock,
                    Medium::Item,
                    stack.item.0,
                    u64::from(want),
                )
                .rest;
                let taken = want - rest as u32;
                if taken > 0 {
                    left -= taken;
                    changed = true;
                    *slot = (stack.count > taken).then(|| stack.with_count(stack.count - taken));
                }
            }
            if changed {
                world.set_slots(near, slots);
            }
        }
        left < PORT_BATCH
    }

    pub(super) fn export(
        &mut self,
        pos: BlockPos,
        world: &mut dyn HopperWorld,
        items: &ItemRegistry,
    ) -> bool {
        let Some(&item) = self.ports.filters.get(&pos) else {
            return false;
        };
        let here = [pos.x, pos.y, pos.z];
        let one = ItemStack::new(item, 1);
        // 燃料进熔炉的燃料槽，其余进原料槽。
        let into_top = fuel_burn_ms(&items.get(item).key).is_none();
        let key = item.0;
        let mut left = PORT_BATCH;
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
            while left > 0 {
                let Some(j) = room(&slots, kind, into_top, &one, items) else {
                    break;
                };
                let Some(Ok(1)) = self.network.take(pos, Medium::Item, key, 1, 1) else {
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
        left < PORT_BATCH
    }
}
