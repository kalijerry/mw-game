//! 各升级的效果：拾取与磁吸、喂食选哪份、补货、存入哪些、满九压缩。

use super::UpgradeKind;
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::player::{PlayerInv, HOTBAR};
use crate::recipe::RecipeRegistry;

/// 磁吸升级的拾取半径，米。
pub const MAGNET_RADIUS: u8 = 6;

/// 能原样拆回的九合一：`(料, 成品)`。九件料出一件成品，且一件成品能拆回九件料。
pub fn compaction_pairs(recipes: &RecipeRegistry) -> Vec<(ItemId, ItemId)> {
    let grid = || recipes.all().iter().filter(|r| r.is_grid());
    let back = |block: ItemId, part: ItemId| {
        grid().any(|r| {
            r.output == ItemStack::new(part, 9) && r.ingredients() == [ItemStack::new(block, 1)]
        })
    };
    let mut pairs: Vec<(ItemId, ItemId)> = Vec::new();
    for r in grid().filter(|r| r.output.count == 1 && r.output.data.is_none()) {
        let needs = r.ingredients();
        if let [one] = needs[..] {
            let seen = pairs.iter().any(|p| p.0 == one.item);
            if one.count == 9 && !seen && back(r.output.item, one.item) {
                pairs.push((one.item, r.output.item));
            }
        }
    }
    pairs
}

impl PlayerInv {
    /// 拾取筛选是否让这种物品自动入包；没装筛选升级一律放行。
    pub fn pickup_allows(&self, reg: &ItemRegistry, item: ItemId) -> bool {
        self.upgrade(reg, UpgradeKind::Pickup)
            .is_none_or(|u| u.allows(reg, item))
    }

    /// 磁吸半径，米；没装或名单不放行返回 0。`item` 为空时只问装没装。
    pub fn pack_magnet(&self, reg: &ItemRegistry, item: Option<ItemId>) -> u8 {
        self.upgrade(reg, UpgradeKind::Magnet)
            .filter(|u| item.is_none_or(|i| u.allows(reg, i)))
            .map_or(0, |_| MAGNET_RADIUS)
    }

    /// 自动喂食该吃哪一份：饱腹缺口装得下它的整份饱足时才吃，不浪费。先背包后主背包。
    pub fn feed_choice(&self, reg: &ItemRegistry, missing: u32) -> Option<ItemStack> {
        let u = self.upgrade(reg, UpgradeKind::Feed)?;
        self.pack
            .slots()
            .iter()
            .chain(self.inv.slots())
            .flatten()
            .copied()
            .find(|s| {
                let food = reg.get(s.item).food.as_ref();
                food.is_some_and(|f| f.satiety > 0 && f.satiety <= missing) && u.allows(reg, s.item)
            })
    }

    /// 手持格原本是 `before`、现在空了：从背包和主背包里换一堆同种的上来。
    pub fn refill_held(&mut self, reg: &ItemRegistry, before: ItemStack) -> bool {
        let slot = self.selected;
        let allowed = self
            .upgrade(reg, UpgradeKind::Refill)
            .is_some_and(|u| u.allows(reg, before.item));
        if !allowed || self.inv.get(slot).is_some() {
            return false;
        }
        // 先找附加数据完全一样的，再找同一种（磨损过的工具）。
        for exact in [true, false] {
            let hit = |s: &Option<ItemStack>| {
                s.is_some_and(|s| s.item == before.item && (!exact || s.same_kind(&before)))
            };
            if let Some(i) = self.pack.slots().iter().position(hit) {
                let stack = self.pack.slot_mut(i).take();
                self.inv.set(slot, stack);
                return true;
            }
            let main = self.inv.slots().iter().enumerate().skip(HOTBAR);
            let found = main
                .filter(|(i, s)| !self.locked.contains(i) && hit(s))
                .map(|(i, _)| i)
                .next();
            if let Some(i) = found {
                let stack = self.inv.slot_mut(i).take();
                self.inv.set(slot, stack);
                return true;
            }
        }
        false
    }

    /// 一键存入要搬的格：`(是否收纳包, 格号)`。只挑箱子里已有同种、名单放行的，
    /// 快捷栏与锁定的格不动。没装升级返回空。
    pub fn deposit_cells(&self, reg: &ItemRegistry, in_box: &[ItemId]) -> Vec<(bool, usize)> {
        let Some(u) = self.upgrade(reg, UpgradeKind::Deposit) else {
            return Vec::new();
        };
        let wanted = |s: &Option<ItemStack>| {
            s.is_some_and(|s| in_box.contains(&s.item) && u.allows(reg, s.item))
        };
        let main = self.inv.slots().iter().enumerate().skip(HOTBAR);
        let pack = self.pack.slots().iter().enumerate();
        main.filter(|(i, s)| !self.locked.contains(i) && wanted(s))
            .map(|(i, _)| (false, i))
            .chain(pack.filter(|(_, s)| wanted(s)).map(|(i, _)| (true, i)))
            .collect()
    }

    /// 满九压缩一遍，返回做成的 `(料, 成品, 份数)`。只动主背包（快捷栏与锁定格除外）和背包；
    /// 成品放不下的那一种原样不动。带附加数据的堆不参与。
    pub fn compact(
        &mut self,
        reg: &ItemRegistry,
        pairs: &[(ItemId, ItemId)],
    ) -> Vec<(ItemId, ItemId, u32)> {
        let Some(u) = self.upgrade(reg, UpgradeKind::Compact) else {
            return Vec::new();
        };
        let mut done = Vec::new();
        for &(part, block) in pairs {
            if !u.allows(reg, part) {
                continue;
            }
            let plain = |s: ItemStack| s.item == part && s.data.is_none();
            let mut trial = self.clone();
            let have: u32 = trial
                .inv
                .slots()
                .iter()
                .enumerate()
                .filter(|(i, _)| *i >= HOTBAR && !self.locked.contains(i))
                .filter_map(|(_, s)| *s)
                .chain(trial.pack.slots().iter().flatten().copied())
                .filter(|&s| plain(s))
                .map(|s| s.count)
                .sum();
            let times = have / 9;
            if times == 0 {
                continue;
            }
            let mut left = times * 9;
            for i in 0..trial.pack.len() {
                if trial.pack.get(i).is_some_and(plain) {
                    left -= trial.pack.take_from(i, left).map_or(0, |s| s.count);
                }
            }
            for i in HOTBAR..trial.inv.len() {
                if !self.locked.contains(&i) && trial.inv.get(i).is_some_and(plain) {
                    left -= trial.inv.take_from(i, left).map_or(0, |s| s.count);
                }
            }
            if trial.give(reg, ItemStack::new(block, times)).is_none() {
                *self = trial;
                done.push((part, block, times));
            }
        }
        done
    }
}
