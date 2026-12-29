//! 阻塞模式与按配方隔离：防止同一多方块或供料口被多笔不同配方订单同时塞料而混料卡死。
//!
//! 规则纯函数无副作用，单机与独立服务端共用。

use crate::card::CardId;

/// 供料口/装配接口的阻塞与隔离策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockingPolicy {
    /// 阻塞模式：目标输入仓/输入罐非空时不推下一单。
    pub blocking: bool,
    /// 按配方隔离：目标正在处理或残留不同工艺卡时拒绝推送。
    pub isolate_by_recipe: bool,
    /// 允许同时在途的最大批次数；`0` 表示不限制，`1` 表示严格单批。
    pub max_in_flight: u32,
}

impl Default for BlockingPolicy {
    fn default() -> Self {
        Self::strict()
    }
}

impl BlockingPolicy {
    /// 严格模式：开启阻塞、按配方隔离并限制为单批，适合多步多方块产线。
    pub const fn strict() -> Self {
        Self {
            blocking: true,
            isolate_by_recipe: true,
            max_in_flight: 1,
        }
    }

    /// 宽松模式：不阻塞、不隔离、不限批次数，适合纯缓冲单配方机器。
    pub const fn relaxed() -> Self {
        Self {
            blocking: false,
            isolate_by_recipe: false,
            max_in_flight: 0,
        }
    }

    /// 当前策略是否存在串单混料风险，供界面提示玩家。
    pub const fn mix_risk(&self) -> bool {
        !self.blocking && !self.isolate_by_recipe
    }
}

/// 目标机器或输入仓当前的占用快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlockingTarget {
    /// 目标输入仓内当前物品数量。
    pub occupied_items: u64,
    /// 目标输入罐内当前流体毫升数。
    pub occupied_fluid_ml: u64,
    /// 目标当前绑定或残留的工艺卡。
    pub active_card: Option<CardId>,
    /// 目标当前已推送但尚未收齐回执的批次数。
    pub in_flight_batches: u32,
}

impl BlockingTarget {
    /// 目标输入仓与输入罐是否均为空。
    pub const fn is_empty(&self) -> bool {
        self.occupied_items == 0 && self.occupied_fluid_ml == 0
    }
}

/// 阻塞与隔离判定结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockingDecision {
    /// 允许推送该批次。
    Allow,
    /// 目标仓或输入罐非空，等待清空后再推送下一单。
    TargetNotEmpty {
        /// 当前占用的物品数。
        items: u64,
        /// 当前占用的流体毫升数。
        fluid_ml: u64,
    },
    /// 目标正在执行或残留另一张工艺卡，禁止混料推送。
    RecipeMismatch {
        /// 目标当前绑定的工艺卡。
        active: CardId,
        /// 尝试推送的工艺卡。
        incoming: CardId,
    },
    /// 目标在途批次数已达策略上限。
    BatchLimitReached {
        /// 当前在途批次数。
        in_flight: u32,
        /// 策略允许的上限。
        limit: u32,
    },
}

impl BlockingDecision {
    /// 是否允许立即推送。
    pub const fn is_allowed(&self) -> bool {
        matches!(self, Self::Allow)
    }
}

/// 判定是否可将 `incoming` 工艺卡的下一批推送到 `target`。
pub fn check_blocking(
    policy: &BlockingPolicy,
    target: &BlockingTarget,
    incoming: CardId,
) -> BlockingDecision {
    if policy.blocking && !target.is_empty() {
        return BlockingDecision::TargetNotEmpty {
            items: target.occupied_items,
            fluid_ml: target.occupied_fluid_ml,
        };
    }
    if policy.isolate_by_recipe {
        if let Some(active) = target.active_card {
            if active != incoming {
                return BlockingDecision::RecipeMismatch { active, incoming };
            }
        }
    }
    if policy.max_in_flight > 0 && target.in_flight_batches >= policy.max_in_flight {
        return BlockingDecision::BatchLimitReached {
            in_flight: target.in_flight_batches,
            limit: policy.max_in_flight,
        };
    }
    BlockingDecision::Allow
}

/// 按策略从待发队列里选出第一笔可安全推送的订单下标。
///
/// 当目标被占用或配方冲突时跳过不兼容订单；严格阻塞下无一可发则返回 `None`。
pub fn select_next_order(
    policy: &BlockingPolicy,
    target: &BlockingTarget,
    pending_cards: &[CardId],
) -> Option<usize> {
    pending_cards
        .iter()
        .position(|&card| check_blocking(policy, target, card).is_allowed())
}
