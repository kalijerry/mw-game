//! 库存水位维持器：为指定物品或流体维护目标上下限，低补高停并用迟滞避免抖动与超产。
//!
//! 结合 [`Commitments`] 计算有效库存（实存 + 在申/在制/在途），保证同一份缺口不会重复下单。

use std::collections::BTreeMap;

use crate::media::Medium;
use crate::restock::Commitments;
use crate::Key;

/// 单种物品或流体的水位维持规则。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelRule {
    /// 介质类型（物品或流体）。
    pub medium: Medium,
    /// 资源编号。
    pub key: Key,
    /// 下限阈值：有效库存严格低于该值时启动补货。
    pub low: u64,
    /// 上限目标：补货时补到此水位，达到或超过时停单。
    pub high: u64,
    /// 单次最多下发的补货数量；`0` 表示不限制单次批量。
    pub max_batch: u64,
}

impl LevelRule {
    /// 规则是否合法：上限必须大于零且不低于下限。
    pub const fn is_valid(&self) -> bool {
        self.high > 0 && self.low <= self.high
    }

    /// 计算当前水位下新的迟滞状态与动作。
    ///
    /// - 当有效库存 `stock + commitments.total()` 达到或超过 `high` 时停单并回到 [`LevelState::Idle`]；
    /// - 当处于 [`LevelState::Idle`] 且有效库存严格低于 `low` 时进入 [`LevelState::Restocking`] 并下单；
    /// - 当处于 [`LevelState::Restocking`] 且有效库存仍低于 `high` 时按剩余差额继续补单；
    /// - 否则保持现状，避免阈值附近抖动与重复下单。
    pub fn evaluate(
        &self,
        state: LevelState,
        stock: u64,
        commitments: &Commitments,
    ) -> (LevelState, LevelAction) {
        if !self.is_valid() {
            return (LevelState::Idle, LevelAction::Hold);
        }
        let effective = stock.saturating_add(commitments.total());
        if effective >= self.high {
            let action = if state == LevelState::Restocking {
                LevelAction::Stop
            } else {
                LevelAction::Hold
            };
            return (LevelState::Idle, action);
        }
        let need_restock = match state {
            LevelState::Idle => effective < self.low,
            LevelState::Restocking => effective < self.high,
        };
        if !need_restock {
            return (LevelState::Idle, LevelAction::Hold);
        }
        let deficit = self.high - effective;
        let qty = if self.max_batch == 0 {
            deficit
        } else {
            deficit.min(self.max_batch)
        };
        if qty == 0 {
            (LevelState::Restocking, LevelAction::Hold)
        } else {
            (LevelState::Restocking, LevelAction::Request(qty))
        }
    }
}

/// 水位维持器的迟滞状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LevelState {
    /// 未在补货（正常等待或已停单）。
    #[default]
    Idle,
    /// 正在向 `high` 水位补货。
    Restocking,
}

/// 单次水位评估给出的动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelAction {
    /// 无需动作。
    Hold,
    /// 需要补充指定数量的物品或流体。
    Request(u64),
    /// 已达到或超过上限，停止补单。
    Stop,
}

/// 管理多条水位维持规则的确定性集合。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LevelKeeper {
    rules: BTreeMap<(Medium, Key), (LevelRule, LevelState)>,
}

impl LevelKeeper {
    /// 创建一个空的水位维持器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 添加或更新一条水位规则；规则不合法时返回 `false` 且不修改原状态。
    pub fn set(&mut self, rule: LevelRule) -> bool {
        if !rule.is_valid() {
            return false;
        }
        let id = (rule.medium, rule.key);
        let state = self.rules.get(&id).map_or(LevelState::Idle, |&(_, s)| s);
        self.rules.insert(id, (rule, state));
        true
    }

    /// 移除指定资源的水位规则。
    pub fn remove(&mut self, medium: Medium, key: Key) -> bool {
        self.rules.remove(&(medium, key)).is_some()
    }

    /// 查询指定资源的规则。
    pub fn rule(&self, medium: Medium, key: Key) -> Option<LevelRule> {
        self.rules.get(&(medium, key)).map(|&(r, _)| r)
    }

    /// 查询指定资源当前的迟滞状态。
    pub fn state(&self, medium: Medium, key: Key) -> Option<LevelState> {
        self.rules.get(&(medium, key)).map(|&(_, s)| s)
    }

    /// 当前登记的规则数量。
    pub fn len(&self) -> usize {
        self.rules.len()
    }

    /// 是否没有任何水位规则。
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// 按 `(Medium, Key)` 升序遍历全部规则及其当前迟滞状态。
    pub fn iter(&self) -> impl Iterator<Item = (&LevelRule, LevelState)> {
        self.rules.values().map(|(rule, state)| (rule, *state))
    }

    /// 读档恢复单条规则及其迟滞状态；规则不合法时返回 `false` 且不修改原状态。
    pub fn restore(&mut self, rule: LevelRule, state: LevelState) -> bool {
        if !rule.is_valid() {
            return false;
        }
        self.rules.insert((rule.medium, rule.key), (rule, state));
        true
    }

    /// 对单条规则执行一次水位评估并更新其内部迟滞状态。
    pub fn tick_one(
        &mut self,
        medium: Medium,
        key: Key,
        stock: u64,
        commitments: &Commitments,
    ) -> Option<LevelAction> {
        let (rule, state) = self.rules.get_mut(&(medium, key))?;
        let (next, action) = rule.evaluate(*state, stock, commitments);
        *state = next;
        Some(action)
    }

    /// 按 `(Medium, Key)` 升序确定性评估全部规则，返回需要发起请求或停单的动作。
    pub fn tick_all<F>(&mut self, mut snapshot: F) -> Vec<(Medium, Key, LevelAction)>
    where
        F: FnMut(Medium, Key) -> (u64, Commitments),
    {
        let mut out = Vec::new();
        for (&(medium, key), (rule, state)) in &mut self.rules {
            let (stock, commitments) = snapshot(medium, key);
            let (next, action) = rule.evaluate(*state, stock, &commitments);
            *state = next;
            if action != LevelAction::Hold {
                out.push((medium, key, action));
            }
        }
        out
    }
}
