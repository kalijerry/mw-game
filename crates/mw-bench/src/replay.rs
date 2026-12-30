//! 确定性回放驱动协议、推进策略与存档恢复一致性校验。

use crate::{Checkpoint, CommandLog, LogEntry, LogError, Observation};
use std::collections::BTreeSet;
/// 可被命令日志驱动回放并支持存档恢复的无图形模拟目标。
pub trait Replayable {
    /// 在当前游戏时刻应用单条命令记录。
    fn apply(&mut self, e: &LogEntry) -> Result<(), String>;
    /// 将模拟时间推进到指定毫秒时刻。
    fn advance_to(&mut self, at_ms: u64) -> Result<(), String>;
    /// 采集当前时刻的状态观察值。
    fn observe(&self) -> Observation;
    /// 将当前模拟状态序列化为字节数组。
    fn save(&self) -> Vec<u8>;
    /// 从存档字节数组恢复模拟状态。
    fn load(&mut self, bytes: &[u8]) -> Result<(), String>;
}
/// 回放在相邻事件时刻之间的时间推进方式。
#[derive(Clone, Copy, Debug, Default)]
pub enum Stepping {
    /// 直接推进到下一个命令、探针或存读档时刻。
    #[default]
    Direct,
    /// 在推进过程中额外按固定毫秒网格间隔分步前进，参数须大于 0。
    Every(u64),
}
/// 单次回放运行的推进策略与可选存读档校验参数。
#[derive(Clone, Copy, Debug, Default)]
pub struct ReplayOpts {
    /// 时间推进方式。
    pub step: Stepping,
    /// 若指定毫秒时刻，则在该时刻执行一次存档再读档并比对前后观察值。
    pub save_load_at: Option<u64>,
}
/// 回放校验或推进过程中返回的错误。
#[derive(Debug, PartialEq, Eq)]
pub enum ReplayError {
    /// 步进间隔为 0。
    InvalidStep,
    /// 命令日志未通过校验。
    Log(LogError),
    /// 目标对象在指定时刻推进、执行命令或存读档时返回错误。
    Target {
        /// 发生错误的模拟时间戳（单位：毫秒）。
        at_ms: u64,
        /// 目标返回的错误信息。
        message: String,
    },
    /// 目标观察时间戳与预期回放时刻不一致（或回放时刻早于当前时刻）。
    TimeMismatch {
        /// 预期的目标时间戳（单位：毫秒）。
        want: u64,
        /// 实际观察到的时间戳（单位：毫秒）。
        got: u64,
    },
    /// 在指定时刻执行存读档后观察结果发生变化。
    RestoreChanged(u64),
}

/// 按给定选项对目标执行命令日志回放，并在所有 `probes` 时刻返回检查点快照。
pub fn replay(
    t: &mut dyn Replayable,
    log: &CommandLog,
    probes: &[u64],
    o: &ReplayOpts,
) -> Result<Vec<Checkpoint>, ReplayError> {
    if matches!(o.step, Stepping::Every(0)) {
        return Err(ReplayError::InvalidStep);
    }
    log.validate().map_err(ReplayError::Log)?;
    let probes: BTreeSet<u64> = probes.iter().copied().collect();
    let times: BTreeSet<_> = probes
        .iter()
        .copied()
        .chain(log.entries.iter().map(|e| e.at_ms))
        .chain(o.save_load_at)
        .collect();
    let mut cmds = log.entries.iter().peekable();
    let mut now = t.observe().at_ms;
    let mut out = Vec::new();
    for at in times {
        let err = |message| ReplayError::Target { at_ms: at, message };
        if at < now {
            return Err(ReplayError::TimeMismatch { want: at, got: now });
        }
        if let Stepping::Every(n) = o.step {
            // Preserve the step grid across off-grid commands and probes.
            while let Some(mid) = now.checked_add(n - now % n).filter(|&next| next < at) {
                t.advance_to(mid).map_err(|message| ReplayError::Target {
                    at_ms: mid,
                    message,
                })?;
                now = mid;
            }
        }
        t.advance_to(at).map_err(err)?;
        now = at;
        while let Some(e) = cmds.next_if(|e| e.at_ms == at) {
            t.apply(e).map_err(err)?
        }
        if o.save_load_at == Some(at) {
            let before = t.observe();
            let bytes = t.save();
            t.load(&bytes).map_err(err)?;
            if before != t.observe() {
                return Err(ReplayError::RestoreChanged(at));
            }
        }
        if probes.contains(&at) {
            let snapshot = t.observe();
            if snapshot.at_ms != at {
                return Err(ReplayError::TimeMismatch {
                    want: at,
                    got: snapshot.at_ms,
                });
            }
            out.push(snapshot.into());
        }
    }
    Ok(out)
}
