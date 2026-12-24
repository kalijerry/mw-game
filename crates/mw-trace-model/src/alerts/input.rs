//! 自动报警的纯数据输入与输出结果类型。

use super::{AlertCode, AlertTarget, Severity};
use crate::states::Report as StateReport;
use crate::Timeline;
use mw_optrace::chunks::ChunkCapture;
use mw_optrace::{summarize, Capture as OpCapture, Event, OpSummary, Outcome, ServerOp};
use std::collections::BTreeMap;

/// 一帧的耗时样本（毫秒）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameSample {
    /// 帧号。
    pub number: u64,
    /// 除去主动等待后的有效工作耗时，毫秒。
    pub busy_ms: f64,
}

/// 命令队列深度的单次取样。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueueSample {
    /// 时刻，微秒。
    pub at_us: u64,
    /// 当时待发送或待处理的命令数。
    pub depth: u64,
}

/// 一条已触发的报警。
#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    /// 规则编号。
    pub code: AlertCode,
    /// 严重程度。
    pub severity: Severity,
    /// 触发时的实测数值。
    pub value: f64,
    /// 对应的阈值。
    pub threshold: f64,
    /// 数值单位（如 `%`、`ms`、`次`、`条`、`格`、`系统`）。
    pub unit: &'static str,
    /// 给人和一行提示看的触发详情。
    pub detail: String,
    /// 可能的根因说明。
    pub cause: String,
    /// 跳转目标。
    pub target: AlertTarget,
}

impl Alert {
    /// 稳定 `see=` 链接文本。
    pub fn see(&self) -> String {
        self.target.link()
    }
}

/// 报警规则的纯数据输入，各项均可按需提供。
#[derive(Clone, Debug, Default)]
pub struct AlertInput {
    /// 联机操作归并记录。
    pub ops: Vec<OpSummary>,
    /// 服务端操作记录（与 `ops` 按 `op` 号对应）。
    pub server: Vec<ServerOp>,
    /// `trace` 到代表事件编号 `ev` 的映射（用于 `see=ev:…` 跳转）。
    pub op_events: BTreeMap<u64, u64>,
    /// 区块流水线快照。
    pub chunks: Option<ChunkCapture>,
    /// 帧耗时样本。
    pub frames: Vec<FrameSample>,
    /// 可选的命令队列深度采样序列。
    pub queue_depths: Vec<QueueSample>,
    /// 逐刻状态比对报告。
    pub states: Option<StateReport>,
}

impl AlertInput {
    /// 从联机操作录制填入 `ops`、`server` 与 `ev=` 映射。
    pub fn with_op_capture(mut self, capture: &OpCapture) -> Self {
        self.ops = summarize(&capture.events);
        self.server = capture.server.clone();
        self.op_events = event_index(&capture.events);
        self
    }

    /// 填入区块流水线快照。
    pub fn with_chunks(mut self, capture: ChunkCapture) -> Self {
        self.chunks = Some(capture);
        self
    }

    /// 从时间线录制填入帧耗时样本（扣除限帧与失焦等待）。
    pub fn with_timeline(mut self, timeline: &Timeline) -> Self {
        self.frames = timeline
            .frames
            .iter()
            .map(|f| FrameSample {
                number: f.number,
                busy_ms: f.busy_ms(),
            })
            .collect();
        self
    }

    /// 直接填入帧耗时样本。
    pub fn with_frames(mut self, frames: Vec<FrameSample>) -> Self {
        self.frames = frames;
        self
    }

    /// 填入队列深度采样序列。
    pub fn with_queue_depths(mut self, depths: Vec<QueueSample>) -> Self {
        self.queue_depths = depths;
        self
    }

    /// 填入逐刻状态比对报告。
    pub fn with_states(mut self, report: StateReport) -> Self {
        self.states = Some(report);
        self
    }

    pub(crate) fn ev_of(&self, trace: u64) -> u64 {
        self.op_events.get(&trace).copied().unwrap_or(0)
    }
}

fn event_index(events: &[Event]) -> BTreeMap<u64, u64> {
    let mut map = BTreeMap::new();
    for e in events {
        let entry = map.entry(e.trace).or_insert(e.ev);
        if e.outcome != Outcome::None && e.ev != 0 {
            *entry = e.ev;
        }
    }
    map
}
