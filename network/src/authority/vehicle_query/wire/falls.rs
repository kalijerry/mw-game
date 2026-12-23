//! `MWU1` 载具/附着空间查询帧中的空间重力下落体编解码（先查上限再分配，拒绝非有限浮点）。

use crate::authority::vehicle_query::forms::count;
use mw_fleet::SpaceFallView;
use mw_save::{Reader, Writer};
use std::collections::BTreeMap;

/// 单帧最多携带多少个附着空间重力下落体。
pub(crate) const MAX_SPACE_FALLS: usize = 256;
/// 单个附着空间下落体最多包含多少格方块。
pub(crate) const MAX_SPACE_FALL_CELLS: usize = 64;

pub(super) fn encode_space_falls(w: &mut Writer, falls: &[SpaceFallView]) {
    let list = &falls[..falls.len().min(MAX_SPACE_FALLS)];
    if list.is_empty() {
        w.u32(0);
        return;
    }
    let mut palette: Vec<&str> = Vec::new();
    let mut index: BTreeMap<&str, u16> = BTreeMap::new();
    for f in list {
        let cells = &f.cells[..f.cells.len().min(MAX_SPACE_FALL_CELLS)];
        for (_, name) in cells {
            if !index.contains_key(name.as_str()) {
                let id = palette.len() as u16;
                index.insert(name.as_str(), id);
                palette.push(name.as_str());
            }
        }
    }
    w.u32(list.len() as u32);
    w.u32(palette.len() as u32);
    for name in &palette {
        w.str(name);
    }
    for f in list {
        w.u64(f.id).u32(f.host);
        for v in f.pos {
            w.u64(v.to_bits());
        }
        for v in f.vel {
            w.u64(v.to_bits());
        }
        let cells = &f.cells[..f.cells.len().min(MAX_SPACE_FALL_CELLS)];
        w.u32(cells.len() as u32);
        for (off, name) in cells {
            w.i32(off[0]).i32(off[1]).i32(off[2]);
            let idx = index.get(name.as_str()).copied().unwrap_or(0);
            w.u32(u32::from(idx));
        }
    }
}

pub(super) fn read_space_falls(r: &mut Reader<'_>) -> Result<Vec<SpaceFallView>, String> {
    let total = count(r, MAX_SPACE_FALLS)?;
    if total == 0 {
        return Ok(Vec::new());
    }
    let palette_len = count(r, MAX_SPACE_FALLS * MAX_SPACE_FALL_CELLS)?;
    let mut palette = Vec::with_capacity(palette_len);
    for _ in 0..palette_len {
        palette.push(r.str()?.to_owned());
    }
    let mut out = Vec::with_capacity(total);
    for _ in 0..total {
        let id = r.u64()?;
        let host = r.u32()?;
        let pos = [r.u64()?, r.u64()?, r.u64()?].map(f64::from_bits);
        let vel = [r.u64()?, r.u64()?, r.u64()?].map(f64::from_bits);
        if !pos.iter().chain(&vel).all(|v| v.is_finite()) {
            return Err("空间下落体位姿不是有限数".into());
        }
        let n_cells = count(r, MAX_SPACE_FALL_CELLS)?;
        if n_cells == 0 {
            return Err("空间下落体不含方块".into());
        }
        let mut cells = Vec::with_capacity(n_cells);
        for _ in 0..n_cells {
            let off = [r.i32()?, r.i32()?, r.i32()?];
            let idx = r.u32()? as usize;
            let Some(name) = palette.get(idx) else {
                return Err("空间下落体方块序号越界".into());
            };
            cells.push((off, name.clone()));
        }
        out.push(SpaceFallView {
            id,
            host,
            pos,
            vel,
            cells,
        });
    }
    Ok(out)
}
