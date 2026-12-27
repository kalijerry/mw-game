//! 粉尘分区：敞开处理金属粉的工位要离熔炼、热压这类热源够远，太近的停着。
//!
//! 只按主格之间的水平距离算（两个方向取大的那个），与开工先后和帧率无关。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::{BlockId, BlockPos};

use crate::catalog::{Catalog, Part};

/// 粉尘工位与热源主格至少隔这么远。
const CLEARANCE: i64 = 10;

/// 离热源太近的粉尘工位。
pub(crate) fn sparked(
    catalog: &Catalog,
    pieces: &BTreeMap<BlockPos, BlockId>,
) -> BTreeSet<BlockPos> {
    let among = |set: &BTreeSet<usize>| -> Vec<BlockPos> {
        pieces
            .iter()
            .filter(|(_, &b)| matches!(catalog.part(b), Some(Part::Device(i)) if set.contains(&i)))
            .map(|(&p, _)| p)
            .collect()
    };
    let heat = among(&catalog.hot);
    among(&catalog.dusty)
        .into_iter()
        .filter(|p| {
            heat.iter().any(|h| {
                let dx = (i64::from(p.x) - i64::from(h.x)).abs();
                let dz = (i64::from(p.z) - i64::from(h.z)).abs();
                dx.max(dz) < CLEARANCE
            })
        })
        .collect()
}
