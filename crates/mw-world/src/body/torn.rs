//! [`super::mend`] 的只读版本：不直接写世界，只算出该清掉哪些格，给要经事务落地的服务端用。
use super::{trace, Body};
use crate::{BlockAccess, BlockId, BlockPos, Coord};
use std::collections::BTreeSet;

/// 一批方块改动之后整机该做的整理。
#[derive(Debug, Default)]
pub struct Torn {
    /// 该清成空气的格子。
    pub clear: Vec<BlockPos>,
    /// 因为缺了占位格而整台倒掉的主格和原来的方块。
    pub fallen: Vec<(BlockPos, BlockId)>,
}

/// `changes` 是 `(位置, 原方块, 新方块)`，`world` 是改完之后的样子。
/// 主格没了或转了向：清掉它原来的占位格；占位格没了：整台拆掉。
pub fn torn(
    world: &dyn BlockAccess,
    body: impl Fn(BlockId) -> Option<Body>,
    changes: &[(BlockPos, BlockId, BlockId)],
) -> Torn {
    let mut out = Torn::default();
    let mut clear = BTreeSet::new();
    let mut felled = BTreeSet::new();
    let fill_of = |p: BlockPos| match world.block(p).and_then(&body) {
        Some(Body::Fill(link)) => Some(link),
        _ => None,
    };
    let look = |p: [Coord; 3]| world.block(BlockPos::new(p[0], p[1], p[2]));
    for &(pos, old, new) in changes {
        if old == new {
            continue;
        }
        match body(old) {
            Some(Body::Home(cells)) if body(new) != body(old) && world.block(pos) == Some(new) => {
                for cell in cells.iter() {
                    let at = pos.offset(cell.at);
                    let xyz = [at.x, at.y, at.z];
                    // 同一刻拆旧再摆新，换向或移位后可能共用相同的占位方块。
                    // 沿最终快照找得到合法主格的仍属新机，删掉会导致下一刻整台倒下。
                    if fill_of(at) == Some(cell.link)
                        && trace(xyz, cell.link, look, &body).is_none()
                    {
                        clear.insert(xyz);
                    }
                }
            }
            Some(Body::Fill(link)) if fill_of(pos) != Some(link) => {
                let Some(home) = trace([pos.x, pos.y, pos.z], link, look, &body) else {
                    continue;
                };
                let at = BlockPos::new(home[0], home[1], home[2]);
                let Some((block, Some(Body::Home(cells)))) = world.block(at).map(|b| (b, body(b)))
                else {
                    continue;
                };
                if !felled.insert(home) {
                    continue;
                }
                out.fallen.push((at, block));
                clear.insert(home);
                for cell in cells.iter() {
                    let fill = at.offset(cell.at);
                    if fill_of(fill) == Some(cell.link) {
                        clear.insert([fill.x, fill.y, fill.z]);
                    }
                }
            }
            _ => {}
        }
    }
    out.clear = clear
        .iter()
        .map(|p| BlockPos::new(p[0], p[1], p[2]))
        .collect();
    out
}
