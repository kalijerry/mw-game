//! 遗物箱一键回装规划：严格不覆写玩家当前手里或身上已有的新装备，余项留存返回。

use crate::armor::ARMOR_SLOTS;
use crate::item::{ItemRegistry, ItemStack};
use crate::player::{PlayerInv, HOTBAR};
use crate::player_trinkets::TRINKET_SLOTS;
use crate::Expand;

/// 遗物箱记录的原始穿戴/快捷栏槽位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelicSlot {
    /// 护甲槽（0..4）。
    Armor(usize),
    /// 饰品槽（0..6）。
    Trinket(usize),
    /// 背部收纳包槽。
    Back,
    /// 副手槽。
    Offhand,
    /// 快捷栏格（0..9）。
    Hotbar(usize),
}

/// 遗物箱中的单条装备记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelicItem {
    /// 原先所在的槽位。
    pub slot: RelicSlot,
    /// 记录的物品堆。
    pub stack: ItemStack,
}

/// 遗物箱一键回装的规划报告。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RebindReport {
    /// 可以安全穿回原槽位的装备。
    pub equipped: Vec<(RelicSlot, ItemStack)>,
    /// 因槽位已有新装备或不再合法而保留在遗物箱里的余项。
    pub kept_in_relic: Vec<RelicItem>,
}

fn slot_can_accept(inv: &PlayerInv, reg: &ItemRegistry, entry: RelicItem) -> bool {
    match entry.slot {
        RelicSlot::Armor(s) => {
            s < ARMOR_SLOTS
                && entry.stack.count == 1
                && inv.armor.get(s).is_none()
                && inv.armor_allows(reg, s, entry.stack.item)
        }
        RelicSlot::Trinket(s) => {
            s < TRINKET_SLOTS
                && entry.stack.count == 1
                && inv.trinkets.get(s).is_none()
                && inv.trinket_allows(reg, s, entry.stack.item)
        }
        RelicSlot::Back => {
            entry.stack.count == 1
                && inv.back.get(0).is_none()
                && matches!(reg.get(entry.stack.item).expand, Some(Expand::Pack { .. }))
        }
        RelicSlot::Offhand => inv.off.get(0).is_none(),
        RelicSlot::Hotbar(s) => s < HOTBAR && inv.inv.get(s).is_none(),
    }
}

fn write_slot(inv: &mut PlayerInv, reg: &ItemRegistry, entry: RelicItem) {
    match entry.slot {
        RelicSlot::Armor(s) => inv.armor.set(s, Some(entry.stack)),
        RelicSlot::Trinket(s) => inv.trinkets.set(s, Some(entry.stack)),
        RelicSlot::Back => {
            inv.back.set(0, Some(entry.stack));
            inv.fit(reg);
        }
        RelicSlot::Offhand => inv.off.set(0, Some(entry.stack)),
        RelicSlot::Hotbar(s) => inv.inv.set(s, Some(entry.stack)),
    }
}

/// 生成遗物箱一键回装规划（不修改 `inv`）：
/// - 若目标槽位已有玩家新装备，或出现重复目标槽位/不合法物品，均保留在 `kept_in_relic`；
/// - 使用克隆的临时状态推演，保证同槽位多件遗物及同种饰品排重准确无误。
pub fn plan_relic_rebind(inv: &PlayerInv, reg: &ItemRegistry, relic: &[RelicItem]) -> RebindReport {
    let mut trial = inv.clone();
    let mut report = RebindReport::default();
    for &entry in relic {
        if slot_can_accept(&trial, reg, entry) {
            write_slot(&mut trial, reg, entry);
            report.equipped.push((entry.slot, entry.stack));
        } else {
            report.kept_in_relic.push(entry);
        }
    }
    report
}

/// 执行遗物箱一键回装，返回仍须留在遗物箱里的余项。
pub fn apply_relic_rebind(
    inv: &mut PlayerInv,
    reg: &ItemRegistry,
    relic: &[RelicItem],
) -> Vec<RelicItem> {
    let mut kept = Vec::new();
    for &entry in relic {
        if slot_can_accept(inv, reg, entry) {
            write_slot(inv, reg, entry);
        } else {
            kept.push(entry);
        }
    }
    kept
}
