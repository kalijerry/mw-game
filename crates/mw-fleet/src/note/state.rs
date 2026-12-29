//! 载具扩展存档块 `mw:state\0`：持久化气囊热量与已破损船舱集合。
//!
//! - 不含任何物理求解器句柄；
//! - 对不含 `mw:state\0` 的旧版 V1/V2 存档严格向后兼容，返回 `Ok(None)`；
//! - 若扩展区开头已有 `mw:loose\0` 或包含 `mw:hydro\0`，始终保持它们不被覆盖。
use mw_save::{Reader, Writer};
use mw_vehicle::{BreachedHold, Memory, ROOMIEST};

/// 写在扩展区中的载具状态标签。
pub(crate) const STATE_TAG: &[u8] = b"mw:state\0";
/// 载具状态扩展块当前格式版本。
const STATE_VERSION: u8 = 1;
/// 每个破损舱至少一格，各舱互不重叠，总格数最多为物理包围盒体积。
/// 包头为版本、气囊热量、舱数，每舱有进水量、格数和至少一组三轴坐标。
const HEADER: usize = 9;
const ENTRY: usize = 8;
const CELL: usize = 12;
const MAX_HOLD_CELLS: usize = ROOMIEST as usize;

/// 将 `memory` 的气囊热量与破损舱写入扩展区；两者均为空时清除旧块并跳过写入。
pub(crate) fn embed_state(ext: &mut Vec<u8>, memory: &Memory) {
    remove_state_block(ext);
    let heat = if memory.heat.is_finite() {
        memory.heat.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if heat == 0.0 && memory.breached.is_empty() {
        return;
    }
    let mut payload = Writer::new();
    payload.u8(STATE_VERSION).u32(heat.to_bits());
    let list = &memory.breached;
    payload.u32(list.len() as u32);
    for h in list {
        let flood = if h.flood.is_finite() {
            h.flood.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cells = &h.cells;
        payload.u32(flood.to_bits()).u32(cells.len() as u32);
        for c in cells {
            for axis in *c {
                payload.i32(axis);
            }
        }
    }
    let body = payload.finish();
    ext.extend_from_slice(STATE_TAG);
    ext.extend_from_slice(&(body.len() as u32).to_le_bytes());
    ext.extend_from_slice(&body);
}

/// 从扩展字节区解析 `mw:state\0` 块；不存在时返回 `Ok(None)`。
///
/// # Errors
///
/// 找到标签但负载截断、版本未知、计数超限或数值非法时返回错误描述。
pub(crate) fn extract_state(ext: &[u8]) -> Result<Option<(f32, Vec<BreachedHold>)>, String> {
    let Some((pos, body_len)) = find_state_span(ext)? else {
        return Ok(None);
    };
    let start = pos + STATE_TAG.len() + 4;
    let body = &ext[start..start + body_len];
    let mut r = Reader::new(body);
    let ver = r.u8()?;
    if ver != STATE_VERSION {
        return Err(format!("载具状态扩展存档版本 {ver} 不认识"));
    }
    let heat = read_unit(&mut r, "气囊热量")?;
    let breached_len = r.u32()? as usize;
    let bytes = body.len() - HEADER;
    if breached_len > MAX_HOLD_CELLS || breached_len > bytes / (ENTRY + CELL) {
        return Err("载具破损舱条目超限".into());
    }
    let mut remaining = ((bytes - breached_len * ENTRY) / CELL).min(MAX_HOLD_CELLS);
    let mut breached = Vec::with_capacity(breached_len);
    for _ in 0..breached_len {
        let flood = read_unit(&mut r, "破损舱进水")?;
        let cell_len = r.u32()? as usize;
        if cell_len == 0 || cell_len > remaining {
            return Err("载具破损舱格数超限".into());
        }
        remaining -= cell_len;
        let mut cells = Vec::with_capacity(cell_len);
        for _ in 0..cell_len {
            let cell = [r.i32()?, r.i32()?, r.i32()?];
            if cell
                .iter()
                .any(|&v| v.unsigned_abs() > (4 * mw_vehicle::LONGEST) as u32)
            {
                return Err("载具破损舱格子越界".into());
            }
            cells.push(cell);
        }
        breached.push(BreachedHold { cells, flood });
    }
    if !r.is_empty() {
        return Err("载具状态扩展块末尾有多余字节".into());
    }
    Ok(Some((heat, breached)))
}

fn find_state_span(ext: &[u8]) -> Result<Option<(usize, usize)>, String> {
    let Some(pos) = ext.windows(STATE_TAG.len()).position(|w| w == STATE_TAG) else {
        return Ok(None);
    };
    let len_start = pos + STATE_TAG.len();
    let len_end = len_start
        .checked_add(4)
        .filter(|&e| e <= ext.len())
        .ok_or("载具状态扩展块长度字段截断")?;
    let body_len = u32::from_le_bytes(ext[len_start..len_end].try_into().unwrap()) as usize;
    let total_end = len_end
        .checked_add(body_len)
        .filter(|&e| e <= ext.len())
        .ok_or("载具状态扩展块内容截断")?;
    debug_assert!(total_end <= ext.len());
    Ok(Some((pos, body_len)))
}

fn remove_state_block(ext: &mut Vec<u8>) {
    if let Ok(Some((pos, body_len))) = find_state_span(ext) {
        let end = pos + STATE_TAG.len() + 4 + body_len;
        ext.drain(pos..end);
    }
}

fn read_unit(r: &mut Reader<'_>, label: &str) -> Result<f32, String> {
    let v = f32::from_bits(r.u32()?);
    if !v.is_finite() || !(0.0..=1.0).contains(&v) {
        return Err(format!("载具状态存档{label}非法"));
    }
    Ok(v)
}

pub(super) fn read_finite_f32(r: &mut Reader<'_>, label: &str) -> Result<f32, String> {
    let v = f32::from_bits(r.u32()?);
    if !v.is_finite() {
        return Err(format!("载具{label}不是有限数"));
    }
    Ok(v)
}

pub(super) fn read_flag(r: &mut Reader<'_>, label: &str) -> Result<bool, String> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(format!("载具{label}标记非法")),
    }
}
