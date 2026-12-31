//! 原始远景格的固定宽度编码，空格留待取样。各字段按字节写入。

use mw_horizon::{Bed, Cell, Tree};

pub(super) const BYTES: usize = 18;

pub(super) fn encode(cell: Option<&Cell>, bytes: &mut [u8]) {
    bytes.fill(0);
    let Some(cell) = cell else { return };
    bytes[..4].copy_from_slice(&cell.top.to_le_bytes());
    bytes[4..7].copy_from_slice(&cell.color);
    bytes[7] = 1;
    if let Some(bed) = cell.water {
        bytes[7] |= 2;
        bytes[8] = bed.depth;
        bytes[9] = bed.tone;
        bytes[10..13].copy_from_slice(&bed.color);
    }
    if let Some(tree) = cell.tree {
        bytes[7] |= 4;
        bytes[13] = tree.rise | (u8::from(tree.pointed) << 6);
        bytes[14] = tree.thick | (u8::from(tree.nudge[0]) << 4) | (u8::from(tree.nudge[1]) << 5);
        bytes[15..18].copy_from_slice(&tree.color);
    }
}

/// 外层为无效编码，内层为空格。
pub(super) fn decode(bytes: &[u8]) -> Option<Option<Cell>> {
    let flags = bytes[7];
    if flags == 0 {
        return Some(None);
    }
    let top = f32::from_le_bytes(bytes[..4].try_into().ok()?);
    if flags & 1 == 0 || flags > 7 || !top.is_finite() {
        return None;
    }
    let water = (flags & 2 != 0).then(|| Bed {
        depth: bytes[8],
        tone: bytes[9],
        color: [bytes[10], bytes[11], bytes[12]],
    });
    let tree = (flags & 4 != 0).then(|| Tree {
        rise: bytes[13] & 63,
        thick: bytes[14] & 15,
        pointed: bytes[13] & 64 != 0,
        nudge: [bytes[14] & 16 != 0, bytes[14] & 32 != 0],
        color: [bytes[15], bytes[16], bytes[17]],
    });
    if water.is_some_and(|bed| bed.tone > 3)
        || tree.is_some_and(|tree| tree.rise == 0 || tree.thick == 0)
    {
        return None;
    }
    Some(Some(Cell {
        top,
        color: [bytes[4], bytes[5], bytes[6]],
        water,
        tree,
    }))
}
