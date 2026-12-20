//! `MWA2` 的请求与回复结构。字节编码见 `codec.rs`（编码）与 `decode.rs`（解码）。

use crate::sync::{PartEvent, PartTracked};
use mw_world::ChunkPos;

/// 请求标记。
pub const REQUEST: &[u8; 4] = b"MWA2";
/// 协议层单次请求区块数的硬上限；服务端可以配置更小的值。
pub const MAX_REQUEST_CHUNKS: usize = 256;
/// 单次回复总字节上限，与 `MWA1` 一致。
pub const MAX_REPLY_BYTES: usize = crate::sync::MAX_REPLY_BYTES;
/// 一页快照没有后续页时的偏移。
pub const NO_NEXT: u32 = u32::MAX;

/// 请求里一个区块的状态。全零表示“没有任何同步状态，请给我完整快照”。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    /// 区块。
    pub chunk: ChunkPos,
    /// 客户端持有的订阅代次，首次为 0。
    pub sub_epoch: u64,
    /// 客户端持有的区块流代次。
    pub stream_epoch: u64,
    /// 客户端已同步到的区块修订号。
    pub rev: u64,
    /// 正在接收的快照句柄，没有则为 0。
    pub snapshot: u64,
    /// 快照下一页的偏移。
    pub offset: u32,
}

impl Item {
    /// 没有任何同步状态的请求项。
    pub fn new(chunk: ChunkPos) -> Self {
        Self {
            chunk,
            sub_epoch: 0,
            stream_epoch: 0,
            rev: 0,
            snapshot: 0,
            offset: 0,
        }
    }
}

/// 区块的处理状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// 本次已处理完，有负载。
    Complete,
    /// 处理了一部分（帧被截断或快照还有后续页），客户端应继续请求。
    Partial,
    /// 本次预算内没有处理到，下次再请求。
    Deferred,
    /// 未授权、已撤销、代次过期，或区块不存在；不作区分。
    NoAccess,
}

/// 一页快照里的实体。
pub type SnapEntity = (u64, PartTracked);

/// 区块回复的负载。
#[derive(Clone, Debug, PartialEq)]
pub enum Payload {
    /// 客户端已追平。
    Current {
        /// 订阅代次。
        sub_epoch: u64,
        /// 流代次。
        stream_epoch: u64,
        /// 修订号。
        rev: u64,
    },
    /// 增量帧，每帧一个区块修订号，必须连续。
    Frames {
        /// 订阅代次。
        sub_epoch: u64,
        /// 流代次。
        stream_epoch: u64,
        /// 帧：（修订号，事件）。
        frames: Vec<(u64, Vec<PartEvent>)>,
    },
    /// 一页固定版本快照。
    Snapshot {
        /// 订阅代次。
        sub_epoch: u64,
        /// 快照版本的流代次。
        stream_epoch: u64,
        /// 快照版本的修订号。
        rev: u64,
        /// 快照句柄，续页时带回。
        snapshot: u64,
        /// 本页第一个实体的偏移。
        offset: u32,
        /// 下一页偏移，[`NO_NEXT`] 表示最后一页。
        next: u32,
        /// 本页实体。
        entities: Vec<SnapEntity>,
    },
    /// 快照已过期或失效，丢弃暂存重新开始。
    Restart,
}

/// 一个区块的回复。
#[derive(Clone, Debug, PartialEq)]
pub struct ChunkReply {
    /// 区块。
    pub chunk: ChunkPos,
    /// 状态。
    pub status: Status,
    /// 负载；`Deferred` 与 `NoAccess` 没有。
    pub payload: Option<Payload>,
}
