//! 版本化紧凑小端稀疏存档与增量快照二进制编解码。
//!
//! 零 `serde` 依赖；完好载具仅写 15 字节头部。截断、尾随字节、非法标志、非有限浮点、
//! 超限条目数、重复或越界标识及未知版本一律返回 [`ArmorError::Codec`]，零 panic。
use crate::config::ArmorBudgetConfig;
use crate::delta::{
    apply_seam_entry, collect_seam_entries, read_cell_entries, read_seam_entries, take_bytes,
    ArmorDelta, SeamDeltaEntry,
};
use crate::state::{ArmorState, CellDamage};
use crate::types::{ArmorError, LocalCell, SeamId, StripId};
use std::collections::BTreeSet;

/// 当前装甲二进制存档与增量快照格式版本号。
pub const ARMOR_CODEC_VERSION: u16 = 1;

const STATE_MAGIC: [u8; 4] = *b"MWAS";
const DELTA_MAGIC: [u8; 4] = *b"MWAD";
const MIN_CELL: usize = 17;
const MIN_SEAM: usize = 5;
const MAX_SEAMS_PER_CELL: u64 = 6;

/// 将运行期稀疏 [`ArmorState`] 编码为版本化小端字节流（完好载具仅 15 字节）。
#[must_use]
pub fn encode_state(state: &ArmorState) -> Vec<u8> {
    let has_body = !state.is_clean();
    let flags = u8::from(state.active) | (u8::from(has_body) << 1);
    let mut b = header(
        STATE_MAGIC,
        flags,
        state.rev,
        if has_body { 64 } else { 15 },
    );
    if has_body {
        let seams = collect_seam_entries(state);
        for n in [
            state.cells.len(),
            seams.len(),
            state.buckled_strips.len(),
            state.pending_unzip.len(),
        ] {
            b.extend_from_slice(&(n as u32).to_le_bytes());
        }
        for (&cell, &damage) in &state.cells {
            write_cell_entry(&mut b, cell, damage);
        }
        for entry in seams {
            write_seam_entry(&mut b, entry);
        }
        for id in state
            .buckled_strips
            .iter()
            .map(|x| x.0)
            .chain(state.pending_unzip.iter().map(|x| x.0))
        {
            b.extend_from_slice(&id.to_le_bytes());
        }
    }
    b
}

/// 将版本化小端字节流解码为运行期稀疏 [`ArmorState`]。
///
/// # Errors
///
/// 截断、未知版本、超限、非有限浮点、尾随字节或重复/越界标识时返回 [`ArmorError::Codec`]。
pub fn decode_state(bytes: &[u8], budget: &ArmorBudgetConfig) -> Result<ArmorState, ArmorError> {
    budget.validate()?;
    let mut pos = 0_usize;
    let flags = read_header(bytes, &mut pos, STATE_MAGIC, 0b11)?;
    let mut state = ArmorState::new();
    state.active = (flags & 1) != 0;
    state.rev = u64::from_le_bytes(take_bytes(bytes, &mut pos)?);
    if (flags & 2) == 0 {
        return finish(bytes, pos, state);
    }
    let cells = read_u32(bytes, &mut pos)? as usize;
    let seams = read_u32(bytes, &mut pos)? as usize;
    let buckled = read_u32(bytes, &mut pos)? as usize;
    let unzip = read_u32(bytes, &mut pos)? as usize;
    let parts = [
        (cells, MIN_CELL),
        (seams, MIN_SEAM),
        (buckled, 4),
        (unzip, 4),
    ];
    check_counts(cells, &parts, budget, bytes.len().saturating_sub(pos))?;
    let max_seam = (budget.max_vehicle_cells as u64).saturating_mul(MAX_SEAMS_PER_CELL);
    for (cell, damage) in read_cell_entries(bytes, &mut pos, cells)? {
        if !damage.is_zero() {
            state.cells.insert(cell, damage);
        }
    }
    for entry in read_seam_entries(bytes, &mut pos, seams, max_seam)? {
        apply_seam_entry(&mut state, entry);
    }
    let strips = read_ids(
        bytes,
        &mut pos,
        buckled,
        budget.max_vehicle_cells as u64,
        true,
    )?;
    state.buckled_strips.extend(strips.into_iter().map(StripId));
    let pending = read_ids(bytes, &mut pos, unzip, max_seam, false)?;
    state.pending_unzip = pending.into_iter().map(SeamId).collect();
    finish(bytes, pos, state)
}

/// 将量化增量快照 [`ArmorDelta`] 编码为紧凑小端字节流。
#[must_use]
pub fn encode_delta(delta: &ArmorDelta) -> Vec<u8> {
    let cap = 23 + delta.cells.len() * MIN_CELL + delta.seams.len() * 7;
    let mut b = header(DELTA_MAGIC, u8::from(delta.is_full), delta.rev, cap);
    b.extend_from_slice(&(delta.cells.len() as u32).to_le_bytes());
    b.extend_from_slice(&(delta.seams.len() as u32).to_le_bytes());
    for &(cell, damage) in &delta.cells {
        write_cell_entry(&mut b, cell, damage);
    }
    for &entry in &delta.seams {
        write_seam_entry(&mut b, entry);
    }
    b
}

