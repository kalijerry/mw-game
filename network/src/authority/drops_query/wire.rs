//! `MWD2` 轻量掉落物同步通道的线协议类型与编解码入口。
//!
//! 请求 `DropAsk` 固定为 53 字节：
//! `[b"MWD2" (4B)][ticket: 32B][last_rev: u64 LE][last_event_seq: u64 LE][want_full: u8]`。
//! 响应 `DropFrame` 上限 `MAX_DROP_FRAME`（128 KiB），`upserts` 上限 `MAX_DROPS`（512），
//! 无变化时仅输出精简头部（约 16..24 字节）。

use super::wire_codec::{decode_frame, encode_frame};
use anyhow::Result;
use mw_coord::Coord;
use tokio::io::{AsyncRead, AsyncReadExt};

/// `MWD2` 请求 4 字节标记。
pub(crate) const DROPS_REQUEST: &[u8; 4] = b"MWD2";
/// 单帧编码字节上限（128 KiB）。
pub const MAX_DROP_FRAME: usize = 128 * 1024;
/// 单帧最多下发的掉落物堆数。
pub const MAX_DROPS: usize = 512;
/// 服务端保留的短生命周期收集/合并事件上限。
pub const MAX_DROP_EVENTS: usize = 256;
/// 短生命周期事件保留的游戏时间窗口（毫秒）。
pub const DROP_EVENT_WINDOW_MS: u64 = 2_000;
/// 单帧最多携带的移除 ID 数量。
pub const MAX_DROP_REMOVED: usize = 2_048;

/// 线协议高位：携带附着空间引用（`space_id`、`frame`、`local_pos_mm`）。
pub const DROP_FLAG_HAS_SPACE: u8 = 0x20;
/// 线协议高位：携带撞击速率 `impact_mm_s: u16`。
pub const DROP_FLAG_HAS_IMPACT: u8 = 0x40;
/// 保留位（bit 7）必须恒为 0。
pub(super) const DROP_FLAG_RESERVED: u8 = 0x80;
/// 已知线协议标志位掩码（低 5 位为模拟运动标志，bit 5..6 为条件载荷位）。
pub(super) const DROP_FLAG_KNOWN: u8 = 0x7F;

/// `DropAsk` 在票据之后的定长负载字节数：`last_rev(8) + last_event_seq(8) + want_full(1)`。
pub(super) const ASK_BODY_LEN: usize = 17;
/// `DropAsk` 完整请求字节数：`tag(4) + ticket(32) + body(17) = 53`。
pub const DROP_ASK_LEN: usize = 4 + 32 + ASK_BODY_LEN;

/// 单次 `MWD2` 同步请求参数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DropAsk {
    /// 客户端已知的掉落物同步修订号（`0` 表示尚无基线）。
    pub last_rev: u64,
    /// 客户端已知的最新瞬态事件序号。
    pub last_event_seq: u64,
    /// 是否要求服务端返回当前可见全集（含休眠掉落物）。
    pub want_full: bool,
}

impl DropAsk {
    /// 编码完整请求帧（含 4 字节 `MWD2` 标记与 32 字节票据）。
    pub(crate) fn encode(&self, ticket: &[u8; 32]) -> [u8; DROP_ASK_LEN] {
        let mut out = [0u8; DROP_ASK_LEN];
        out[..4].copy_from_slice(DROPS_REQUEST);
        out[4..36].copy_from_slice(ticket);
        out[36..44].copy_from_slice(&self.last_rev.to_le_bytes());
        out[44..52].copy_from_slice(&self.last_event_seq.to_le_bytes());
        out[52] = u8::from(self.want_full);
        out
    }

    /// 从票据之后的 17 字节解码请求参数，拒绝非 `0/1` 的 `want_full`。
    pub(crate) fn decode_body(raw: &[u8; ASK_BODY_LEN]) -> Result<Self> {
        let want_full = match raw[16] {
            0 => false,
            1 => true,
            _ => anyhow::bail!("invalid drop ask want_full flag"),
        };
        Ok(Self {
            last_rev: u64::from_le_bytes(raw[0..8].try_into()?),
            last_event_seq: u64::from_le_bytes(raw[8..16].try_into()?),
            want_full,
        })
    }

    /// 从异步流读取票据之后的 17 字节请求参数。
    pub(super) async fn read_body(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let mut raw = [0u8; ASK_BODY_LEN];
        reader.read_exact(&mut raw).await?;
        Self::decode_body(&raw)
    }
}

