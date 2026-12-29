//! `/schedule` 游戏刻确定性延迟队列。

use super::{validate_id, FuncError};
use std::collections::BTreeMap;

/// `/schedule` 调度模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduleMode {
    /// 追加一条延迟任务，不影响同函数的已有计划。
    Append,
    /// 移除同函数的全部待执行计划，再写入新计划。
    Replace,
    /// 仅移除同函数的全部待执行计划，不新增任务。
    Clear,
}

/// 已排队的延迟函数任务。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledTask {
    /// 计划触发的游戏刻。
    pub due_tick: u64,
    /// 同刻确定性 FIFO 序号。
    pub seq: u64,
    /// 目标函数标识。
    pub function_id: String,
}

/// 按游戏刻触发的确定性延迟调度队列（无墙钟、无线程）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TickScheduler {
    current_tick: u64,
    next_seq: u64,
    queue: BTreeMap<(u64, u64), String>,
}

impl TickScheduler {
    /// 构造起始刻为 `0` 的空调度队列。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 读取当前游戏刻。
    #[must_use]
    pub const fn current_tick(&self) -> u64 {
        self.current_tick
    }

    /// 待执行任务总数。
    #[must_use]
    pub fn pending_len(&self) -> usize {
        self.queue.len()
    }

    /// 按 `(due_tick, seq)` 升序导出所有待执行任务快照。
    #[must_use]
    pub fn pending(&self) -> Vec<ScheduledTask> {
        self.queue
            .iter()
            .map(|(&(due_tick, seq), function_id)| ScheduledTask {
                due_tick,
                seq,
                function_id: function_id.clone(),
            })
            .collect()
    }

    /// 安排或清除某个函数的延迟调用；`Clear` 模式返回 `Ok(None)`。
    pub fn schedule(
        &mut self,
        function_id: &str,
        delay_ticks: u64,
        mode: ScheduleMode,
    ) -> Result<Option<ScheduledTask>, FuncError> {
        validate_id(function_id)?;
        if matches!(mode, ScheduleMode::Replace | ScheduleMode::Clear) {
            self.clear(function_id);
        }
        if mode == ScheduleMode::Clear {
            return Ok(None);
        }
        let due_tick = self.current_tick.saturating_add(delay_ticks);
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.queue.insert((due_tick, seq), function_id.to_owned());
        Ok(Some(ScheduledTask {
            due_tick,
            seq,
            function_id: function_id.to_owned(),
        }))
    }

    /// 清除指定函数的全部待执行任务，返回删除数量。
    pub fn clear(&mut self, function_id: &str) -> usize {
        let before = self.queue.len();
        self.queue.retain(|_, id| id != function_id);
        before - self.queue.len()
    }

    /// 推进到 `target_tick` 并按 `(due_tick, seq)` 顺序取出所有到期任务。
    pub fn drain_due(&mut self, target_tick: u64) -> Vec<ScheduledTask> {
        if target_tick > self.current_tick {
            self.current_tick = target_tick;
        }
        let keys: Vec<(u64, u64)> = self
            .queue
            .keys()
            .copied()
            .take_while(|&(due_tick, _)| due_tick <= self.current_tick)
            .collect();
        let mut due = Vec::with_capacity(keys.len());
        for key in keys {
            if let Some(function_id) = self.queue.remove(&key) {
                due.push(ScheduledTask {
                    due_tick: key.0,
                    seq: key.1,
                    function_id,
                });
            }
        }
        due
    }

    /// 推进单个游戏刻并取出本刻到期任务。
    pub fn advance_one_tick(&mut self) -> Vec<ScheduledTask> {
        let next = self.current_tick.saturating_add(1);
        self.drain_due(next)
    }
}
