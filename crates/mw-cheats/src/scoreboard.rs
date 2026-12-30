//! 计分板（`/scoreboard`）目标、显示槽位、得分与一次性触发器规则。
//!
//! 本模块仅维护纯内存确定性状态（使用 `BTreeMap`/`BTreeSet` 保证遍历顺序固定），
//! 不依赖世界存储、网络或墙钟。权限校验由宿主负责。

pub mod codec;
mod codec_entities;
mod codec_tags;
mod codec_wire;
mod types;

pub use types::{
    DisplaySlot, Objective, ObjectiveCriterion, ScoreEntry, ScoreboardError, MAX_SCORE_NAME_LEN,
};

use crate::RangeBound;
use std::collections::BTreeMap;
use types::validate_ident;

/// 计分板状态容器。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scoreboard {
    objectives: BTreeMap<String, Objective>,
    slots: [Option<String>; 3],
}

impl Scoreboard {
    /// 创建空计分板。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册新的计分目标；重名或非法标识返回错误。
    pub fn add_objective(
        &mut self,
        name: &str,
        criterion: ObjectiveCriterion,
        display_name: &str,
    ) -> Result<(), ScoreboardError> {
        validate_ident(name, "objective")?;
        if self.objectives.contains_key(name) {
            return Err(ScoreboardError(format!("objective already exists: {name}")));
        }
        let shown = if display_name.is_empty() {
            name
        } else {
            display_name
        };
        self.objectives.insert(
            name.to_owned(),
            Objective::new(name.to_owned(), criterion, shown.to_owned()),
        );
        Ok(())
    }

    /// 删除指定计分目标，并清空指向它的显示槽位。
    pub fn remove_objective(&mut self, name: &str) -> Result<Objective, ScoreboardError> {
        let removed = self
            .objectives
            .remove(name)
            .ok_or_else(|| ScoreboardError(format!("unknown objective: {name}")))?;
        for slot in &mut self.slots {
            if slot.as_deref() == Some(name) {
                *slot = None;
            }
        }
        Ok(removed)
    }

    /// 按名称查询目标。
    #[must_use]
    pub fn objective(&self, name: &str) -> Option<&Objective> {
        self.objectives.get(name)
    }

    /// 按字典序遍历所有目标名。
    pub fn objective_names(&self) -> impl Iterator<Item = &str> {
        self.objectives.keys().map(String::as_str)
    }

    /// 设置或清空显示槽位；目标不存在时报错且不改动原槽位。
    pub fn set_display(
        &mut self,
        slot: DisplaySlot,
        objective: Option<&str>,
    ) -> Result<(), ScoreboardError> {
        if let Some(name) = objective {
            if !self.objectives.contains_key(name) {
                return Err(ScoreboardError(format!("unknown objective: {name}")));
            }
        }
        self.slots[slot.index()] = objective.map(str::to_owned);
        Ok(())
    }

    /// 读取显示槽位当前绑定的目标名。
    #[must_use]
    pub fn display(&self, slot: DisplaySlot) -> Option<&str> {
        self.slots[slot.index()].as_deref()
    }

    /// 读取显示槽位当前绑定的目标对象。
    #[must_use]
    pub fn displayed_objective(&self, slot: DisplaySlot) -> Option<&Objective> {
        let name = self.display(slot)?;
        self.objectives.get(name)
    }

    /// 直接设置条目分数。
    pub fn set_score(
        &mut self,
        objective: &str,
        holder: &str,
        value: i64,
    ) -> Result<i64, ScoreboardError> {
        validate_ident(holder, "holder")?;
        let obj = self.objective_mut(objective)?;
        obj.scores.insert(holder.to_owned(), value);
        Ok(value)
    }

    /// 增加条目分数（溢出时报错且保持原值）。
    pub fn add_score(
        &mut self,
        objective: &str,
        holder: &str,
        delta: i64,
    ) -> Result<i64, ScoreboardError> {
        validate_ident(holder, "holder")?;
        let obj = self.objective_mut(objective)?;
        let current = obj.scores.get(holder).copied().unwrap_or(0);
        let next = current
            .checked_add(delta)
            .ok_or_else(|| ScoreboardError("score overflow".to_owned()))?;
        obj.scores.insert(holder.to_owned(), next);
        Ok(next)
    }

