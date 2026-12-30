//! 终境虚空圣所 20 折跃门解锁位图、首领重召计数与已拾取舰舱账本的确定性二进制编解码。
//!
//! 格式 `MWVS` v1：魔数(4B) + 版本 `u16` + 首次通关 `u8` + 首次场次(`u8`+可选`u64`)
//! + 累计击败 `u64` + 重召计数 `u64` + 20 位掩码 `u32` + 归途星门 `Coord[3]`
//! + 舰舱数 `u32` + 严格升序去重舰舱 ID `u64[]` + CRC32 `u32`（小端）。

use crate::coords::{in_horizontal_bounds, BlockPos};
use crate::void_sanctum::{SanctumClearLedger, SANCTUM_MAX_OUTER_GATES};

/// 二进制记录魔数。
pub const SANCTUM_CODEC_MAGIC: &[u8; 4] = b"MWVS";
/// 当前二进制记录版本号。
pub const SANCTUM_CODEC_VERSION: u16 = 1;
/// 20 座外岛折跃门全解锁位掩码。
pub const SANCTUM_GATE_MASK_ALL: u32 = (1u32 << SANCTUM_MAX_OUTER_GATES) - 1;
/// 单份快照允许记录的已拾取浮空舰舱上限，防止恶意输入无界分配。
pub const SANCTUM_MAX_LOOTED_SHIPS: usize = 4096;

/// 终境虚空圣所可持久化状态快照。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SanctumStateSnapshot {
    /// 是否已完成首次通关里程碑。
    pub first_clear_done: bool,
    /// 首次通关场次编号；当且仅当 `first_clear_done` 为 `true` 时为 `Some`。
    pub first_clear_run_id: Option<u64>,
    /// 累计击败界核守卫次数。
    pub total_clears: u64,
    /// 累计重新召唤界核守卫次数。
    pub resummon_count: u64,
    /// 20 座外岛折跃门的解锁位图（第 `slot` 位对应槽位 `slot`）。
    pub unlocked_gate_mask: u32,
    /// 归途星门基准格坐标（64 位 [`crate::coords::Coord`]）。
    pub gate_origin: BlockPos,
    /// 已拾取奖励的终境浮空舰舱编号列表（严格升序、无重复）。
    pub looted_ship_ids: Vec<u64>,
}

impl Default for SanctumStateSnapshot {
    fn default() -> Self {
        Self::new(BlockPos::new(0, 0, 0))
    }
}

impl SanctumStateSnapshot {
    /// 创建尚未通关、未解锁折跃门的初始快照。
    pub const fn new(gate_origin: BlockPos) -> Self {
        Self {
            first_clear_done: false,
            first_clear_run_id: None,
            total_clears: 0,
            resummon_count: 0,
            unlocked_gate_mask: 0,
            gate_origin,
            looted_ship_ids: Vec::new(),
        }
    }

    /// 按已有 [`SanctumClearLedger`]、重召计数与归途星门原点构造快照。
    pub fn from_ledger(
        ledger: &SanctumClearLedger,
        resummon_count: u64,
        gate_origin: BlockPos,
    ) -> Self {
        Self {
            first_clear_done: ledger.first_clear_done(),
            first_clear_run_id: ledger.first_clear_run_id(),
            total_clears: ledger.total_clears(),
            resummon_count,
            unlocked_gate_mask: gate_mask_from_count(ledger.unlocked_gates()),
            gate_origin,
            looted_ship_ids: Vec::new(),
        }
    }

    /// 判断指定槽位的外岛折跃门是否已解锁。
    pub const fn is_gate_unlocked(&self, slot: usize) -> bool {
        slot < SANCTUM_MAX_OUTER_GATES && (self.unlocked_gate_mask & (1u32 << slot)) != 0
    }

    /// 返回当前位图中已解锁的外岛折跃门总数。
    pub const fn unlocked_gate_count(&self) -> usize {
        (self.unlocked_gate_mask & SANCTUM_GATE_MASK_ALL).count_ones() as usize
    }

    /// 解锁指定槽位的外岛折跃门；槽位有效且为首次解锁时返回 `true`。
    pub fn unlock_gate(&mut self, slot: usize) -> bool {
        if slot >= SANCTUM_MAX_OUTER_GATES {
            return false;
        }
        let bit = 1u32 << slot;
        let fresh = (self.unlocked_gate_mask & bit) == 0;
        self.unlocked_gate_mask |= bit;
        fresh
    }

