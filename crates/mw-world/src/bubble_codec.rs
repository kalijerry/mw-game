//! `MWBC` v1 气泡柱、强效硫块间歇泉与可再生刷块状态确定性二进制编解码与校验模块。
//!
//! 零外部依赖，所有世界位置使用 64 位 [`BlockPos`] / `Coord`，尾部附 CRC32 校验。
//! 三张表均要求按 [`BlockPos`] 严格升序排列且无重复，解码时严格拒绝魔数不符、版本不符、
//! 校验和错误、字段越界、间歇泉状态自相矛盾以及尾部多余字节。

use std::io::{self, ErrorKind, Read};

use crate::bubble_logistics::{
    geyser_lift_height, BubbleKind, GeyserMode, GeyserState, GEYSER_MAX_LIFT_HEIGHT,
    GEYSER_MAX_WATER_DEPTH, MAX_BUBBLE_COLUMN_HEIGHT,
};
use crate::bubble_regen::RegenProduct;
use crate::coords::{put_pos, take_pos, BlockPos};

/// 气泡柱/间歇泉/刷块快照二进制魔数。
pub const BUBBLE_CODEC_MAGIC: &[u8; 4] = b"MWBC";
/// 气泡柱/间歇泉/刷块快照二进制版本号。
pub const BUBBLE_CODEC_VERSION: u8 = 1;
/// 单份快照允许的气泡柱记录上限。
pub const MAX_BUBBLE_RECORDS: usize = 1024;
/// 单份快照允许的间歇泉记录上限。
pub const MAX_GEYSER_RECORDS: usize = 1024;
/// 单份快照允许的可再生刷块待执行记录上限。
pub const MAX_REGEN_RECORDS: usize = 1024;

/// 单条气泡柱状态记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BubbleColumnRecord {
    /// 气泡柱底端水源坐标（64 位 `Coord`）。
    pub pos: BlockPos,
    /// 气泡柱方向类型。
    pub kind: BubbleKind,
    /// 连续气泡柱高度（格，`1..=MAX_BUBBLE_COLUMN_HEIGHT`）。
    pub height: u8,
}

/// 单条强效硫块间歇泉状态记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeyserRecord {
    /// 强效硫块坐标（64 位 `Coord`）。
    pub pos: BlockPos,
    /// 间歇泉工作与喷发快照。
    pub state: GeyserState,
}

/// 单条可再生刷块待执行记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegenRecord {
    /// 目标流体格坐标（64 位 `Coord`）。
    pub pos: BlockPos,
    /// 预期产出的目标方块类型。
    pub product: RegenProduct,
    /// 计划触发的游戏毫秒时刻。
    pub scheduled_ms: u64,
}

/// 气泡柱、间歇泉与可再生刷块的确定性快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BubbleSnapshot {
    /// 按 `pos` 严格升序的气泡柱记录。
    pub columns: Vec<BubbleColumnRecord>,
    /// 按 `pos` 严格升序的间歇泉记录。
    pub geysers: Vec<GeyserRecord>,
    /// 按 `pos` 严格升序的可再生刷块记录。
    pub regens: Vec<RegenRecord>,
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ ((crc & 1).wrapping_neg() & 0xedb8_8320);
        }
    }
    !crc
}

fn invalid(msg: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, msg)
}

fn take<const N: usize>(input: &mut &[u8]) -> io::Result<[u8; N]> {
    let mut b = [0u8; N];
    input.read_exact(&mut b)?;
    Ok(b)
}

fn take_count(input: &mut &[u8], limit: usize, msg: &'static str) -> io::Result<usize> {
    let count = usize::from(u16::from_le_bytes(take(input)?));
    if count > limit {
        return Err(invalid(msg));
    }
    Ok(count)
}

fn decode_bool(byte: u8) -> io::Result<bool> {
    match byte {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(invalid("invalid boolean flag")),
    }
}