/// 将紧凑小端字节流解码为量化增量快照 [`ArmorDelta`]。
///
/// # Errors
///
/// 截断、未知版本、超限、非有限浮点、尾随字节或重复/越界标识时返回 [`ArmorError::Codec`]。
pub fn decode_delta(bytes: &[u8], budget: &ArmorBudgetConfig) -> Result<ArmorDelta, ArmorError> {
    budget.validate()?;
    let mut pos = 0_usize;
    let flags = read_header(bytes, &mut pos, DELTA_MAGIC, 0b1)?;
    let rev = u64::from_le_bytes(take_bytes(bytes, &mut pos)?);
    let cells_n = read_u32(bytes, &mut pos)? as usize;
    let seams_n = read_u32(bytes, &mut pos)? as usize;
    let parts = [(cells_n, MIN_CELL), (seams_n, MIN_SEAM)];
    check_counts(cells_n, &parts, budget, bytes.len().saturating_sub(pos))?;
    let max_seam = (budget.max_vehicle_cells as u64).saturating_mul(MAX_SEAMS_PER_CELL);
    let cells = read_cell_entries(bytes, &mut pos, cells_n)?;
    let seams = read_seam_entries(bytes, &mut pos, seams_n, max_seam)?;
    finish(
        bytes,
        pos,
        ArmorDelta {
            rev,
            is_full: (flags & 1) != 0,
            cells,
            seams,
        },
    )
}

fn header(magic: [u8; 4], flags: u8, rev: u64, cap: usize) -> Vec<u8> {
    let mut b = Vec::with_capacity(cap);
    b.extend_from_slice(&magic);
    b.extend_from_slice(&ARMOR_CODEC_VERSION.to_le_bytes());
    b.push(flags);
    b.extend_from_slice(&rev.to_le_bytes());
    b
}

fn read_header(
    bytes: &[u8],
    pos: &mut usize,
    expected: [u8; 4],
    mask: u8,
) -> Result<u8, ArmorError> {
    ensure(take_bytes::<4>(bytes, pos)? == expected, "魔数不匹配")?;
    let ver = u16::from_le_bytes(take_bytes(bytes, pos)?);
    ensure(ver == ARMOR_CODEC_VERSION, "不支持的格式版本")?;
    let flags = take_bytes::<1>(bytes, pos)?[0];
    ensure((flags & !mask) == 0, "非法标志位")?;
    Ok(flags)
}

fn check_counts(
    cells: usize,
    parts: &[(usize, usize)],
    budget: &ArmorBudgetConfig,
    remaining: usize,
) -> Result<(), ArmorError> {
    ensure(cells <= budget.max_vehicle_cells, "格条目数超限")?;
    let (mut total, mut min_b) = (0_usize, 0_usize);
    for &(count, width) in parts {
        total = total.checked_add(count).ok_or_else(|| err("条目数溢出"))?;
        min_b = count
            .checked_mul(width)
            .and_then(|x| min_b.checked_add(x))
            .ok_or_else(|| err("字节长度溢出"))?;
    }
    ensure(total <= budget.max_codec_entries, "条目总数超限")?;
    ensure(min_b <= remaining, "声明条目超长")
}

fn read_ids(
    bytes: &[u8],
    pos: &mut usize,
    count: usize,
    limit: u64,
    sorted: bool,
) -> Result<Vec<u32>, ArmorError> {
    let (mut out, mut prev, mut seen) = (Vec::with_capacity(count), None, BTreeSet::new());
    for _ in 0..count {
        let id = read_u32(bytes, pos)?;
        ensure(u64::from(id) < limit, "ID 越界")?;
        let ok = if sorted {
            prev.is_none_or(|p| id > p)
        } else {
            seen.insert(id)
        };
        ensure(ok, "ID 重复或乱序")?;
        prev = Some(id);
        out.push(id);
    }
    Ok(out)
}

fn read_u32(bytes: &[u8], pos: &mut usize) -> Result<u32, ArmorError> {
    Ok(u32::from_le_bytes(take_bytes(bytes, pos)?))
}

fn finish<T>(bytes: &[u8], pos: usize, value: T) -> Result<T, ArmorError> {
    ensure(pos == bytes.len(), "存在尾随字节").map(|()| value)
}

fn ensure(ok: bool, msg: &str) -> Result<(), ArmorError> {
    if ok {
        Ok(())
    } else {
        Err(err(msg))
    }
}

fn err(msg: &str) -> ArmorError {
    ArmorError::Codec(msg.into())
}

fn write_cell_entry(b: &mut Vec<u8>, cell: LocalCell, d: CellDamage) {
    for c in cell {
        b.extend_from_slice(&c.to_le_bytes());
    }
    let has_n = d.normal_offset != [0.0; 3];
    b.push(u8::from(has_n));
    b.extend_from_slice(&d.dent_q.to_le_bytes());
    b.extend_from_slice(&d.strain_q.to_le_bytes());
    if has_n {
        for v in d.normal_offset {
            b.extend_from_slice(&v.to_le_bytes());
        }
    }
}

fn write_seam_entry(b: &mut Vec<u8>, e: SeamDeltaEntry) {
    let f = u8::from(e.severed)
        | (u8::from(e.damage_q != 0) << 1)
        | (u8::from(e.efficiency_override.is_some()) << 2)
        | (u8::from(e.patch_anchor.is_some()) << 3);
    b.extend_from_slice(&e.seam_id.0.to_le_bytes());
    b.push(f);
    if e.damage_q != 0 {
        b.extend_from_slice(&e.damage_q.to_le_bytes());
    }
    if let Some(eta) = e.efficiency_override {
        b.extend_from_slice(&eta.to_le_bytes());
    }
    if let Some(anchor) = e.patch_anchor {
        b.extend_from_slice(&anchor.0.to_le_bytes());
    }
}