    /// 幂等登记已拾取奖励的终境浮空舰舱编号，保持升序去重。
    pub fn record_ship_looted(&mut self, ship_id: u64) -> Result<bool, SanctumCodecError> {
        match self.looted_ship_ids.binary_search(&ship_id) {
            Ok(_) => Ok(false),
            Err(idx) => {
                if self.looted_ship_ids.len() >= SANCTUM_MAX_LOOTED_SHIPS {
                    return Err(SanctumCodecError::TooManyLootedShips(
                        self.looted_ship_ids.len() + 1,
                    ));
                }
                self.looted_ship_ids.insert(idx, ship_id);
                Ok(true)
            }
        }
    }

    /// 判断指定终境浮空舰舱奖励是否已拾取。
    pub fn is_ship_looted(&self, ship_id: u64) -> bool {
        self.looted_ship_ids.binary_search(&ship_id).is_ok()
    }

    /// 校验快照全部不变量。
    pub fn validate(&self) -> Result<(), SanctumCodecError> {
        if self.first_clear_done != self.first_clear_run_id.is_some() {
            return Err(SanctumCodecError::InconsistentFirstClear);
        }
        if (self.unlocked_gate_mask & !SANCTUM_GATE_MASK_ALL) != 0 {
            return Err(SanctumCodecError::InvalidGateMask(self.unlocked_gate_mask));
        }
        if !in_horizontal_bounds(self.gate_origin.x, self.gate_origin.z) {
            return Err(SanctumCodecError::InvalidOrigin);
        }
        if self.looted_ship_ids.len() > SANCTUM_MAX_LOOTED_SHIPS {
            return Err(SanctumCodecError::TooManyLootedShips(
                self.looted_ship_ids.len(),
            ));
        }
        for pair in self.looted_ship_ids.windows(2) {
            if pair[1] <= pair[0] {
                return Err(SanctumCodecError::UnsortedOrDuplicateShipId(
                    pair[0], pair[1],
                ));
            }
        }
        Ok(())
    }
}

/// 编解码失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SanctumCodecError {
    /// 魔数与 `MWVS` 不匹配。
    BadMagic,
    /// 不支持的版本号。
    UnsupportedVersion(u16),
    /// 数据长度不足或字段被截断。
    Truncated,
    /// CRC32 校验码之前存在多余字节。
    TrailingBytes(usize),
    /// CRC32 校验失败（预期，实际）。
    BadChecksum(u32, u32),
    /// 布尔标志字节不是 `0` 或 `1`（字段名，非法字节值）。
    InvalidBool(&'static str, u8),
    /// `first_clear_done` 与 `first_clear_run_id` 存在性不一致。
    InconsistentFirstClear,
    /// 折跃门解锁位图包含超出 20 门范围的高位。
    InvalidGateMask(u32),
    /// 归途星门基准坐标不完整或超出水平边界。
    InvalidOrigin,
    /// 已拾取舰舱数量超过 [`SANCTUM_MAX_LOOTED_SHIPS`]。
    TooManyLootedShips(usize),
    /// 已拾取舰舱编号未按严格升序排列或包含重复值（前值，当前值）。
    UnsortedOrDuplicateShipId(u64, u64),
}

/// 将连续解锁的折跃门数量转换为低位连续置 `1` 的 20 位掩码。
pub const fn gate_mask_from_count(unlocked_count: usize) -> u32 {
    if unlocked_count >= SANCTUM_MAX_OUTER_GATES {
        SANCTUM_GATE_MASK_ALL
    } else {
        (1u32 << unlocked_count) - 1
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ ((crc & 1).wrapping_neg() & 0xedb8_8320);
        }
    }
    !crc
}

