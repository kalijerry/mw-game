//! 纯底座林木自然生长规则：覆盖全部 12 种基础树苗与 2×2 双格粗干形态。
//!
//! 只依赖 `mw-world` 注册表与 64 位整数坐标 [`Coord`]，零 `mw-worldgen` 与零墙钟依赖。

use crate::cells::{Cells, Pos};
use crate::growth::{has_growth_light, is_tree_soil};
use crate::random_tick::{mix64, pos_hash};
use mw_world::{coord, BlockId, BlockPos, BlockRegistry, Coord, AIR};

/// `(树苗方块名, 原木方块名, 树叶方块名, 默认树干高, 允许 2×2 粗干, 形态代码)`。
/// 形态：0=圆冠, 1=锥冠, 2=细高, 3=高冠, 4=棕榈伞冠, 5=大伞冠, 6=树脂圆冠。
pub const SAPLING_SPECS: [(&str, &str, &str, u8, bool, u8); 12] = [
    ("base:sapling_oak", "base:log", "base:leaves", 5, true, 0),
    (
        "base:sapling_birch",
        "base:log_birch",
        "base:leaves_birch",
        6,
        false,
        2,
    ),
    (
        "base:sapling_pine",
        "base:log_pine",
        "base:leaves_pine",
        7,
        true,
        1,
    ),
    (
        "base:sapling_steam",
        "base:log_steam",
        "base:leaves_steam",
        9,
        true,
        3,
    ),
    (
        "base:sapling_resin",
        "base:log",
        "base:leaves_resin",
        5,
        false,
        6,
    ),
    (
        "base:sapling_nut",
        "base:log_nut",
        "base:leaves_nut",
        5,
        false,
        0,
    ),
    (
        "base:sapling_citrus",
        "base:log_citrus",
        "base:leaves_citrus",
        4,
        false,
        0,
    ),
    (
        "base:sapling_maple",
        "base:log_maple",
        "base:leaves_maple",
        5,
        false,
        5,
    ),
    (
        "base:sapling_giant",
        "base:log_giant",
        "base:leaves_giant",
        10,
        true,
        1,
    ),
    (
        "base:sapling_fruit",
        "base:log_fruit",
        "base:leaves_fruit",
        4,
        false,
        0,
    ),
    (
        "base:sapling_frost",
        "base:log_frost",
        "base:leaves_frost",
        6,
        false,
        1,
    ),
    (
        "base:sapling_palm",
        "base:log_palm",
        "base:leaves_palm",
        6,
        false,
        4,
    ),
];

/// 按树苗方块名查找规格。
pub fn sapling_spec(
    name: &str,
) -> Option<&'static (&'static str, &'static str, &'static str, u8, bool, u8)> {
    SAPLING_SPECS.iter().find(|s| s.0 == name)
}

/// 若 `pos` 是某块 2×2 同种树苗的任意一角，返回其西南最小角 `(min_x, y, min_z)`。
fn find_thick_base(cells: &Cells<'_>, pos: BlockPos, sapling_id: BlockId) -> Option<BlockPos> {
    for ox in [-1i32, 0] {
        for oz in [-1i32, 0] {
            let base = BlockPos::new(
                pos.x.saturating_add(coord(ox)),
                pos.y,
                pos.z.saturating_add(coord(oz)),
            );
            let all_match = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .into_iter()
                .all(|(dx, dz)| {
                    let p = BlockPos::new(
                        base.x.saturating_add(coord(dx)),
                        base.y,
                        base.z.saturating_add(coord(dz)),
                    );
                    cells.block(p) == Some(sapling_id)
                });
            if all_match {
                return Some(base);
            }
        }
    }
    None
}

fn is_open_for_tree(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    if id == AIR {
        return true;
    }
    reg.def(id)
        .is_some_and(|d| d.name.starts_with("base:leaves") || d.name.starts_with("base:sapling_"))
}

fn crown_layers(kind: u8, wide: bool) -> &'static [(i32, i32)] {
    if wide {
        return match kind {
            1 => &[
                (-6, 2),
                (-5, 3),
                (-4, 1),
                (-3, 3),
                (-2, 2),
                (-1, 2),
                (0, 2),
                (1, 1),
                (2, 0),
            ],
            _ => &[(-2, 2), (-1, 3), (0, 3), (1, 2), (2, 1)],
        };
    }
    match kind {
        1 => &[(-4, 2), (-3, 2), (-2, 1), (-1, 2), (0, 1), (1, 0)],
        2 => &[(-3, 1), (-2, 2), (-1, 2), (0, 1), (1, 1), (2, 0)],
        3 => &[(-3, 2), (-2, 3), (-1, 3), (0, 2), (1, 1)],
        4 => &[(-1, 2), (0, 3), (1, 1)],
        5 => &[(-1, 3), (0, 3), (1, 2), (2, 1)],
        _ => &[(-2, 2), (-1, 2), (0, 1), (1, 1)],
    }
}

