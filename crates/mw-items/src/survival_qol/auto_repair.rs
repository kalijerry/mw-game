//! 自动修补耗材与能量扣除规则：分档阈值触发，支持护甲与工具耐久恢复。

use crate::armor::ARMOR_WEAR_KEY;
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::player::{PlayerInv, HOTBAR};

/// 自动修补分档：越高档越早介入修补。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairTier {
    /// 基础修补：至少损耗 50% 才触发。
    Patch,
    /// 常规维护：至少损耗 25% 即触发。
    Maintain,
    /// 高阶整备：只要有磨损（> 0）即触发。
    Full,
}

impl RepairTier {
    /// 触发修补的最小磨损千分比。
    pub const fn threshold_permille(self) -> u32 {
        match self {
            Self::Patch => 500,
            Self::Maintain => 250,
            Self::Full => 1,
        }
    }

    /// 是否达到该档位的触发条件。
    pub fn should_repair(self, wear: u32, max_durability: u32) -> bool {
        if wear == 0 || max_durability == 0 {
            return false;
        }
        let worn_permille = (u64::from(wear) * 1_000) / u64::from(max_durability);
        worn_permille >= u64::from(self.threshold_permille())
    }
}

/// 待修补装备所在的槽位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairSourceKind {
    /// 护甲槽（0..4）。
    Armor(usize),
    /// 主手手持的快捷栏格。
    Held(usize),
    /// 副手格。
    Offhand,
}

/// 自动修补的耗材与能量策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepairPolicy {
    /// 修补触发档位。
    pub tier: RepairTier,
    /// 可消耗的修补耗材物品（若为空则仅走能量修补）。
    pub consumable_item: Option<ItemId>,
    /// 单件耗材可恢复的耐久点数。
    pub repair_per_consumable: u32,
    /// 每恢复 1 点耐久所需能量。
    pub energy_per_durability: u64,
    /// 当前可用能量预算。
    pub available_energy: u64,
}

/// 耗材来源格位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsumableSource {
    /// 收纳包中的格号。
    Pack(usize),
    /// 主背包（不含锁定格与快捷栏）中的格号。
    Inv(usize),
}

/// 自动修补规划结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepairPlan {
    /// 被修补的装备位置。
    pub target: RepairSourceKind,
    /// 本次恢复的耐久点数。
    pub repair_amount: u32,
    /// 若使用耗材：`(来源格, 物品ID, 消耗件数)`。
    pub consumable_used: Option<(ConsumableSource, ItemId, u32)>,
    /// 若使用能量：应扣除的能量值。
    pub energy_cost: u64,
    /// 修补后的目标物品堆。
    pub new_stack: ItemStack,
}

/// 对护甲堆叠恢复 `amount` 点耐久（减少 `armor.wear`，下限为 `0`）。
pub fn repair_armor_stack(reg: &ItemRegistry, stack: ItemStack, amount: u32) -> ItemStack {
    if amount == 0 || reg.armor_spec(stack).is_none() {
        return stack;
    }
    let new_wear = reg.armor_wear(stack).saturating_sub(amount);
    reg.with_entry(
        stack,
        ARMOR_WEAR_KEY,
        (new_wear > 0).then(|| new_wear.to_le_bytes().to_vec()),
    )
}

fn find_consumable(inv: &PlayerInv, item: ItemId) -> Option<(ConsumableSource, u32)> {
    for (i, slot) in inv.pack.slots().iter().enumerate() {
        if let Some(s) = *slot {
            if s.item == item && s.data.is_none() && s.count > 0 {
                return Some((ConsumableSource::Pack(i), s.count));
            }
        }
    }
    for (i, slot) in inv.inv.slots().iter().enumerate().skip(HOTBAR) {
        if inv.locked.contains(&i) {
            continue;
        }
        if let Some(s) = *slot {
            if s.item == item && s.data.is_none() && s.count > 0 {
                return Some((ConsumableSource::Inv(i), s.count));
            }
        }
    }
    None
}

