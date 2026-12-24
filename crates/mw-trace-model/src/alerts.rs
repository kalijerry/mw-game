//! 常见异常自动报警：纯计算规则、集中阈值与 `mw-diag/1` 文本输出。
//!
//! 不读时钟、不碰文件和界面，调试器窗口、游戏内一行提示与自动化工具共用。

mod input;
mod rules;
mod rules_net;
mod text;
mod thresholds;

pub use input::{Alert, AlertInput, FrameSample, QueueSample};
pub use text::{append_to_report, render_report};
pub use thresholds::{Thresholds, DEFAULT_THRESHOLDS};

/// 报警规则编号，稳定小写英文标识，与 `mw-diag/1` 的 `code=` 一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlertCode {
    /// 服务端拒绝操作比例过高。
    HighRejectRate,
    /// 短期内被服务端拉回次数过多。
    FrequentRollback,
    /// 区块加载或处理超过阈值仍未完成（或已失败）。
    ChunkTimeout,
    /// 帧耗时 `p99` 超过阈值。
    FrameDrop,
    /// 命令排队耗时明显偏长或持续增长。
    QueueBuildup,
    /// 往返时间相对基线明显突增。
    RttSpike,
    /// 两端操作判定、位置或逐刻状态出现分歧。
    StateMismatch,
}

impl AlertCode {
    /// 全部 7 条规则，按展示顺序排列。
    pub const ALL: [Self; 7] = [
        Self::StateMismatch,
        Self::ChunkTimeout,
        Self::HighRejectRate,
        Self::FrequentRollback,
        Self::RttSpike,
        Self::QueueBuildup,
        Self::FrameDrop,
    ];

    /// 稳定小写英文标识。
    pub const fn code(self) -> &'static str {
        match self {
            Self::HighRejectRate => "high_reject_rate",
            Self::FrequentRollback => "frequent_rollback",
            Self::ChunkTimeout => "chunk_timeout",
            Self::FrameDrop => "frame_drop",
            Self::QueueBuildup => "queue_buildup",
            Self::RttSpike => "rtt_spike",
            Self::StateMismatch => "state_mismatch",
        }
    }

    /// 中文短标题。
    pub const fn label(self) -> &'static str {
        match self {
            Self::HighRejectRate => "拒绝率高",
            Self::FrequentRollback => "拉回频繁",
            Self::ChunkTimeout => "区块超时不出",
            Self::FrameDrop => "掉帧",
            Self::QueueBuildup => "命令排队越积越长",
            Self::RttSpike => "往返时间突增",
            Self::StateMismatch => "两端状态不一致",
        }
    }

    /// 从 `mw-diag/1` 的 `code=` 字符串还原。
    pub fn from_code(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.code() == s)
    }
}

/// 报警严重程度，数值越大越紧急。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// 需要留意或已出现轻微异常。
    Warn = 1,
    /// 明显影响体验或正在持续恶化。
    High = 2,
    /// 严重异常，需优先排查。
    Critical = 3,
}

impl Severity {
    /// 稳定小写英文标识。
    pub const fn code(self) -> &'static str {
        match self {
            Self::Warn => "warn",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }

    /// 中文短名。
    pub const fn label(self) -> &'static str {
        match self {
            Self::Warn => "预警",
            Self::High => "严重",
            Self::Critical => "危急",
        }
    }

    /// 从 `mw-diag/1` 的 `severity=` 字符串还原。
    pub fn from_code(s: &str) -> Option<Self> {
        match s {
            "warn" => Some(Self::Warn),
            "high" => Some(Self::High),
            "critical" => Some(Self::Critical),
            _ => None,
        }
    }
}

/// 报警指向的具体记录，供调试器一键跳转。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AlertTarget {
    /// 跳转到联机操作列表的某一次操作。
    Op {
        /// 客户端预测号（`OpSummary::trace`）。
        trace: u64,
        /// 对应事件稳定编号（`ev=`），无则为 `0`。
        ev: u64,
    },
    /// 跳转到区块流水线平面图的某个区块（64 位 `Coord`）。
    Chunk {
        /// 区块坐标。
        pos: [i64; 3],
    },
    /// 跳转到时间线里的某一帧。
    Frame {
        /// 帧号（`FrameSpan::number`）。
        number: u64,
    },
    /// 跳转到逐刻状态比对的第一处差异。
    State {
        /// 首次分歧时刻，毫秒。
        at_ms: u64,
        /// 首次分歧的系统名。
        system: String,
    },
}

impl AlertTarget {
    /// `mw-diag/1` 中的 `see=` 文本链接。
    pub fn link(&self) -> String {
        match self {
            Self::Op { ev, trace } if *ev != 0 => format!("ev:{ev}:pred:{trace}"),
            Self::Op { trace, .. } => format!("pred:{trace}"),
            Self::Chunk { pos } => format!("chunk:({},{},{})", pos[0], pos[1], pos[2]),
            Self::Frame { number } => format!("frame:{number}"),
            Self::State { at_ms, system } => format!("state:{at_ms}ms:{system}"),
        }
    }
}

/// 用给定阈值运行全部 7 条规则，按严重程度从高到低返回触发的报警。
pub fn evaluate(input: &AlertInput, thresholds: &Thresholds) -> Vec<Alert> {
    let mut out = Vec::new();
    if let Some(a) = rules_net::state_mismatch(input, thresholds) {
        out.push(a);
    }
    if let Some(a) = rules::chunk_timeout(input, thresholds) {
        out.push(a);
    }
    if let Some(a) = rules::high_reject_rate(input, thresholds) {
        out.push(a);
    }
    if let Some(a) = rules::frequent_rollback(input, thresholds) {
        out.push(a);
    }
    if let Some(a) = rules_net::rtt_spike(input, thresholds) {
        out.push(a);
    }
    if let Some(a) = rules_net::queue_buildup(input, thresholds) {
        out.push(a);
    }
    if let Some(a) = rules::frame_drop(input, thresholds) {
        out.push(a);
    }
    out.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.code.cmp(&b.code))
    });
    out
}

/// 压成一行摘要文本，无报警时返回 `None`。
pub fn format_one_line(alerts: &[Alert]) -> Option<String> {
    let top = alerts.first()?;
    if alerts.len() == 1 {
        Some(format!("{}：{}", top.code.label(), top.detail))
    } else {
        Some(format!(
            "{}：{}（另有 {} 项）",
            top.code.label(),
            top.detail,
            alerts.len() - 1
        ))
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_sim;
