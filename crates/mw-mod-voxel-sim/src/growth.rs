//! 纯底座自然生长规则：水源湿润、光照检查、作物/水生/垂直植物、菌丝草皮蔓延退化与踩踏。
//!
//! 全部使用 64 位 [`mw_world::Coord`] 与确定性整数哈希，不依赖可选玩法包。

use crate::cells::{Cells, PhysicsRead, Pos};
use crate::growth_trees::grow_sapling;
use crate::growth_wild::{grow_fruit, spread_surface, stack_height, tick_wild_plant};
use crate::random_tick::{mix64, pos_hash};
use mw_world::{coord, BlockId, BlockPos, BlockRegistry, AIR};

/// 耕地水平湿润搜索半径（格，含）。
pub const HYDRATION_RADIUS: i32 = 4;
/// 露天透光检测向上扫描的最大格数。
pub const SKY_CHECK_RANGE: i32 = 32;
/// 局部发光检测半径（曼哈顿衰减）。
pub const LIGHT_CHECK_RADIUS: i32 = 4;
/// 作物与树苗自然生长所需的最低亮度。
pub const MIN_GROWTH_LIGHT: u8 = 9;
/// 甘蔗与仙人掌的最大自然生长高度。
pub const MAX_STACK_SHORT: i32 = 3;
/// 竹子的最大自然生长高度。
pub const MAX_BAMBOO_HEIGHT: i32 = 12;
/// 海带的最大自然生长高度。
pub const MAX_KELP_HEIGHT: i32 = 16;
/// 发光浆果垂藤的最大自然下垂长度。
pub const MAX_GLOW_VINE_HEIGHT: i32 = 8;

/// 适合栽种树苗的基础土壤。
pub(crate) fn is_tree_soil(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    reg.def(id).is_some_and(|d| {
        matches!(
            d.name.as_str(),
            "base:dirt" | "base:grass" | "base:moss_block" | "base:mycelium" | "base:topsoil_loam"
        ) || d.name.starts_with("base:biome_surface_")
    })
}

/// 是否为水方块（不含熔岩）。
pub(crate) fn is_water(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    reg.def(id).is_some_and(|d| {
        d.name == "base:water"
            || d.fluid
                .and_then(|f| reg.fluid_kind(f.kind))
                .is_some_and(|f| f.name == "base:water")
    })
}

/// 判断水平 `radius`、高度偏移 `0..=1` 内是否存在已加载水源。
pub fn is_hydrated_in(cells: &dyn PhysicsRead, pos: Pos, radius: i32) -> bool {
    let reg = cells.registry();
    let r = radius.max(0);
    for dy in 0..=1i32 {
        let y = pos[1].saturating_add(coord(dy));
        for dz in -r..=r {
            let z = pos[2].saturating_add(coord(dz));
            for dx in -r..=r {
                if dx == 0 && dz == 0 && dy == 0 {
                    continue;
                }
                let p = [pos[0].saturating_add(coord(dx)), y, z];
                if cells.block(p).is_some_and(|id| is_water(reg, id)) {
                    return true;
                }
            }
        }
    }
    false
}

/// 判断耕地格 `pos` 在 4 格水平半径（高度偏移 `0..=1`）内是否湿润。
pub fn is_farmland_hydrated(cells: &dyn PhysicsRead, pos: Pos) -> bool {
    is_hydrated_in(cells, pos, HYDRATION_RADIUS)
}

/// 检查 `pos` 水平四邻同高度是否有水。
pub(crate) fn has_side_water(cells: &Cells<'_>, pos: BlockPos) -> bool {
    let reg = cells.reg();
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .any(|(dx, dz)| {
            let n = BlockPos::new(
                pos.x.saturating_add(coord(dx)),
                pos.y,
                pos.z.saturating_add(coord(dz)),
            );
            cells.block(n).is_some_and(|id| is_water(reg, id))
        })
}