fn plan_for_stack(
    inv: &PlayerInv,
    reg: &ItemRegistry,
    target: RepairSourceKind,
    stack: ItemStack,
    is_armor: bool,
    policy: &RepairPolicy,
) -> Option<RepairPlan> {
    let (rem, max) = if is_armor {
        reg.armor_durability(stack)?
    } else {
        reg.tool_durability(stack)?
    };
    let wear = max.saturating_sub(rem);
    if !policy.tier.should_repair(wear, max) {
        return None;
    }

    if let Some(item) = policy.consumable_item {
        if policy.repair_per_consumable > 0 {
            if let Some((source, have)) = find_consumable(inv, item) {
                let needed = wear.div_ceil(policy.repair_per_consumable).max(1);
                let use_count = needed.min(have);
                let repair_amount = use_count
                    .saturating_mul(policy.repair_per_consumable)
                    .min(wear);
                let new_stack = if is_armor {
                    repair_armor_stack(reg, stack, repair_amount)
                } else {
                    reg.repair_tool(stack, repair_amount)
                };
                return Some(RepairPlan {
                    target,
                    repair_amount,
                    consumable_used: Some((source, item, use_count)),
                    energy_cost: 0,
                    new_stack,
                });
            }
        }
    }

    if policy.energy_per_durability > 0 && policy.available_energy >= policy.energy_per_durability {
        let affordable =
            (policy.available_energy / policy.energy_per_durability).min(u64::from(wear));
        let repair_amount = affordable as u32;
        if repair_amount == 0 {
            return None;
        }
        let energy_cost = u64::from(repair_amount).saturating_mul(policy.energy_per_durability);
        let new_stack = if is_armor {
            repair_armor_stack(reg, stack, repair_amount)
        } else {
            reg.repair_tool(stack, repair_amount)
        };
        return Some(RepairPlan {
            target,
            repair_amount,
            consumable_used: None,
            energy_cost,
            new_stack,
        });
    }

    None
}

/// 规划一次自动修补：优先检查护甲槽（0..4），其次主手格，最后副手格。
/// 优先使用耗材，耗材不足时回退到能量预算。
pub fn plan_auto_repair(
    inv: &PlayerInv,
    reg: &ItemRegistry,
    policy: &RepairPolicy,
) -> Option<RepairPlan> {
    for (slot, stack) in inv.armor.slots().iter().enumerate() {
        if let Some(s) = *stack {
            if let Some(plan) =
                plan_for_stack(inv, reg, RepairSourceKind::Armor(slot), s, true, policy)
            {
                return Some(plan);
            }
        }
    }
    if let Some(held) = inv.held() {
        if let Some(plan) = plan_for_stack(
            inv,
            reg,
            RepairSourceKind::Held(inv.selected),
            held,
            false,
            policy,
        ) {
            return Some(plan);
        }
    }
    if let Some(off) = inv.off_held() {
        if let Some(plan) = plan_for_stack(inv, reg, RepairSourceKind::Offhand, off, false, policy)
        {
            return Some(plan);
        }
    }
    None
}

/// 将规划好的修补方案应用到玩家背包（扣除耗材并写回新物品堆）。
/// 能量扣除由外部能量容器按 `plan.energy_cost` 结算。
pub fn apply_auto_repair(inv: &mut PlayerInv, plan: &RepairPlan) -> bool {
    if let Some((source, item, count)) = plan.consumable_used {
        let taken = match source {
            ConsumableSource::Pack(i) => inv
                .pack
                .get(i)
                .filter(|s| s.item == item && s.count >= count)
                .and_then(|_| inv.pack.take_from(i, count)),
            ConsumableSource::Inv(i) => inv
                .inv
                .get(i)
                .filter(|s| s.item == item && s.count >= count)
                .and_then(|_| inv.inv.take_from(i, count)),
        };
        if taken.is_none_or(|s| s.count != count) {
            return false;
        }
    }
    match plan.target {
        RepairSourceKind::Armor(slot) => inv.armor.set(slot, Some(plan.new_stack)),
        RepairSourceKind::Held(slot) => inv.inv.set(slot, Some(plan.new_stack)),
        RepairSourceKind::Offhand => inv.off.set(0, Some(plan.new_stack)),
    }
    true
}
