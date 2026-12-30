//! 供电迟滞启停控制器与基地瓶颈总览的确定性二进制编解码。
//!
//! 采用小端序固定布局与 FNV-1a 64 位校验尾，零外部依赖、无世界依赖。
//! 所有世界坐标均按 64 位 [`Coord`] 读写，避免 32 位截断。

use std::collections::BTreeSet;

use crate::bottleneck::{BottleneckBoard, BottleneckEntry, BottleneckKind, Coord, WorldPos};
use crate::hysteresis::{HysteresisController, HysteresisError};

/// 快照魔数（4 字节）。
pub const SNAPSHOT_MAGIC: [u8; 4] = *b"MWPH";

/// 当前快照格式版本。
pub const SNAPSHOT_VERSION: u8 = 1;

/// 单个迟滞控制器记录的字节长度。
pub const HYSTERESIS_RECORD_BYTES: usize = 17;

/// 单类列表允许的最大条目数，防止异常长度前缀耗尽内存。
pub const MAX_ENTRIES: usize = 65_536;

const HEADER_BYTES: usize = 13;
const CHECKSUM_BYTES: usize = 8;
const CONTROLLER_ENTRY_BYTES: usize = 8 + HYSTERESIS_RECORD_BYTES;
const BOTTLENECK_ENTRY_BYTES: usize = 43;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

/// 二进制编解码错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecError {
    BadMagic,
    UnsupportedVersion(u8),
    Truncated,
    ChecksumMismatch,
    TrailingBytes,
    InvalidBool(u8),
    InvalidKind(u8),
    InvalidHysteresis(HysteresisError),
    DuplicateDeviceId(u64),
    TooManyEntries(usize),
}

/// 绑定设备编号的迟滞启停控制器状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HysteresisRecord {
    pub device_id: u64,
    pub controller: HysteresisController,
}

/// 可持久化的供电迟滞控制与基地瓶颈总览快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PowerOverviewSnapshot {
    pub controllers: Vec<HysteresisRecord>,
    pub bottlenecks: BottleneckBoard,
}

impl PowerOverviewSnapshot {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn encode(&self) -> Result<Vec<u8>, CodecError> {
        encode_overview(self)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, CodecError> {
        decode_overview(bytes)
    }
}

/// 计算字节切片的 64 位 FNV-1a 校验值。
pub fn checksum_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// 编码单个迟滞控制器状态为固定 17 字节。
pub fn encode_hysteresis(ctrl: &HysteresisController) -> [u8; HYSTERESIS_RECORD_BYTES] {
    let mut out = [0u8; HYSTERESIS_RECORD_BYTES];
    out[0..8].copy_from_slice(&ctrl.low().to_le_bytes());
    out[8..16].copy_from_slice(&ctrl.high().to_le_bytes());
    out[16] = u8::from(ctrl.is_running());
    out
}

/// 解码固定 17 字节的迟滞控制器状态。
pub fn decode_hysteresis(bytes: &[u8]) -> Result<HysteresisController, CodecError> {
    if bytes.len() < HYSTERESIS_RECORD_BYTES {
        return Err(CodecError::Truncated);
    }
    if bytes.len() > HYSTERESIS_RECORD_BYTES {
        return Err(CodecError::TrailingBytes);
    }
    read_hysteresis(&mut Reader::new(bytes))
}

/// 将供电迟滞控制与瓶颈总览快照编码为小端字节序列（按 `device_id` 规范化排序）。
pub fn encode_overview(snapshot: &PowerOverviewSnapshot) -> Result<Vec<u8>, CodecError> {
    let mut controllers = snapshot.controllers.clone();
    controllers.sort_by_key(|rec| rec.device_id);
    if controllers.len() > MAX_ENTRIES {
        return Err(CodecError::TooManyEntries(controllers.len()));
    }
    for pair in controllers.windows(2) {
        if pair[0].device_id == pair[1].device_id {
            return Err(CodecError::DuplicateDeviceId(pair[0].device_id));
        }
    }

    let entries = snapshot.bottlenecks.entries();
    if entries.len() > MAX_ENTRIES {
        return Err(CodecError::TooManyEntries(entries.len()));
    }

    let total = HEADER_BYTES
        + controllers.len() * CONTROLLER_ENTRY_BYTES
        + entries.len() * BOTTLENECK_ENTRY_BYTES
        + CHECKSUM_BYTES;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&SNAPSHOT_MAGIC);
    out.push(SNAPSHOT_VERSION);
    out.extend_from_slice(&(controllers.len() as u32).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());

    for rec in &controllers {
        out.extend_from_slice(&rec.device_id.to_le_bytes());
        out.extend_from_slice(&encode_hysteresis(&rec.controller));
    }
    for entry in entries {
        out.extend_from_slice(&entry.device_id.to_le_bytes());
        out.push(kind_to_byte(entry.kind));
        for axis in entry.pos {
            out.extend_from_slice(&axis.to_le_bytes());
        }
        out.extend_from_slice(&entry.detail_code.to_le_bytes());
        out.extend_from_slice(&entry.since_ms.to_le_bytes());
    }

