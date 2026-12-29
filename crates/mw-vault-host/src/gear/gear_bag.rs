//! 从 `gear` 拆出：`gear_bag`、`gear_apply`。

use super::*;
use crate::{Setup, UpgradeCard, MEMORY_ITEM};

impl VaultNet {
    /// 核对操作并给出背包的变化；做不成时为 `None`，不改任何状态。
    pub fn gear_bag(&mut self, pos: BlockPos, op: &GearOp, env: &GearEnv<'_>) -> Option<BagMove> {
        if !self.gear_target(pos, op) {
            return None;
        }
        let items = env.items;
        let mut out = BagMove::default();
        match op {
            GearOp::RackInsert { slot, bay, disk } => {
                stack_disk(items, disk.stack(items)?)?;
                let bay = usize::from(*bay);
                if bay >= SLOTS || self.racks().disk(pos, bay).is_some() {
                    return None;
                }
                out.take = Some((*slot, disk.clone()));
            }
            GearOp::RackEject { bay } => {
                let stack = disk_stack(items, self.racks().disk(pos, usize::from(*bay))?)?;
                out.give.push(Carried::of(items, stack));
            }
            GearOp::DiskPriority { bay } => {
                self.racks().disk(pos, usize::from(*bay))?;
            }
            GearOp::DiskPartition { bay } => {
                let disk = self.racks().disk(pos, usize::from(*bay))?;
                // 空盘没有可指定的内容。
                if disk.whitelist.is_none() && disk.used() == 0 {
                    return None;
                }
            }
            GearOp::BulkLock { item } => {
                if let Some(name) = item {
                    items.id(name)?;
                }
            }
            GearOp::CardWrite { draft, blank } => {
                let draft = draft.resolve(items)?;
                let none = |_: &str| None;
                let fluid_id = env.fluid_id.unwrap_or(&none);
                let card = written_card_with(items, env.recipes, &draft, fluid_id)?;
                out.give.push(Carried::of(items, card));
                match blank {
                    Some(slot) => out.take = Some((*slot, Carried::plain(BLANK))),
                    None => {
                        let key = items.id(BLANK)?.0;
                        let stock = self.stock(pos)?;
                        if mw_vault::vault::Stock::total(&stock, Medium::Item, key) == 0 {
                            return None;
                        }
                    }
                }
            }
            GearOp::CardInsert {
                provider,
                card,
                slot,
                stack,
            } => {
                let provider = at(*provider);
                if self.card_at(pos, provider, *card)?.is_some() {
                    return None;
                }
                let kind = read_card(items, stack.stack(items)?)?.kind;
                let fits = match kind {
                    CardKind::Process => env.feed_port,
                    CardKind::Assembly => env.assembler,
                };
                if fits.is_none() || env.world.block(provider) != fits {
                    return None;
                }
                out.take = Some((*slot, stack.clone()));
            }
            GearOp::CardEject { provider, card } => {
                let bytes = self.card_at(pos, at(*provider), *card)??.to_vec();
                out.give.push(Carried::of(items, card_stack(items, bytes)?));
            }
            GearOp::BulkVoid | GearOp::PortFluid => {}
            GearOp::PortItem { item } => {
                let id = items.id(item)?;
                // 信号口只看一样，不受指定格限制。
                let slots = usize::from(self.filter_slots(pos));
                let list = self.port_items(pos);
                if !self.is_signal(pos) && slots > 1 && list.len() >= slots && !list.contains(&id) {
                    return None;
                }
            }
            GearOp::PortCardAdd { slot, card } => {
                let kind = UpgradeCard::of(&card.item)?;
                if !self.takes_card(pos, kind, env.world, env.ports, env.point)
                    || self.card_count(pos, kind) >= kind.max()
                {
                    return None;
                }
                out.take = Some((*slot, card.clone()));
            }
            GearOp::PortCardsTake => {
                out.give = self.cards_at(pos).into_iter().map(Carried::plain).collect();
                if out.give.is_empty() {
                    return None;
                }
            }
            GearOp::MemoryCopy { slot, card } => {
                if card.item != MEMORY_ITEM {
                    return None;
                }
                let next = self.setup_at(pos, items)?.on(card);
                // 卡上已经是这份设置时什么都不用改。
                if next != *card {
                    out.rewrite = Some((*slot, card.clone(), next));
                }
            }
            GearOp::DiskFluid { slot, pour, card } => {
                if card.item != crate::PORTABLE_FLUID_ITEM {
                    return None;
                }
                let disk = card.stack(items)?;
                let moved = crate::portable_pour(items, disk, env.tank?, *pour)?;
                out.rewrite = Some((*slot, card.clone(), Carried::of(items, moved.disk)));
            }
            GearOp::MemoryPaste { card, .. } => {
                let setup = Setup::of(card)?;
                if !self.setup_fits(pos, &setup, items) {
                    return None;
                }
            }
            GearOp::CabinetClick { socket, slot, part } => {
                return self.cabinet_bag(pos, usize::from(*socket), *slot, part, items);
            }
        }
        Some(out)
    }

