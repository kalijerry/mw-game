//! 工具模块超限升级、负荷限制与回退退款。

use crate::{ModuleRules, RiteData, RiteError, RiteState, Vec10, HEAT, RIGID};
use serde::{Deserialize, Serialize};
/// 单个工具模块的等级与超限级数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    /// 模块当前总等级。
    pub level: u8,
    /// 超出常规上限的超限级数（至多 2）。
    pub over: u8,
}

/// 可升级和超限的工具模块集合。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    modules: Vec<Module>,
    rules: ModuleRules,
}
impl RiteState for Tool {
    fn valid(&self) -> bool {
        self.rules.valid()
            && self
                .modules
                .iter()
                .all(|m| m.over <= 2 && m.level.saturating_sub(self.rules.regular_max) == m.over)
            && self.load() <= self.rules.load_max
    }
}
impl Tool {
    /// 使用内置默认超限规则创建工具；配置不合法时返回 [`RiteError::Refused`]。
    pub fn new(modules: Vec<Module>) -> Result<Self, RiteError> {
        Self::with_rules(modules, RiteData::builtin().modules)
    }
    /// 使用指定超限规则创建工具；配置不合法时返回 [`RiteError::Refused`]。
    pub fn with_rules(modules: Vec<Module>, rules: ModuleRules) -> Result<Self, RiteError> {
        let t = Self { modules, rules };
        if !t.valid() {
            return Err(RiteError::Refused("超限配置无效".into()));
        }
        Ok(t)
    }
    /// 返回全部模块的只读切片。
    pub fn modules(&self) -> &[Module] {
        &self.modules
    }
    /// 返回全部模块的当前超限总负荷。
    pub fn load(&self) -> u8 {
        self.modules
            .iter()
            .fold(0u8, |n, m| n.saturating_add(m.over))
    }
    fn get(&self, idx: usize) -> Result<Module, RiteError> {
        self.modules
            .get(idx)
            .copied()
            .ok_or_else(|| RiteError::Refused("没有该模块".into()))
    }
    /// Only overcharge is billed here. The caller handles normal upgrades.
    pub fn raise(&mut self, idx: usize, stock: &mut Vec10) -> Result<(), RiteError> {
        let mut m = self.get(idx)?;
        if m.level >= self.rules.regular_max {
            if m.over >= 2 {
                return Err(RiteError::OverLimit("该模块最多超限 2 级".into()));
            }
            if self.load() >= self.rules.load_max {
                return Err(RiteError::Full("负荷已满".into()));
            }
            let cost = self.rules.over_cost[usize::from(m.over)];
            let available = stock[RIGID].min(stock[HEAT]);
            if available < cost {
                return Err(RiteError::Insufficient(cost - available));
            }
            stock[RIGID] -= cost;
            stock[HEAT] -= cost;
            m.over += 1;
        }
        m.level += 1;
        self.modules[idx] = m;
        Ok(())
    }
    /// 回退指定模块的一级超限，并向 `stock` 的刚与炽各返还该级超限消耗的一半。
    pub fn undo_over(&mut self, idx: usize, stock: &mut Vec10) -> Result<(), RiteError> {
        let mut m = self.get(idx)?;
        if m.over == 0 {
            return Err(RiteError::Refused("该模块未超限".into()));
        }
        m.over -= 1;
        m.level -= 1;
        let refund = self.rules.over_cost[usize::from(m.over)] / 2;
        if u32::MAX - stock[RIGID].max(stock[HEAT]) < refund {
            return Err(RiteError::NoCapacity);
        }
        stock[RIGID] += refund;
        stock[HEAT] += refund;
        self.modules[idx] = m;
        Ok(())
    }
}
