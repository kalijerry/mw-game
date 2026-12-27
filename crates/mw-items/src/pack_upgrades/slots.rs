//! 装上、取下和改设置。规则都作用在背部槽的背包上。

use super::{upgrade_slots, with_upgrades, Upgrade, UpgradeKind, FILTER_MAX};
use crate::item::ItemRegistry;
use crate::player::PlayerInv;

impl PlayerInv {
    fn store_upgrades(&mut self, reg: &ItemRegistry, list: &[Upgrade]) {
        if let Some(pack) = self.back.get(0) {
            self.back.set(0, Some(with_upgrades(reg, pack, list)));
        }
    }

    /// 点选第 `index` 个升级格：手上拿着升级件就装上（占用的格则对换），空手则取下。
    /// 装不上（没背包、格号超出、同种已装、手里不是升级件）返回假，状态不变。
    pub fn click_upgrade(&mut self, reg: &ItemRegistry, index: usize) -> bool {
        let Some(pack) = self.back.get(0) else {
            return false;
        };
        if index >= upgrade_slots(reg, pack.item) {
            return false;
        }
        let mut list = self.pack_upgrades(reg);
        let Some(held) = self.cursor.0 else {
            if index >= list.len() {
                return false;
            }
            let gone = list.remove(index);
            let Some(item) = reg.id(gone.kind.key()) else {
                return false;
            };
            self.cursor.0 = Some(crate::ItemStack::new(item, 1));
            self.store_upgrades(reg, &list);
            return true;
        };
        let Some(kind) = UpgradeKind::from_key(&reg.get(held.item).key) else {
            return false;
        };
        let elsewhere = list
            .iter()
            .enumerate()
            .any(|(i, u)| i != index && u.kind == kind);
        if elsewhere || held.data.is_some() {
            return false;
        }
        if index >= list.len() {
            list.push(Upgrade::new(kind));
            self.cursor.0 = (held.count > 1).then(|| held.with_count(held.count - 1));
        } else {
            // 对换：手上只能是单件，换下来的放回手上。
            let old = reg.id(list[index].kind.key());
            let (Some(old), 1) = (old, held.count) else {
                return false;
            };
            if list[index].kind == kind {
                return false;
            }
            list[index] = Upgrade::new(kind);
            self.cursor.0 = Some(crate::ItemStack::new(old, 1));
        }
        self.store_upgrades(reg, &list);
        true
    }

    /// 把第 `index` 个升级件直接收回背包；放不下返回假，状态不变。
    pub fn take_upgrade(&mut self, reg: &ItemRegistry, index: usize) -> bool {
        let mut list = self.pack_upgrades(reg);
        if index >= list.len() {
            return false;
        }
        let gone = list.remove(index);
        let Some(item) = reg.id(gone.kind.key()) else {
            return false;
        };
        let mut trial = self.clone();
        trial.store_upgrades(reg, &list);
        if trial.give(reg, crate::ItemStack::new(item, 1)).is_some() {
            return false;
        }
        *self = trial;
        true
    }

    /// 改第 `index` 件升级的设置：`button` 0 用手上的物品记名单第 `cell` 格（空手则清掉该格，
    /// 不消耗物品），1 切换名单含义，2 切换启用。没有这件升级返回假。
    pub fn config_upgrade(
        &mut self,
        reg: &ItemRegistry,
        index: usize,
        cell: usize,
        button: u8,
    ) -> bool {
        let mut list = self.pack_upgrades(reg);
        let held = self.cursor.0.map(|s| reg.get(s.item).key.clone());
        let Some(u) = list.get_mut(index) else {
            return false;
        };
        match button {
            0 => match held {
                Some(key) if cell < FILTER_MAX => {
                    if u.filter.contains(&key) || key.len() > usize::from(u8::MAX) {
                        return false;
                    }
                    match u.filter.get_mut(cell) {
                        Some(old) => *old = key,
                        None => u.filter.push(key),
                    }
                }
                None if cell < u.filter.len() => {
                    u.filter.remove(cell);
                }
                _ => return false,
            },
            1 => u.except = !u.except,
            2 => u.enabled = !u.enabled,
            _ => return false,
        }
        self.store_upgrades(reg, &list);
        true
    }
}