    let sum = checksum_fnv1a64(&out);
    out.extend_from_slice(&sum.to_le_bytes());
    Ok(out)
}

/// 从小端字节序列解码并校验供电迟滞控制与瓶颈总览快照。
pub fn decode_overview(bytes: &[u8]) -> Result<PowerOverviewSnapshot, CodecError> {
    if bytes.len() < HEADER_BYTES + CHECKSUM_BYTES {
        return Err(CodecError::Truncated);
    }
    if bytes[0..4] != SNAPSHOT_MAGIC {
        return Err(CodecError::BadMagic);
    }
    if bytes[4] != SNAPSHOT_VERSION {
        return Err(CodecError::UnsupportedVersion(bytes[4]));
    }

    let (payload, tail) = bytes.split_at(bytes.len() - CHECKSUM_BYTES);
    let expected = u64::from_le_bytes(tail.try_into().unwrap());
    if checksum_fnv1a64(payload) != expected {
        return Err(CodecError::ChecksumMismatch);
    }

    let mut reader = Reader::new(&payload[5..]);
    let controller_count = reader.read_u32()? as usize;
    let bottleneck_count = reader.read_u32()? as usize;
    if controller_count > MAX_ENTRIES {
        return Err(CodecError::TooManyEntries(controller_count));
    }
    if bottleneck_count > MAX_ENTRIES {
        return Err(CodecError::TooManyEntries(bottleneck_count));
    }

    let mut controllers = Vec::with_capacity(controller_count);
    let mut seen_ids = BTreeSet::new();
    for _ in 0..controller_count {
        let device_id = reader.read_u64()?;
        if !seen_ids.insert(device_id) {
            return Err(CodecError::DuplicateDeviceId(device_id));
        }
        let controller = read_hysteresis(&mut reader)?;
        controllers.push(HysteresisRecord {
            device_id,
            controller,
        });
    }
    controllers.sort_by_key(|rec| rec.device_id);

    let mut raw_entries = Vec::with_capacity(bottleneck_count);
    for _ in 0..bottleneck_count {
        let device_id = reader.read_u64()?;
        let kind = byte_to_kind(reader.read_u8()?)?;
        let pos: WorldPos = [reader.read_i64()?, reader.read_i64()?, reader.read_i64()?];
        let detail_code = reader.read_u16()?;
        let since_ms = reader.read_u64()?;
        raw_entries.push(BottleneckEntry {
            device_id,
            kind,
            pos,
            detail_code,
            since_ms,
        });
    }

    if !reader.is_empty() {
        return Err(CodecError::TrailingBytes);
    }

    Ok(PowerOverviewSnapshot {
        controllers,
        bottlenecks: BottleneckBoard::from_entries(raw_entries),
    })
}

fn read_hysteresis(reader: &mut Reader<'_>) -> Result<HysteresisController, CodecError> {
    let low = reader.read_u64()?;
    let high = reader.read_u64()?;
    let running = match reader.read_u8()? {
        0 => false,
        1 => true,
        other => return Err(CodecError::InvalidBool(other)),
    };
    HysteresisController::new(low, high, running).map_err(CodecError::InvalidHysteresis)
}

fn kind_to_byte(kind: BottleneckKind) -> u8 {
    match kind {
        BottleneckKind::Undervoltage => 0,
        BottleneckKind::ByproductBlocked => 1,
        BottleneckKind::OutputFull => 2,
        BottleneckKind::Starved => 3,
    }
}

fn byte_to_kind(byte: u8) -> Result<BottleneckKind, CodecError> {
    match byte {
        0 => Ok(BottleneckKind::Undervoltage),
        1 => Ok(BottleneckKind::ByproductBlocked),
        2 => Ok(BottleneckKind::OutputFull),
        3 => Ok(BottleneckKind::Starved),
        other => Err(CodecError::InvalidKind(other)),
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn is_empty(&self) -> bool {
        self.pos == self.data.len()
    }

    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], CodecError> {
        let end = self.pos.checked_add(len).ok_or(CodecError::Truncated)?;
        if end > self.data.len() {
            return Err(CodecError::Truncated);
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, CodecError> {
        Ok(self.read_bytes(1)?[0])
    }

    fn read_u16(&mut self) -> Result<u16, CodecError> {
        Ok(u16::from_le_bytes(self.read_bytes(2)?.try_into().unwrap()))
    }

    fn read_u32(&mut self) -> Result<u32, CodecError> {
        Ok(u32::from_le_bytes(self.read_bytes(4)?.try_into().unwrap()))
    }

    fn read_u64(&mut self) -> Result<u64, CodecError> {
        Ok(u64::from_le_bytes(self.read_bytes(8)?.try_into().unwrap()))
    }

    fn read_i64(&mut self) -> Result<Coord, CodecError> {
        Ok(Coord::from_le_bytes(
            self.read_bytes(8)?.try_into().unwrap(),
        ))
    }
}