fn covers(width: i32, radius: i32, dx: i32, dz: i32) -> bool {
    let ex = (-dx).max(dx - (width - 1)).max(0);
    let ez = (-dz).max(dz - (width - 1)).max(0);
    radius < 2 || ex * ex + ez * ez <= radius * radius + radius / 2
}

/// 尝试将 `pos` 处的树苗长成对应树形，返回拟议写入的 `(位置, 方块)` 列表；条件不足返回 `None`。
pub(crate) fn plan_tree_growth(
    cells: &Cells<'_>,
    pos: BlockPos,
    seed: u64,
    salt: u64,
) -> Option<Vec<(Pos, BlockId)>> {
    let reg = cells.reg();
    let sapling_id = cells.block(pos)?;
    let name = reg.def(sapling_id)?.name.as_str();
    let &(_, log_name, leaf_name, base_h, allow_thick, kind) = sapling_spec(name)?;
    let log_id = reg.lookup(log_name)?;
    let leaf_id = reg.lookup(leaf_name)?;
    let resin_id = (kind == 6).then(|| reg.lookup("base:log_resin")).flatten();

    if !has_growth_light(cells, pos, 9) {
        return None;
    }

    let thick_base = if allow_thick {
        find_thick_base(cells, pos, sapling_id)
    } else {
        None
    };
    let (origin, width) = match thick_base {
        Some(base) => (base, 2i32),
        None => (pos, 1i32),
    };

    // 校验所有树干底部的土壤条件。
    for dz in 0..width {
        for dx in 0..width {
            let under = BlockPos::new(
                origin.x.saturating_add(coord(dx)),
                origin.y.saturating_sub(1),
                origin.z.saturating_add(coord(dz)),
            );
            let soil = cells.block(under)?;
            if !is_tree_soil(reg, soil) {
                return None;
            }
        }
    }

    let h = mix64(pos_hash([origin.x, origin.y, origin.z]) ^ seed ^ mix64(salt));
    let extra = (h % 3) as i32;
    let trunk_h = i32::from(base_h) + extra + if width == 2 { 4 } else { 0 };
    let top_y = origin.y.saturating_add(coord(trunk_h - 1));

    let mut edits = Vec::new();
    // 先检查并收集树干格。
    for dy in 0..trunk_h {
        let y = origin.y.saturating_add(coord(dy));
        for dz in 0..width {
            for dx in 0..width {
                let p = BlockPos::new(
                    origin.x.saturating_add(coord(dx)),
                    y,
                    origin.z.saturating_add(coord(dz)),
                );
                let cur = cells.block(p)?;
                if dy > 0 && !is_open_for_tree(reg, cur) {
                    return None;
                }
                let block = if dy == 1 && dx == 0 && dz == 0 {
                    resin_id.unwrap_or(log_id)
                } else {
                    log_id
                };
                edits.push(([p.x, p.y, p.z], block));
            }
        }
    }

    // 收集树冠格（只覆盖空气，不破坏其他实体方块）。
    let max_y_check = origin.y.saturating_add(coord(trunk_h + 2));
    if max_y_check < origin.y {
        return None;
    }
    for &(dy, radius) in crown_layers(kind, width == 2) {
        let y: Coord = top_y.saturating_add(coord(dy));
        for dz in -radius..radius + width {
            for dx in -radius..radius + width {
                if !covers(width, radius, dx, dz) {
                    continue;
                }
                let p = BlockPos::new(
                    origin.x.saturating_add(coord(dx)),
                    y,
                    origin.z.saturating_add(coord(dz)),
                );
                let at = [p.x, p.y, p.z];
                if edits.iter().any(|(e, _)| *e == at) {
                    continue;
                }
                if cells.block(p) == Some(AIR) {
                    edits.push((at, leaf_id));
                }
            }
        }
    }
    Some(edits)
}

/// 在 `cells` 上执行树苗生长并写入拟议变化，返回是否成功成树。
pub(crate) fn grow_sapling(cells: &mut Cells<'_>, pos: BlockPos, seed: u64, salt: u64) -> bool {
    let Some(edits) = plan_tree_growth(cells, pos, seed, salt) else {
        return false;
    };
    for (p, id) in edits {
        cells.set(BlockPos::new(p[0], p[1], p[2]), id);
    }
    true
}