/// 判断 `pos` 是否拥有至少 `min_light` 的露天或局部发光亮度。
pub(crate) fn has_growth_light(cells: &Cells<'_>, pos: BlockPos, min_light: u8) -> bool {
    let reg = cells.reg();
    let open_sky = (1..=SKY_CHECK_RANGE).all(|dy| {
        let p = BlockPos::new(pos.x, pos.y.saturating_add(coord(dy)), pos.z);
        cells
            .block(p)
            .is_none_or(|b| !reg.def(b).is_some_and(|d| d.opaque))
    });
    if open_sky {
        return true;
    }
    for dy in -LIGHT_CHECK_RADIUS..=LIGHT_CHECK_RADIUS {
        let y = pos.y.saturating_add(coord(dy));
        for dz in -LIGHT_CHECK_RADIUS..=LIGHT_CHECK_RADIUS {
            let z = pos.z.saturating_add(coord(dz));
            for dx in -LIGHT_CHECK_RADIUS..=LIGHT_CHECK_RADIUS {
                let x = pos.x.saturating_add(coord(dx));
                if let Some(b) = cells.block(BlockPos::new(x, y, z)) {
                    let dist = (dx.abs() + dy.abs() + dz.abs()) as u8;
                    if reg.emission(b).saturating_sub(dist) >= min_light {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// 解析 `base:crop_<id>_s<1..=4>`，返回 `(作物名, 阶段 1..=4)`。
pub fn parse_crop_stage(name: &str) -> Option<(&str, u8)> {
    let rest = name.strip_prefix("base:crop_")?;
    let (crop, stage_str) = rest.rsplit_once("_s")?;
    let stage = stage_str.parse::<u8>().ok()?;
    (1..=4).contains(&stage).then_some((crop, stage))
}

/// 计算玩家踩踏/跳跃落地在 `pos` 的耕地压回泥土的拟议修改（若上方有作物则一并清除）。
pub fn trample_farmland(view: &dyn PhysicsRead, pos: Pos) -> Option<Vec<(Pos, BlockId)>> {
    let reg = view.registry();
    let cur = view.block(pos)?;
    if reg.def(cur)?.name != "base:farmland" {
        return None;
    }
    let dirt = reg.lookup("base:dirt")?;
    let mut out = vec![(pos, dirt)];
    let above = [pos[0], pos[1].saturating_add(1), pos[2]];
    if let Some(b) = view.block(above) {
        if reg
            .def(b)
            .is_some_and(|d| parse_crop_stage(&d.name).is_some())
        {
            out.push((above, AIR));
        }
    }
    Some(out)
}

/// 在随机刻中处理单个方块；`skip_managed` 为真时跳过由 `farm` 可选包托管的耕地作物与树苗。
pub(crate) fn random_tick_cell(
    cells: &mut Cells<'_>,
    pos: BlockPos,
    seed: u64,
    step: u64,
    skip_managed: bool,
) {
    let reg = cells.reg();
    let Some(id) = cells.block(pos) else {
        return;
    };
    let Some(name) = reg.def(id).map(|d| d.name.clone()) else {
        return;
    };
    let roll = mix64(pos_hash([pos.x, pos.y, pos.z]) ^ seed ^ mix64(step));
    let above = BlockPos::new(pos.x, pos.y.saturating_add(1), pos.z);
    let below = BlockPos::new(pos.x, pos.y.saturating_sub(1), pos.z);

    if matches!(name.as_str(), "base:grass" | "base:mycelium") {
        spread_surface(cells, pos, &name, roll);
        return;
    }
    if name == "base:farmland" {
        let has_crop = cells
            .block(above)
            .and_then(|b| reg.def(b))
            .is_some_and(|d| parse_crop_stage(&d.name).is_some());
        if !skip_managed
            && !has_crop
            && !is_farmland_hydrated(&*cells, [pos.x, pos.y, pos.z])
            && roll % 4 == 0
        {
            if let Some(dirt) = reg.lookup("base:dirt") {
                cells.set(pos, dirt);
            }
        }
        return;
    }
    if name.starts_with("base:sapling_") {
        if !skip_managed && roll % 7 == 0 {
            grow_sapling(cells, pos, seed, step);
        }
        return;
    }
    if let Some((crop, stage)) = parse_crop_stage(&name) {
        if crop == "cane" {
            let h = stack_height(
                cells,
                pos,
                |n| n.starts_with("base:crop_cane_"),
                MAX_STACK_SHORT,
            );
            let rooted = has_side_water(cells, below)
                || cells
                    .block(below)
                    .and_then(|b| reg.def(b))
                    .is_some_and(|d| d.name.starts_with("base:crop_cane_"));
            if rooted && h < MAX_STACK_SHORT && cells.block(above) == Some(AIR) {
                if let Some(seg) = reg.lookup("base:crop_cane_s4") {
                    cells.set(above, seg);
                }
            }
            return;
        }
        if crop == "bamboo" {
            let h = stack_height(
                cells,
                pos,
                |n| n.starts_with("base:crop_bamboo_"),
                MAX_BAMBOO_HEIGHT,
            );
            if h < MAX_BAMBOO_HEIGHT && cells.block(above) == Some(AIR) && roll % 3 == 0 {
                if let Some(seg) = reg.lookup("base:crop_bamboo_s4") {
                    cells.set(above, seg);
                }
            }
            return;
        }
        if skip_managed || !has_growth_light(cells, pos, MIN_GROWTH_LIGHT) {
            return;
        }
        let wet = is_farmland_hydrated(&*cells, [below.x, below.y, below.z]);
        let grow = (wet && roll % 3 < 2) || (!wet && roll % 6 == 0);
        if stage < 4 && grow {
            if let Some(next) = reg.lookup(&format!("base:crop_{crop}_s{}", stage + 1)) {
                cells.set(pos, next);
            }
        } else if stage == 4 && matches!(crop, "pumpkin" | "melon") && roll % 3 == 0 {
            grow_fruit(cells, pos, &format!("base:{crop}"), roll >> 8);
        }
        return;
    }
    tick_wild_plant(cells, pos, &name, roll);
}
