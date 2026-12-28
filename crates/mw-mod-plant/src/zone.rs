//! 粉尘分区：敞开处理粉料的工位要离熔炼、热压、窑炉和精加工够远，太近的停着。
//!
//! 同样的距离规则也管受振：精密工位离锻压设备太近一样停着。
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
    near(catalog, pieces, &catalog.dusty, &catalog.hot)
}

/// 离锻压设备太近的精密工位。
pub(crate) fn shaken(
    catalog: &Catalog,
    pieces: &BTreeMap<BlockPos, BlockId>,
) -> BTreeSet<BlockPos> {
    near(catalog, pieces, &catalog.sensitive, &catalog.shaking)
}

/// `victims` 里离任一 `sources` 工位主格不到 [`CLEARANCE`] 格的那些。
fn near(
    catalog: &Catalog,
    pieces: &BTreeMap<BlockPos, BlockId>,
    victims: &BTreeSet<usize>,
    sources: &BTreeSet<usize>,
) -> BTreeSet<BlockPos> {
    let among = |set: &BTreeSet<usize>| -> Vec<BlockPos> {
        pieces
            .iter()
            .filter(|(_, &b)| matches!(catalog.part(b), Some(Part::Device(i)) if set.contains(&i)))
            .map(|(&p, _)| p)
            .collect()
    };
    let from = among(sources);
    among(victims)
        .into_iter()
        .filter(|p| {
            from.iter()
                .any(|h| (p.x - h.x).abs().max((p.z - h.z).abs()) < CLEARANCE)
        })
        .collect()
}
