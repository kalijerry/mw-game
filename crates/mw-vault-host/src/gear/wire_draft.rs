//! 盘卡操作里工艺卡草稿的扩展编解码（超过 9 格输入、超过 3 格输出或含流体）。

use super::DraftNames;
use mw_save::{Reader, Writer};

/// 扩展工艺卡单侧额外条目或流体条数上限。
pub(super) const MAX_EXTRA_CELLS: usize = 64;
/// 扩展工艺卡单种流体数量上限（毫升）。
pub(super) const MAX_FLUID_ML: u32 = 1_000_000;

pub(super) fn put_pairs(w: &mut Writer, rows: &[(String, u32)], put_str: fn(&mut Writer, &str)) {
    w.u32(rows.len() as u32);
    for (name, n) in rows {
        put_str(w, name);
        w.u32(*n);
    }
}

pub(super) fn get_pairs(
    r: &mut Reader<'_>,
    max_qty: u32,
    get_str: fn(&mut Reader<'_>) -> Result<String, String>,
) -> Result<Vec<(String, u32)>, String> {
    let len = r.u32()? as usize;
    if len > MAX_EXTRA_CELLS {
        return Err("扩展摆放条数超限".into());
    }
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        let name = get_str(r)?;
        let n = r.u32()?;
        if name.is_empty() || n == 0 || n > max_qty {
            return Err("扩展摆放数量超限".into());
        }
        out.push((name, n));
    }
    Ok(out)
}

type CellWriter = fn(&mut Writer, &[Option<(String, u32)>]);

pub(super) fn write_extended(
    w: &mut Writer,
    draft: &DraftNames,
    blank: Option<u16>,
    put_cells: CellWriter,
    put_str: fn(&mut Writer, &str),
) {
    w.u32(17).u32(u32::from(draft.processing));
    put_cells(w, &draft.inputs);
    put_cells(w, &draft.outputs);
    put_pairs(w, &draft.extra_inputs, put_str);
    put_pairs(w, &draft.extra_outputs, put_str);
    put_pairs(w, &draft.fluid_inputs, put_str);
    put_pairs(w, &draft.fluid_outputs, put_str);
    w.u32(blank.map_or(u32::MAX, u32::from));
}

pub(super) fn read_extended(
    r: &mut Reader<'_>,
    inputs: [Option<(String, u32)>; 9],
    outputs: [Option<(String, u32)>; 3],
    processing: bool,
    get_str: fn(&mut Reader<'_>) -> Result<String, String>,
) -> Result<(DraftNames, Option<u16>), String> {
    let extra_inputs = get_pairs(r, crate::MAX_MOVE_QTY, get_str)?;
    let extra_outputs = get_pairs(r, crate::MAX_MOVE_QTY, get_str)?;
    let fluid_inputs = get_pairs(r, MAX_FLUID_ML, get_str)?;
    let fluid_outputs = get_pairs(r, MAX_FLUID_ML, get_str)?;
    let blank = match r.u32()? {
        u32::MAX => None,
        n => Some(u16::try_from(n).map_err(|_| "背包格序号超限")?),
    };
    Ok((
        DraftNames {
            processing,
            inputs,
            outputs,
            extra_inputs,
            extra_outputs,
            fluid_inputs,
            fluid_outputs,
        },
        blank,
    ))
}