fn check_sorted(prev: &mut Option<BlockPos>, pos: BlockPos) -> io::Result<()> {
    if prev.is_some_and(|p| p >= pos) {
        return Err(invalid("records must be strictly sorted by pos"));
    }
    *prev = Some(pos);
    Ok(())
}

/// 校验间歇泉状态各字段是否满足纯底座不变量。
pub fn validate_geyser_state(state: GeyserState) -> io::Result<()> {
    if state.water_depth > GEYSER_MAX_WATER_DEPTH || state.lift_height > GEYSER_MAX_LIFT_HEIGHT {
        return Err(invalid("geyser depth or lift out of range"));
    }
    match state.mode {
        GeyserMode::DormantToxic => {
            if !state.emits_toxic_gas || state.erupting || state.lift_height != 0 {
                return Err(invalid("dormant geyser state mismatch"));
            }
        }
        GeyserMode::Periodic | GeyserMode::Continuous => {
            if state.emits_toxic_gas {
                return Err(invalid("heated geyser must not emit toxic gas"));
            }
            if state.water_depth == 0 && state.erupting {
                return Err(invalid("dry geyser must not erupt"));
            }
            let expected = u8::from(state.erupting) * geyser_lift_height(state.water_depth);
            if state.lift_height != expected {
                return Err(invalid("geyser lift height mismatch"));
            }
        }
    }
    Ok(())
}

/// 校验整份 [`BubbleSnapshot`] 的记录上限、严格升序与字段不变量。
pub fn validate_bubble_snapshot(snap: &BubbleSnapshot) -> io::Result<()> {
    if snap.columns.len() > MAX_BUBBLE_RECORDS
        || snap.geysers.len() > MAX_GEYSER_RECORDS
        || snap.regens.len() > MAX_REGEN_RECORDS
    {
        return Err(invalid("bubble snapshot exceeds record limit"));
    }
    let (mut p_col, mut p_gey, mut p_reg) = (None, None, None);
    for rec in &snap.columns {
        check_sorted(&mut p_col, rec.pos)?;
        if rec.height == 0 || usize::from(rec.height) > MAX_BUBBLE_COLUMN_HEIGHT {
            return Err(invalid("bubble column height out of range"));
        }
    }
    for rec in &snap.geysers {
        check_sorted(&mut p_gey, rec.pos)?;
        validate_geyser_state(rec.state)?;
    }
    for rec in &snap.regens {
        check_sorted(&mut p_reg, rec.pos)?;
    }
    Ok(())
}

/// 将 [`BubbleSnapshot`] 编码为确定性二进制字节（`MWBC` v1，含 CRC32）。
pub fn encode_bubble_snapshot(snap: &BubbleSnapshot) -> io::Result<Vec<u8>> {
    validate_bubble_snapshot(snap)?;
    let cap = 15 + snap.columns.len() * 26 + snap.geysers.len() * 29 + snap.regens.len() * 33;
    let mut out = Vec::with_capacity(cap);
    out.extend_from_slice(BUBBLE_CODEC_MAGIC);
    out.push(BUBBLE_CODEC_VERSION);

    out.extend_from_slice(&(snap.columns.len() as u16).to_le_bytes());
    for rec in &snap.columns {
        put_pos(&mut out, rec.pos);
        out.push(match rec.kind {
            BubbleKind::Up => 0,
            BubbleKind::Down => 1,
        });
        out.push(rec.height);
    }

    out.extend_from_slice(&(snap.geysers.len() as u16).to_le_bytes());
    for rec in &snap.geysers {
        put_pos(&mut out, rec.pos);
        out.push(match rec.state.mode {
            GeyserMode::DormantToxic => 0,
            GeyserMode::Periodic => 1,
            GeyserMode::Continuous => 2,
        });
        out.push(rec.state.water_depth);
        out.push(u8::from(rec.state.erupting));
        out.push(rec.state.lift_height);
        out.push(u8::from(rec.state.emits_toxic_gas));
    }

    out.extend_from_slice(&(snap.regens.len() as u16).to_le_bytes());
    for rec in &snap.regens {
        put_pos(&mut out, rec.pos);
        out.push(match rec.product {
            RegenProduct::Obsidian => 0,
            RegenProduct::Stone => 1,
            RegenProduct::Cobblestone => 2,
            RegenProduct::Basalt => 3,
            RegenProduct::BrittleIce => 4,
        });
        out.extend_from_slice(&rec.scheduled_ms.to_le_bytes());
    }

    out.extend_from_slice(&crc32(&out).to_le_bytes());
    Ok(out)
}

