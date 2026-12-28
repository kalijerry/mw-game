//! 钢板方块：哪些是钢板、条带朝哪、板面朝哪。
//!
//! 放置时只决定铺设方向（状态族按点击面取轴向，顺着接出去的方向铺）。板面朝向按它在
//! 船上的位置推出来：和同向钢板连成面的、露在外面的那一侧优先。

use super::{family, Catalog};
use crate::heading::Heading;
use mw_armor::{CellInput, LocalCell, StripAxis};
use mw_physics::{default_armor_material, MaterialId};
use mw_vehicle::{Cell3, DIRS};
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::BTreeMap;

/// 四种钢板的族名：铁、钢两种料，铆接、焊接两种接法。
pub const HULL_PLATES: [&str; 4] = [
    "base:iron_hull_riveted",
    "base:iron_hull_welded",
    "base:steel_hull_riveted",
    "base:steel_hull_welded",
];

/// 是钢板的话返回族名和铺设方向。轴向族依次是沿 y、x、z。
pub(super) fn plate(
    registry: &dyn BlockRegistry,
    id: BlockId,
) -> Option<(&'static str, StripAxis)> {
    let def = registry.def(id)?;
    let name = family(registry, def);
    let found = *HULL_PLATES.iter().find(|p| **p == name)?;
    let index = def.state.map_or(0, |s| id.0.saturating_sub(s.first.0));
    let axis = [StripAxis::Y, StripAxis::X, StripAxis::Z];
    Some((found, *axis.get(index as usize)?))
}

impl Catalog {
    /// 是钢板的话返回族名和空间坐标里的铺设方向。
    #[must_use]
    pub fn hull_plate(&self, id: BlockId) -> Option<(&'static str, StripAxis)> {
        self.plates.get(&id).copied()
    }

    /// 一辆载具上全部钢板的装甲输入，格子和方向都换到物理坐标，按格子排好。
    #[must_use]
    pub fn hull_layout(
        &self,
        cells: impl Iterator<Item = (BlockPos, BlockId)>,
        heading: Heading,
    ) -> Vec<CellInput> {
        let mut filled = BTreeMap::new();
        for (p, block) in cells {
            if self.cell(block).is_some() {
                let at = heading.turn(crate::ground::cell(p));
                filled.insert(
                    at,
                    self.hull_plate(block).map(|(n, a)| (n, turn(a, heading))),
                );
            }
        }
        let inputs = filled.iter().filter_map(|(&cell, plate)| {
            let (name, axis) = (*plate)?;
            Some(CellInput {
                cell,
                material: MaterialId(name.to_owned()),
                axis,
                plate_normal: facing(&filled, cell, axis),
                thickness: 1.0,
                armor_def: default_armor_material(name)?,
            })
        });
        inputs.collect()
    }
}

/// 转直角以后水平的两个轴互换。
fn turn(axis: StripAxis, heading: Heading) -> StripAxis {
    let swaps = matches!(heading, Heading::East | Heading::West);
    match axis {
        StripAxis::X if swaps => StripAxis::Z,
        StripAxis::Z if swaps => StripAxis::X,
        other => other,
    }
}

/// 板面朝哪根轴。法线一律取正向：同一面墙上朝向相反的法线之间不会有接缝。
fn facing(
    filled: &BTreeMap<Cell3, Option<(&str, StripAxis)>>,
    cell: LocalCell,
    axis: StripAxis,
) -> [i8; 3] {
    let beside = |d: Cell3| [0, 1, 2].map(|i| cell[i] + d[i]);
    let score = |normal: usize| {
        let across = 3 - normal - axis.index();
        let mut score = 0;
        for d in DIRS {
            let n = beside(d);
            let joins = filled.get(&n).copied().flatten();
            if d[across] != 0 && joins.is_some_and(|(_, a)| a == axis) {
                score += 2;
            }
            if d[normal] != 0 && !filled.contains_key(&n) {
                score += 1;
            }
        }
        score
    };
    // 分数一样时甲板优先，再是左右舷。
    let options = [1, 0, 2].into_iter().filter(|&n| n != axis.index());
    let mut best = (0, -1);
    for n in options {
        let s = score(n);
        if s > best.1 {
            best = (n, s);
        }
    }
    let mut normal = [0; 3];
    normal[best.0] = 1;
    normal
}
