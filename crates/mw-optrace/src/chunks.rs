//! 区块流水线诊断记录：每个区块停在哪一步、停了多久、装不上时是什么原因。
//!
//! 复用于客户端、服务端与调试器窗口；世界坐标统一用 `i64`（与 `Coord` 一致），
//! 二进制格式见 [`encode`] / [`decode`]，给 AI 读的 `mw-diag/1` 文本见 [`report`]。

pub use crate::chunks_codec::{decode, encode, MAX_REASON_BYTES, MAX_RECORDS, VERSION};
pub use crate::chunks_text::report;

/// 某一步停留超过这个时长（微秒）视为卡住，在摘要和文本里优先保留。
pub const STALL_THRESHOLD_US: u64 = 2_000_000;

/// 区块从“没请求”到“已显示”的状态枚举（含装不上分支）。
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChunkStage {
    /// 在视距内但尚未发出请求。
    #[default]
    Unrequested = 0,
    /// 已发出请求，等待回应。
    Requested = 1,
    /// 服务端已接收请求，正在队列里等待领走。
    ServerQueued = 2,
    /// 正在读档或生成地形。
    Generating = 3,
    /// 服务端已完成加载，正在编码或发送中。
    Sending = 4,
    /// 客户端已收到区块数据，等待进入世界或下一步。
    Received = 5,
    /// 收到或加载失败，装不上（原因见 [`ChunkRecord::reason`]）。
    Failed = 6,
    /// 已入世界，等待光照计算。
    WaitLight = 7,
    /// 光照就绪，等待网格构建。
    WaitMesh = 8,
    /// 网格已完成，等待上传渲染器。
    WaitUpload = 9,
    /// 已上传并显示在画面上（或已确认全空）。
    Shown = 10,
}

impl ChunkStage {
    /// 全部 11 个状态，按流水线顺序排列。
    pub const ALL: [Self; 11] = [
        Self::Unrequested,
        Self::Requested,
        Self::ServerQueued,
        Self::Generating,
        Self::Sending,
        Self::Received,
        Self::Failed,
        Self::WaitLight,
        Self::WaitMesh,
        Self::WaitUpload,
        Self::Shown,
    ];

    /// 供 `mw-diag/1` 文本使用的稳定英文小写标识。
    pub const fn code(self) -> &'static str {
        match self {
            Self::Unrequested => "unrequested",
            Self::Requested => "requested",
            Self::ServerQueued => "server_queued",
            Self::Generating => "generating",
            Self::Sending => "sending",
            Self::Received => "received",
            Self::Failed => "failed",
            Self::WaitLight => "wait_light",
            Self::WaitMesh => "wait_mesh",
            Self::WaitUpload => "wait_upload",
            Self::Shown => "shown",
        }
    }

    /// 供调试器界面显示的中文短名。
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unrequested => "没请求",
            Self::Requested => "请求了",
            Self::ServerQueued => "服务端排队",
            Self::Generating => "生成或读档",
            Self::Sending => "发送中",
            Self::Received => "收到",
            Self::Failed => "装不上",
            Self::WaitLight => "等光照",
            Self::WaitMesh => "等网格",
            Self::WaitUpload => "等上传",
            Self::Shown => "已显示",
        }
    }

    /// 从整数编号还原；未知值返回 `None`。
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Unrequested),
            1 => Some(Self::Requested),
            2 => Some(Self::ServerQueued),
            3 => Some(Self::Generating),
            4 => Some(Self::Sending),
            5 => Some(Self::Received),
            6 => Some(Self::Failed),
            7 => Some(Self::WaitLight),
            8 => Some(Self::WaitMesh),
            9 => Some(Self::WaitUpload),
            10 => Some(Self::Shown),
            _ => None,
        }
    }

    /// 从 `mw-diag/1` 英文标识还原。
    pub fn from_code(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|st| st.code() == s)
    }

    /// 该状态是否属于已完成显示。
    pub const fn is_done(self) -> bool {
        matches!(self, Self::Shown)
    }

    /// 该状态是否需要重点关注（失败或仍在途）。
    pub const fn is_waiting(self) -> bool {
        !matches!(self, Self::Shown | Self::Unrequested | Self::Failed)
    }

    /// 在 [`ChunkRecord::steps_us`] 中的下标。
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// 单个区块的流水线诊断记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkRecord {
    /// 区块坐标（64 位 `Coord`）。
    pub pos: [i64; 3],
    /// 当前所在状态。
    pub stage: ChunkStage,
    /// 当前状态已停留时长（微秒）。
    pub stuck_us: u64,
    /// 从首次请求/观测到现在经过的总时长（微秒）。
    pub total_us: u64,
    /// 各阶段耗时记录（微秒），下标对应 [`ChunkStage::index`]。
    pub steps_us: [Option<u64>; 11],
    /// 装不上或异常原因；正常为空。
    pub reason: String,
}