/// 解码 `MWBC` v1 二进制字节为 [`BubbleSnapshot`]，执行完整校验。
pub fn decode_bubble_snapshot(bytes: &[u8]) -> io::Result<BubbleSnapshot> {
    if bytes.len() < 15
        || bytes.get(..4) != Some(BUBBLE_CODEC_MAGIC)
        || bytes.get(4) != Some(&BUBBLE_CODEC_VERSION)
    {
        return Err(invalid("invalid bubble snapshot header"));
    }
    let (data, crc) = bytes.split_at(bytes.len() - 4);
    if crc32(data).to_le_bytes() != crc {
        return Err(invalid("bubble snapshot checksum mismatch"));
    }
    let mut input = &data[5..];

    let col_count = take_count(&mut input, MAX_BUBBLE_RECORDS, "too many bubble columns")?;
    let mut columns = Vec::with_capacity(col_count);
    for _ in 0..col_count {
        let pos = take_pos(&mut input).map_err(|_| invalid("invalid bubble column pos"))?;
        let [kind_b, height] = take(&mut input)?;
        let kind = match kind_b {
            0 => BubbleKind::Up,
            1 => BubbleKind::Down,
            _ => return Err(invalid("invalid bubble kind")),
        };
        columns.push(BubbleColumnRecord { pos, kind, height });
    }

    let geyser_count = take_count(&mut input, MAX_GEYSER_RECORDS, "too many geysers")?;
    let mut geysers = Vec::with_capacity(geyser_count);
    for _ in 0..geyser_count {
        let pos = take_pos(&mut input).map_err(|_| invalid("invalid geyser pos"))?;
        let [mode_b, water_depth, erupt_b, lift_height, toxic_b] = take(&mut input)?;
        let mode = match mode_b {
            0 => GeyserMode::DormantToxic,
            1 => GeyserMode::Periodic,
            2 => GeyserMode::Continuous,
            _ => return Err(invalid("invalid geyser mode")),
        };
        geysers.push(GeyserRecord {
            pos,
            state: GeyserState {
                mode,
                water_depth,
                erupting: decode_bool(erupt_b)?,
                lift_height,
                emits_toxic_gas: decode_bool(toxic_b)?,
            },
        });
    }

    let regen_count = take_count(&mut input, MAX_REGEN_RECORDS, "too many regen records")?;
    let mut regens = Vec::with_capacity(regen_count);
    for _ in 0..regen_count {
        let pos = take_pos(&mut input).map_err(|_| invalid("invalid regen pos"))?;
        let [prod_b] = take(&mut input)?;
        let product = match prod_b {
            0 => RegenProduct::Obsidian,
            1 => RegenProduct::Stone,
            2 => RegenProduct::Cobblestone,
            3 => RegenProduct::Basalt,
            4 => RegenProduct::BrittleIce,
            _ => return Err(invalid("invalid regen product")),
        };
        let scheduled_ms = u64::from_le_bytes(take(&mut input)?);
        regens.push(RegenRecord {
            pos,
            product,
            scheduled_ms,
        });
    }

    if !input.is_empty() {
        return Err(invalid("trailing bytes in bubble snapshot"));
    }
    let snap = BubbleSnapshot {
        columns,
        geysers,
        regens,
    };
    validate_bubble_snapshot(&snap)?;
    Ok(snap)
}
