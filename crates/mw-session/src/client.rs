//! 客户端发件箱与世界视图版本状态机。
use crate::{digest, Digest, OpId, SessionError};
use std::collections::BTreeMap;

/// 客户端待确认操作发件箱，负责分配递增操作号并暂存未完成请求。
#[derive(Default)]
pub struct Outbox {
    last: u64,
    pending: BTreeMap<OpId, (Digest, Vec<u8>)>,
    paused: bool,
}
impl Outbox {
    /// 创建空的发件箱。
    pub fn new() -> Self {
        Self::default()
    }
    /// 新操作的编号必须高于服务端已见上界，保留原在途号和载荷。
    pub fn advance_past(&mut self, seen: OpId) {
        self.last = self.last.max(seen.0);
    }
    /// 分配新操作号、计算摘要并暂存载荷；已暂停返回 `Paused`，编号耗尽返回 `Exhausted`。
    pub fn submit(&mut self, payload: Vec<u8>) -> Result<(OpId, Digest), SessionError> {
        if self.paused {
            return Err(SessionError::Paused);
        }
        self.last = self.last.checked_add(1).ok_or(SessionError::Exhausted)?;
        let op = OpId(self.last);
        let d = digest(&payload);
        self.pending.insert(op, (d, payload));
        Ok((op, d))
    }
    /// 收到操作结果后，从待确认集合移除该操作。
    pub fn on_result(&mut self, op: OpId) {
        self.pending.remove(&op);
    }
    /// 暂停提交新操作。
    pub fn pause(&mut self) {
        self.paused = true
    }
    /// 解除暂停，并按操作号升序返回所有待重发条目的副本。
    pub fn resume(&mut self) -> Vec<(OpId, Digest, Vec<u8>)> {
        self.paused = false;
        self.pending
            .iter()
            .map(|(&op, (d, b))| (op, *d, b.clone()))
            .collect()
    }
    /// 返回可安全确认的操作号上界（有在途项时为最小在途号减 1，否则为最后已分配号）。
    pub fn ack_upto(&self) -> OpId {
        self.pending
            .first_key_value()
            .map_or(OpId(self.last), |(op, _)| OpId(op.0 - 1))
    }
}

/// 客户端接收快照或增量后的处理动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewAction {
    /// 可直接应用到当前世界视图。
    Apply,
    /// 与当前视图版本重复或已被覆盖，应忽略。
    Duplicate,
    /// 快照版本落后于当前视图，应忽略。
    Stale,
    /// 增量起点与当前视图版本不连续，需另行补齐。
    Gap,
}
/// 客户端已应用的世界视图版本号跟踪器。
#[derive(Default, Debug)]
pub struct WorldView {
    /// 当前已应用的世界视图版本号。
    pub applied: u64,
}
impl WorldView {
    /// 处理快照版本：落后返回 `Stale`，相同返回 `Duplicate`，更新时推进并返回 `Apply`。
    pub fn on_snapshot(&mut self, version: u64) -> ViewAction {
        if version < self.applied {
            return ViewAction::Stale;
        }
        if version == self.applied {
            return ViewAction::Duplicate;
        }
        self.applied = version;
        ViewAction::Apply
    }
    /// 处理增量区间：`to <= applied` 返回 `Duplicate`，`from != applied` 返回 `Gap`，否则推进至 `to` 并返回 `Apply`。
    pub fn on_delta(&mut self, from: u64, to: u64) -> ViewAction {
        if to <= self.applied {
            return ViewAction::Duplicate;
        }
        // A partly overlapping update cannot be applied to a different base.
        if from != self.applied {
            return ViewAction::Gap;
        }
        self.applied = to;
        ViewAction::Apply
    }
}
