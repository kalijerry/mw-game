//! 供电迟滞启停控制器与基地瓶颈总览的编解码类型定义。

use super::{decode_overview, encode_overview};
use crate::bottleneck::BottleneckBoard;
use crate::hysteresis::{HysteresisController, HysteresisError};

/// 二进制编解码错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecError {
    /// 魔数与 [`super::SNAPSHOT_MAGIC`] 不符。
    BadMagic,
    /// 不支持的快照格式版本号。
    UnsupportedVersion(u8),
    /// 输入字节长度不足，数据被截断。
    Truncated,
    /// FNV-1a 64 位校验值不匹配。
    ChecksumMismatch,
    /// 解析完成后仍存在多余的尾部字节。
    TrailingBytes,
    /// 布尔字段出现除 `0` 与 `1` 外的非法值。
    InvalidBool(u8),
    /// 瓶颈类型字节无法映射到已知分类。
    InvalidKind(u8),
    /// 迟滞控制器参数非法。
    InvalidHysteresis(HysteresisError),
    /// 控制器列表中存在重复的设备编号。
    DuplicateDeviceId(u64),
    /// 条目数超过 [`super::MAX_ENTRIES`]。
    TooManyEntries(usize),
}

/// 绑定设备编号的迟滞启停控制器状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HysteresisRecord {
    /// 设备稳定编号。
    pub device_id: u64,
    /// 该设备绑定的迟滞启停控制器状态。
    pub controller: HysteresisController,
}

/// 可持久化的供电迟滞控制与基地瓶颈总览快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PowerOverviewSnapshot {
    /// 各设备的迟滞启停控制器记录列表。
    pub controllers: Vec<HysteresisRecord>,
    /// 基地瓶颈总览表。
    pub bottlenecks: BottleneckBoard,
}

impl PowerOverviewSnapshot {
    /// 创建空的供电总览快照。
    pub fn new() -> Self {
        Self::default()
    }

    /// 将当前快照编码为小端字节序列。
    pub fn encode(&self) -> Result<Vec<u8>, CodecError> {
        encode_overview(self)
    }

    /// 从小端字节序列解码并校验快照。
    pub fn decode(bytes: &[u8]) -> Result<Self, CodecError> {
        decode_overview(bytes)
    }
}
