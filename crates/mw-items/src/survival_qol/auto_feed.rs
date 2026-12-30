//! 自动喂食选食与冷却规划：跳过锁定格与低性价比食物，按确定性评分择优。

use crate::food::Food;
use crate::item::{ItemRegistry, ItemStack};
use crate::pack_upgrades::UpgradeKind;
use crate::player::{PlayerInv, HOTBAR};

/// 自动喂食的选食策略与冷却阈值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeedPolicy {
    /// 至少缺失多少饱食度才会触发进食。
    pub min_missing: u32,
    /// 允许选中的最小单份饱足点数。
    pub min_satiety: u32,
    /// 最低性价比阈值（有效饱和度毫点 / 饱足点数）。
    pub min_efficiency_milli: u32,
    /// 两次自动喂食之间的冷却时间，毫秒。
    pub cooldown_ms: u64,
    /// 是否允许从快捷栏选取食物。
    pub allow_hotbar: bool,
}

impl Default for FeedPolicy {
    fn default() -> Self {
        Self {
            min_missing: 1,
            min_satiety: 1,
            min_efficiency_milli: 500,
            cooldown_ms: 2_000,
            allow_hotbar: true,
        }
    }
}

/// 选中食物所在的容器与格号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedSource {
    /// 收纳包中的格号。
    Pack(usize),
    /// 主背包（含快捷栏）中的格号。
    Inv(usize),
}

/// 一次自动喂食的规划结果（不直接修改背包）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeedPlan {
    /// 食物来源格。
    pub source: FeedSource,
    /// 目标格中的物品堆。
    pub stack: ItemStack,
    /// 单份饱足点数。
    pub satiety: u32,
    /// 单份有效饱和度（毫点）。
    pub saturation_milli: u32,
    /// 性价比评分（每点饱足提供的饱和度毫点）。
    pub efficiency_milli: u32,
}

/// 自动喂食冷却状态机（仅依赖外部传入的游戏时间）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FeedCooldown {
    ready_at_ms: u64,
}

impl FeedCooldown {
    /// 创建初始就绪的冷却器。
    pub const fn new() -> Self {
        Self { ready_at_ms: 0 }
    }

    /// 在 `now_ms` 时刻是否允许再次自动喂食。
    pub const fn can_feed(&self, now_ms: u64) -> bool {
        now_ms >= self.ready_at_ms
    }

    /// 距离下次可喂食还剩多少毫秒；已就绪则返回 `0`。
    pub const fn remaining_ms(&self, now_ms: u64) -> u64 {
        self.ready_at_ms.saturating_sub(now_ms)
    }

    /// 记录一次在 `now_ms` 触发的进食并进入冷却。
    pub fn trigger(&mut self, now_ms: u64, cooldown_ms: u64) {
        self.ready_at_ms = now_ms.saturating_add(cooldown_ms);
    }
}

/// 计算单份食物的性价比（有效饱和度毫点 / 饱足点数）。饱足为 0 时返回 `0`。
pub fn food_efficiency_milli(food: &Food) -> u32 {
    if food.satiety == 0 {
        return 0;
    }
    food.effective_saturation_milli() / food.satiety
}

fn better_candidate(next: &FeedPlan, best: &FeedPlan) -> bool {
    (next.efficiency_milli, next.satiety) > (best.efficiency_milli, best.satiety)
}

/// 规划本次自动喂食应吃哪份食物。
///
/// - 必须已安装并启用 `UpgradeKind::Feed`；
/// - 遵守升级筛选名单、冷却时间、锁定格及策略阈值；
/// - 跳过饱足超出 `missing` 的食物，避免浪费；
/// - 优先选择性价比（饱和度/饱足）最高的食物，同分时选饱足更高者，
///   再按收纳包优先、低格号优先。
pub fn plan_auto_feed(
    inv: &PlayerInv,
    reg: &ItemRegistry,
    missing: u32,
    now_ms: u64,
    cooldown: &FeedCooldown,
    policy: &FeedPolicy,
) -> Option<FeedPlan> {
    if missing < policy.min_missing || !cooldown.can_feed(now_ms) {
        return None;
    }
    let upgrade = inv.upgrade(reg, UpgradeKind::Feed)?;
    let mut best: Option<FeedPlan> = None;

    let mut consider = |source: FeedSource, stack: ItemStack| {
        if !upgrade.allows(reg, stack.item) {
            return;
        }
        let Some(food) = reg.get(stack.item).food.as_ref() else {
            return;
        };
        if food.satiety == 0 || food.satiety > missing || food.satiety < policy.min_satiety {
            return;
        }
        let efficiency_milli = food_efficiency_milli(food);
        if efficiency_milli < policy.min_efficiency_milli {
            return;
        }
        let candidate = FeedPlan {
            source,
            stack,
            satiety: food.satiety,
            saturation_milli: food.effective_saturation_milli(),
            efficiency_milli,
        };
        if best
            .as_ref()
            .is_none_or(|cur| better_candidate(&candidate, cur))
        {
            best = Some(candidate);
        }
    };

    for (i, slot) in inv.pack.slots().iter().enumerate() {
        if let Some(stack) = *slot {
            consider(FeedSource::Pack(i), stack);
        }
    }
    let start = if policy.allow_hotbar { 0 } else { HOTBAR };
    for (i, slot) in inv.inv.slots().iter().enumerate().skip(start) {
        if inv.locked.contains(&i) {
            continue;
        }
        if let Some(stack) = *slot {
            consider(FeedSource::Inv(i), stack);
        }
    }
    best
}