    /// 改库网一侧。返回 `false` 时库网没有变化。
    pub fn gear_apply(&mut self, pos: BlockPos, op: &GearOp, items: &ItemRegistry) -> bool {
        if !self.gear_target(pos, op) {
            return false;
        }
        match op {
            GearOp::RackInsert { bay, disk, .. } => {
                let bay = usize::from(*bay);
                if bay >= SLOTS || self.racks().disk(pos, bay).is_some() {
                    return false;
                }
                disk.stack(items)
                    .and_then(|stack| stack_disk(items, stack))
                    .is_some_and(|d| self.racks().insert(pos, bay, d).is_ok())
            }
            GearOp::RackEject { bay } => self.racks().eject(pos, usize::from(*bay)).is_some(),
            GearOp::DiskPriority { bay } => self.cycle_priority(pos, usize::from(*bay)),
            GearOp::DiskPartition { bay } => self.toggle_partition(pos, usize::from(*bay)),
            GearOp::BulkLock { item } => {
                let key = item.as_deref().map(|name| items.id(name).map(|i| i.0));
                key != Some(None) && self.bulk_lock(pos, key.flatten())
            }
            GearOp::BulkVoid => self.bulk_toggle_void(pos),
            GearOp::CardWrite { blank: Some(_), .. } => true,
            GearOp::CardWrite { blank: None, .. } => items
                .id(BLANK)
                .is_some_and(|id| matches!(self.take(pos, Medium::Item, id.0, 1, 1), Some(Ok(1)))),
            GearOp::CardInsert {
                provider,
                card,
                stack,
                ..
            } => {
                let provider = at(*provider);
                if self.card_at(pos, provider, *card) != Some(None) {
                    return false;
                }
                stack
                    .stack(items)
                    .and_then(|s| items.entry(s, CARD_ENTRY))
                    .is_some_and(|bytes| {
                        let slot = usize::from(*card);
                        self.providers.insert(provider, slot, bytes).is_ok()
                    })
            }
            GearOp::CardEject { provider, card } => {
                let provider = at(*provider);
                matches!(self.card_at(pos, provider, *card), Some(Some(_)))
                    && self.providers.take(provider, usize::from(*card)).is_some()
            }
            GearOp::CabinetClick { socket, part, .. } => {
                self.cabinet_click(pos, usize::from(*socket), part, items)
            }
            GearOp::PortFluid => self.next_port_fluid(pos).is_some(),
            GearOp::PortCardAdd { card, .. } => {
                UpgradeCard::of(&card.item).is_some_and(|k| self.add_card(pos, k))
            }
            GearOp::PortCardsTake => self.clear_cards(pos),
            // 储罐由宿主改。
            GearOp::MemoryCopy { .. } | GearOp::DiskFluid { .. } => true,
            GearOp::MemoryPaste { card, .. } => {
                Setup::of(card).is_some_and(|s| self.apply_setup(pos, &s, items))
            }
            GearOp::PortItem { item } => items.id(item).is_some_and(|id| {
                let name = match self.is_signal(pos) {
                    true => crate::signal_port::SIGNAL_BLOCK,
                    // 导入口和导出口改名单的做法一样。
                    false => crate::ports::EXPORT,
                };
                self.use_port(pos, name, Some(id)) != crate::PortUse::Nothing
            }),
        }
    }
}