    /// 减少条目分数（溢出时报错且保持原值）。
    pub fn sub_score(
        &mut self,
        objective: &str,
        holder: &str,
        delta: i64,
    ) -> Result<i64, ScoreboardError> {
        validate_ident(holder, "holder")?;
        let obj = self.objective_mut(objective)?;
        let current = obj.scores.get(holder).copied().unwrap_or(0);
        let next = current
            .checked_sub(delta)
            .ok_or_else(|| ScoreboardError("score overflow".to_owned()))?;
        obj.scores.insert(holder.to_owned(), next);
        Ok(next)
    }

    /// 查询条目分数。
    pub fn score(&self, objective: &str, holder: &str) -> Result<Option<i64>, ScoreboardError> {
        let obj = self
            .objectives
            .get(objective)
            .ok_or_else(|| ScoreboardError(format!("unknown objective: {objective}")))?;
        Ok(obj.score(holder))
    }

    /// 重置（删除）某目标下某持有者的分数与触发授权，并返回原分数。
    pub fn reset_score(
        &mut self,
        objective: &str,
        holder: &str,
    ) -> Result<Option<i64>, ScoreboardError> {
        let obj = self.objective_mut(objective)?;
        obj.trigger_enabled.remove(holder);
        Ok(obj.scores.remove(holder))
    }

    /// 区间查询（闭区间，结果确定性排序）。
    pub fn query_range(
        &self,
        objective: &str,
        range: RangeBound<i64>,
    ) -> Result<Vec<ScoreEntry>, ScoreboardError> {
        let obj = self
            .objectives
            .get(objective)
            .ok_or_else(|| ScoreboardError(format!("unknown objective: {objective}")))?;
        Ok(obj.query_range(range))
    }

    /// 为指定持有者开启某个 `trigger` 目标的单次授权。
    pub fn enable_trigger(&mut self, objective: &str, holder: &str) -> Result<(), ScoreboardError> {
        validate_ident(holder, "holder")?;
        let obj = self.objective_mut(objective)?;
        if !obj.criterion.is_trigger() {
            return Err(ScoreboardError(format!(
                "objective is not a trigger: {objective}"
            )));
        }
        obj.trigger_enabled.insert(holder.to_owned());
        Ok(())
    }

    /// 执行一次已授权的触发器增量操作；成功后立即撤销授权。
    ///
    /// 若发生溢出，报错并保留原分数与授权状态。
    pub fn trigger(
        &mut self,
        objective: &str,
        holder: &str,
        delta: i64,
    ) -> Result<i64, ScoreboardError> {
        validate_ident(holder, "holder")?;
        let obj = self.objective_mut(objective)?;
        if !obj.criterion.is_trigger() {
            return Err(ScoreboardError(format!(
                "objective is not a trigger: {objective}"
            )));
        }
        if !obj.trigger_enabled.contains(holder) {
            return Err(ScoreboardError(format!(
                "trigger not enabled for {holder} on {objective}"
            )));
        }
        let current = obj.scores.get(holder).copied().unwrap_or(0);
        let next = current
            .checked_add(delta)
            .ok_or_else(|| ScoreboardError("score overflow".to_owned()))?;
        obj.scores.insert(holder.to_owned(), next);
        obj.trigger_enabled.remove(holder);
        Ok(next)
    }

    /// 执行一次已授权的触发器自增（+1）。
    pub fn trigger_inc(&mut self, objective: &str, holder: &str) -> Result<i64, ScoreboardError> {
        self.trigger(objective, holder, 1)
    }

    fn objective_mut(&mut self, name: &str) -> Result<&mut Objective, ScoreboardError> {
        self.objectives
            .get_mut(name)
            .ok_or_else(|| ScoreboardError(format!("unknown objective: {name}")))
    }
}
