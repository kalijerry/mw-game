//! 载具里水灌不进来的那些格子：画面和准星照它避开船外的水。
mod map;

use crate::ground::cell;
use crate::Catalog;
use mw_space_store::Space;
use mw_vehicle::{rooms, Grid, DIRS};
use std::collections::BTreeSet;

pub use map::DryMap;

/// 没进水时是干的格子，载具自己的坐标，升序。
///
/// 包括水密舱室里的空格，以及舱里被这些空格和船壳围住的机器：它们的造型常常占不满一格。
/// 碰得到船外的格子不算。用时和包围盒的体积成正比；方块常变的地方用 [`DryMap`]。
#[must_use]
pub fn dry_cells(space: &Space, catalog: &Catalog) -> Vec<[i32; 3]> {
    let mut entries = Vec::new();
    let mut solid = BTreeSet::new();
    for (p, block) in space.cells() {
        if let Some(c) = catalog.cell(block) {
            let at = cell(p);
            entries.push((at, c));
            solid.insert(at);
        }
    }
    let grid = Grid::from_cells(entries);
    let mut dry: BTreeSet<_> = rooms(&grid).into_iter().flat_map(|r| r.cells).collect();
    let around = |c: [i32; 3]| DIRS.map(|d| [c[0] + d[0], c[1] + d[1], c[2] + d[2]]);
    let enclosed = |c: &&[i32; 3]| {
        let near = around(**c);
        near.iter().any(|n| dry.contains(n))
            && near.iter().all(|n| dry.contains(n) || solid.contains(n))
    };
    let fittings: Vec<_> = solid.iter().filter(enclosed).copied().collect();
    dry.extend(fittings);
    dry.into_iter().collect()
}