/// 将终境虚空圣所快照编码为带 CRC32 的确定性小端字节序列。
pub fn encode_sanctum_state(state: &SanctumStateSnapshot) -> Result<Vec<u8>, SanctumCodecError> {
    state.validate()?;
    let mut out = Vec::with_capacity(64 + state.looted_ship_ids.len() * 8);
    out.extend_from_slice(SANCTUM_CODEC_MAGIC);
    out.extend_from_slice(&SANCTUM_CODEC_VERSION.to_le_bytes());
    out.push(u8::from(state.first_clear_done));
    match state.first_clear_run_id {
        Some(run_id) => {
            out.push(1);
            out.extend_from_slice(&run_id.to_le_bytes());
        }
        None => out.push(0),
    }
    out.extend_from_slice(&state.total_clears.to_le_bytes());
    out.extend_from_slice(&state.resummon_count.to_le_bytes());
    out.extend_from_slice(&state.unlocked_gate_mask.to_le_bytes());
    let o = state.gate_origin;
    mw_coord::put3(&mut out, [o.x, o.y, o.z]);
    out.extend_from_slice(&(state.looted_ship_ids.len() as u32).to_le_bytes());
    for &ship_id in &state.looted_ship_ids {
        out.extend_from_slice(&ship_id.to_le_bytes());
    }
    out.extend_from_slice(&crc32(&out).to_le_bytes());
    Ok(out)
}

/// 解码并严格校验 `MWVS` v1 终境虚空圣所快照。
pub fn decode_sanctum_state(bytes: &[u8]) -> Result<SanctumStateSnapshot, SanctumCodecError> {
    if bytes.len() < 10 {
        return Err(SanctumCodecError::Truncated);
    }
    let (body, crc_bytes) = bytes.split_at(bytes.len() - 4);
    let expected = crc32(body);
    let got = u32::from_le_bytes(
        crc_bytes
            .try_into()
            .map_err(|_| SanctumCodecError::Truncated)?,
    );
    let mut rest = body;
    if take::<4>(&mut rest)? != *SANCTUM_CODEC_MAGIC {
        return Err(SanctumCodecError::BadMagic);
    }
    let version = u16::from_le_bytes(take(&mut rest)?);
    if version != SANCTUM_CODEC_VERSION {
        return Err(SanctumCodecError::UnsupportedVersion(version));
    }
    if expected != got {
        return Err(SanctumCodecError::BadChecksum(expected, got));
    }
    let first_clear_done = take_bool(&mut rest, "first_clear_done")?;
    let has_run_id = take_bool(&mut rest, "has_first_clear_run_id")?;
    let first_clear_run_id = if has_run_id {
        Some(u64::from_le_bytes(take(&mut rest)?))
    } else {
        None
    };
    let total_clears = u64::from_le_bytes(take(&mut rest)?);
    let resummon_count = u64::from_le_bytes(take(&mut rest)?);
    let unlocked_gate_mask = u32::from_le_bytes(take(&mut rest)?);
    let [x, y, z] = mw_coord::take3(&mut rest).map_err(|_| SanctumCodecError::InvalidOrigin)?;
    let ship_count = u32::from_le_bytes(take(&mut rest)?) as usize;
    if ship_count > SANCTUM_MAX_LOOTED_SHIPS {
        return Err(SanctumCodecError::TooManyLootedShips(ship_count));
    }
    let mut looted_ship_ids = Vec::with_capacity(ship_count);
    for _ in 0..ship_count {
        looted_ship_ids.push(u64::from_le_bytes(take(&mut rest)?));
    }
    if !rest.is_empty() {
        return Err(SanctumCodecError::TrailingBytes(rest.len()));
    }
    let snap = SanctumStateSnapshot {
        first_clear_done,
        first_clear_run_id,
        total_clears,
        resummon_count,
        unlocked_gate_mask,
        gate_origin: BlockPos::new(x, y, z),
        looted_ship_ids,
    };
    snap.validate()?;
    Ok(snap)
}

fn take<const N: usize>(rest: &mut &[u8]) -> Result<[u8; N], SanctumCodecError> {
    let (head, tail) = rest
        .split_at_checked(N)
        .ok_or(SanctumCodecError::Truncated)?;
    *rest = tail;
    head.try_into().map_err(|_| SanctumCodecError::Truncated)
}

fn take_bool(rest: &mut &[u8], field: &'static str) -> Result<bool, SanctumCodecError> {
    match take::<1>(rest)?[0] {
        0 => Ok(false),
        1 => Ok(true),
        value => Err(SanctumCodecError::InvalidBool(field, value)),
    }
}
