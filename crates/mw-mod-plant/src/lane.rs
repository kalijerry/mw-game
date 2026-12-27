//! 长件直线：做长件的工位要沿一条水平直线摆开，长件从铺层到检测不掉头。
//!
//! 直线指同一高度上主格的东西坐标相同，或南北坐标相同。取工位最多的那条（一样多时取坐标小的），
//! 不在它上面的长件工位停着。只由方块位置决定，与开工先后和帧率无关。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::{BlockId, BlockPos, Coord};

use crate::catalog::{Catalog, Part};

/// 一条候选直线：沿哪个方向、高度、另一个水平坐标。
fn lines(p: BlockPos) -> [(u8, Coord, Coord); 2] {
    [(0, p.y, p.z), (1, p.y, p.x)]
}

/// 没排进直线的长件工位。
pub(crate) fn off_lane(
    catalog: &Catalog,
    pieces: &BTreeMap<BlockPos, BlockId>,
) -> BTreeSet<BlockPos> {
    let long = |block: &BlockId| match catalog.part(*block) {
        Some(Part::Device(i)) => catalog.long.contains(&i),
        _ => false,
    };
    let at: Vec<_> = pieces
        .iter()
        .filter(|(_, b)| long(b))
        .map(|(&p, _)| p)
        .collect();
    let mut count: BTreeMap<_, usize> = BTreeMap::new();
    for line in at.iter().flat_map(|&p| lines(p)) {
        *count.entry(line).or_default() += 1;
    }
    let mut best = None;
    for (&line, &n) in &count {
        if best.is_none_or(|(_, most)| n > most) {
            best = Some((line, n));
        }
    }
    let Some((line, _)) = best else {
        return BTreeSet::new();
    };
    at.into_iter()
        .filter(|&p| !lines(p).contains(&line))
        .collect()
}