impl ChunkRecord {
    /// 造一条基础记录。
    pub fn new(pos: [i64; 3], stage: ChunkStage) -> Self {
        Self {
            pos,
            stage,
            stuck_us: 0,
            total_us: 0,
            steps_us: [None; 11],
            reason: String::new(),
        }
    }

    /// 当前是否卡住超过阈值。
    pub fn is_stalled(&self) -> bool {
        self.stage.is_waiting() && self.stuck_us >= STALL_THRESHOLD_US
    }

    /// 是否需要作为异常记录在截断时优先保留。
    pub fn is_problem(&self) -> bool {
        self.stage == ChunkStage::Failed || self.is_stalled()
    }
}

/// 复用 `traffic.rs` 与 `ChunkFlow` 的区块流量摘要计数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChunkTraffic {
    /// 已请求的新区块数。
    pub asked: u64,
    /// 已收到的区块数。
    pub received: u64,
    /// 服务端报告“读不出”的次数。
    pub unreadable: u64,
    /// 被拒次数。
    pub rejected: u64,
    /// 服务端忙或超时次数。
    pub busy: u64,
    /// 其余失败次数。
    pub failed: u64,
    /// 当前排队待发块数。
    pub queued: u64,
    /// 当前在途块数。
    pub flying: u64,
    /// 当前失败冷却块数。
    pub cooling: u64,
    /// 区块流量累计收到的字节数（来自 `traffic.rs`）。
    pub bytes_received: u64,
    /// 单次区块请求最慢往返（微秒，来自 `traffic.rs`）。
    pub slowest_us: u64,
}

/// 一份可落盘、可传给调试器的区块流水线快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChunkCapture {
    /// 玩家所在中心区块坐标（64 位 `Coord`）。
    pub center: [i64; 3],
    /// 水平采样半径（区块）。
    pub radius_h: u32,
    /// 竖直采样半径（区块）。
    pub radius_v: u32,
    /// 默认展示切片的区块 Y 层。
    pub layer_y: i64,
    /// 快照起点的 Unix 毫秒时间戳。
    pub start_unix_ms: u64,
    /// 快照覆盖时长（微秒）。
    pub span_us: u64,
    /// 对应的收发统计。
    pub traffic: ChunkTraffic,
    /// 已知区块记录；缺席的视距内区块视为 [`ChunkStage::Unrequested`]。
    pub chunks: Vec<ChunkRecord>,
}

impl ChunkCapture {
    /// 查找某一个区块的记录；没有显式记录时按 `Unrequested` 返回。
    pub fn record_at(&self, pos: [i64; 3]) -> ChunkRecord {
        self.chunks
            .iter()
            .find(|c| c.pos == pos)
            .cloned()
            .unwrap_or_else(|| ChunkRecord::new(pos, ChunkStage::Unrequested))
    }

    /// 统计当前快照里每个状态各有多少个区块。
    pub fn stage_counts(&self) -> [usize; 11] {
        let mut counts = [0usize; 11];
        for c in &self.chunks {
            counts[c.stage.index()] += 1;
        }
        counts
    }
}