/// 附着空间掉落物的空间归属与局部毫米坐标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropSpaceRef {
    /// 附着空间编号。
    pub space_id: u32,
    /// 参考系标识（例如 `"space:1"`）。
    pub frame: String,
    /// 空间局部毫米坐标（64 位 `Coord`）。
    pub local_pos_mm: [Coord; 3],
}

/// 单堆掉落物的同步条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropFeedEntry {
    /// 掉落物稳定编号。
    pub id: u64,
    /// 本帧去重物品表 `DropFrame::items` 内的索引。
    pub item_slot: u32,
    /// 堆叠数量。
    pub count: u32,
    /// 外层世界毫米坐标（64 位 `Coord`）。
    pub pos_mm: [Coord; 3],
    /// 速度（毫米每秒）。
    pub vel_mm_s: [i32; 3],
    /// 已存在时长（毫秒）。
    pub age_ms: u32,
    /// 低 5 位为模拟运动标志，bit 5..6 为 `DROP_FLAG_HAS_*`，bit 7 恒为 0。
    pub flags: u8,
    /// 当 `DROP_FLAG_HAS_IMPACT` 置位时的撞击法向速率（毫米每秒）。
    pub impact_mm_s: Option<u16>,
    /// 当 `DROP_FLAG_HAS_SPACE` 置位时的附着空间引用。
    pub space: Option<DropSpaceRef>,
}

/// 短生命周期掉落物收集或合并事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropFeedEvent {
    /// 掉落物被玩家拾取。
    Collected {
        /// 单调递增事件序号。
        seq: u64,
        /// 被拾取的掉落物编号。
        drop_id: u64,
        /// 拾取者玩家编号（`PlayerId.0`）。
        collector_id: u64,
        /// 拾取前的外层世界毫米坐标。
        from_pos_mm: [Coord; 3],
        /// 可选附着空间编号。
        space_id: Option<u32>,
        /// 本帧去重物品表 `DropFrame::items` 内的索引。
        item_slot: u32,
        /// 实际拾取数量。
        count: u32,
    },
    /// 两堆同种掉落物发生合并。
    Merged {
        /// 单调递增事件序号。
        seq: u64,
        /// 保留下来的目标堆编号。
        survivor_id: u64,
        /// 被吸收的来源堆编号。
        absorbed_id: u64,
        /// 合并发生时的外层世界毫米坐标。
        pos_mm: [Coord; 3],
        /// 可选附着空间编号。
        space_id: Option<u32>,
    },
}

/// 单次 `MWD2` 同步响应帧。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DropFrame {
    /// 已鉴权的观看者玩家编号（`PlayerId.0`）。
    pub viewer_id: u64,
    /// 当前维度标识。
    pub dim: String,
    /// 当前游戏时间（毫秒）。
    pub now_ms: u64,
    /// 服务端当前掉落物同步修订号。
    pub rev: u64,
    /// 服务端当前最新瞬态事件序号。
    pub event_seq: u64,
    /// 是否为全量基线帧。
    pub full: bool,
    /// 当前维度是否存在未休眠掉落物。
    pub active_moving: bool,
    /// 是否无任何可见增量与事件。
    pub unchanged: bool,
    /// 本帧去重物品键表。
    pub items: Vec<String>,
    /// 新增或更新的掉落物条目。
    pub upserts: Vec<DropFeedEntry>,
    /// 增量模式下自 `last_rev` 起消失的掉落物编号。
    pub removed: Vec<u64>,
    /// `seq > last_event_seq` 的近期收集与合并事件。
    pub events: Vec<DropFeedEvent>,
}

impl DropFrame {
    /// 编码为紧凑线协议字节，并校验标志位、索引与 `MAX_DROP_FRAME` 上限。
    pub fn encode(&self) -> Result<Vec<u8>> {
        encode_frame(self)
    }

    /// 从线协议字节解码并严格校验长度、标志位、索引与尾部空余。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        decode_frame(bytes)
    }

    /// 从异步流完整读取并解码一帧 `DropFrame`。
    pub(crate) async fn read_from(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let mut bytes = Vec::new();
        reader
            .take(MAX_DROP_FRAME as u64 + 1)
            .read_to_end(&mut bytes)
            .await?;
        Self::decode(&bytes)
    }
}
