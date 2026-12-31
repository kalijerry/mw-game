//! 野生与特殊植物自然生长：仙人掌、海带、甜浆果丛、发光浆果垂藤、晶簇与树干木耳。

use crate::cells::Cells;
use crate::growth::{
    has_growth_light, is_tree_soil, is_water, MAX_GLOW_VINE_HEIGHT, MAX_KELP_HEIGHT,
    MAX_STACK_SHORT, MIN_GROWTH_LIGHT,
};
use crate::random_tick::mix64;
use mw_world::{coord, BlockPos, AIR};

/// 成熟瓜果藤在邻近空地上结出对应瓜果方块。
pub(crate) fn grow_fruit(cells: &mut Cells<'_>, pos: BlockPos, fruit_name: &str, roll: u64) {
    let reg = cells.reg();
    let Some(fruit) = reg.lookup(fruit_name) else {
        return;
    };
    let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    if dirs.iter().any(|&(dx, dz)| {
        let n = BlockPos::new(
            pos.x.saturating_add(coord(dx)),
            pos.y,
            pos.z.saturating_add(coord(dz)),
        );
        cells.block(n) == Some(fruit)
    }) {
        return;
    }
    let (dx, dz) = dirs[(roll as usize) % 4];
    let target = BlockPos::new(
        pos.x.saturating_add(coord(dx)),
        pos.y,
        pos.z.saturating_add(coord(dz)),
    );
    let floor = BlockPos::new(target.x, target.y.saturating_sub(1), target.z);
    let soil_ok = cells.block(floor).is_some_and(|b| {
        is_tree_soil(reg, b) || reg.def(b).is_some_and(|d| d.name == "base:farmland")
    });
    if soil_ok && cells.block(target) == Some(AIR) {
        cells.set(target, fruit);
    }
}

/// 草皮与菌丝受光蔓延到邻近泥土，被实体不透明方块压住时退化回泥土。
pub(crate) fn spread_surface(cells: &mut Cells<'_>, pos: BlockPos, name: &str, roll: u64) {
    let reg = cells.reg();
    let above = BlockPos::new(pos.x, pos.y.saturating_add(1), pos.z);
    if cells
        .block(above)
        .and_then(|b| reg.def(b))
        .is_some_and(|d| d.opaque && d.solid)
    {
        if let Some(dirt) = reg.lookup("base:dirt") {
            cells.set(pos, dirt);
        }
        return;
    }
    if !has_growth_light(cells, pos, MIN_GROWTH_LIGHT) {
        return;
    }
    let (Some(self_id), Some(dirt_id)) = (reg.lookup(name), reg.lookup("base:dirt")) else {
        return;
    };
    for i in 0..4u64 {
        let h = mix64(roll ^ i.wrapping_mul(0x94D0_49BB_1331_11EB));
        let dx = ((h % 3) as i32) - 1;
        let dy = (((h >> 8) % 5) as i32) - 3;
        let dz = (((h >> 16) % 3) as i32) - 1;
        let t = BlockPos::new(
            pos.x.saturating_add(coord(dx)),
            pos.y.saturating_add(coord(dy)),
            pos.z.saturating_add(coord(dz)),
        );
        if cells.block(t) != Some(dirt_id) {
            continue;
        }
        let ta = BlockPos::new(t.x, t.y.saturating_add(1), t.z);
        let clear = cells
            .block(ta)
            .and_then(|b| reg.def(b))
            .is_some_and(|d| !d.opaque && !d.liquid);
        if clear && has_growth_light(cells, t, 4) {
            cells.set(t, self_id);
        }
    }
}

/// 统计自 `pos` 沿垂直方向 `dir`（`-1` 向下 / `+1` 向上）连续匹配 `matches` 的长度（含自身，上限 `cap`）。
fn column_length(
    cells: &Cells<'_>,
    pos: BlockPos,
    dir: i32,
    matches: impl Fn(&str) -> bool,
    cap: i32,
) -> i32 {
    let reg = cells.reg();
    let mut h = 1;
    for dy in 1..cap {
        let step = coord(dy.saturating_mul(dir));
        let neighbor = BlockPos::new(pos.x, pos.y.saturating_add(step), pos.z);
        let ok = cells
            .block(neighbor)
            .and_then(|b| reg.def(b))
            .is_some_and(|d| matches(&d.name));
        if ok {
            h += 1;
        } else {
            break;
        }
    }
    h
}

/// 统计自 `pos` 向下连续匹配 `matches` 的柱高（含自身，上限 `cap`）。
pub(crate) fn stack_height(
    cells: &Cells<'_>,
    pos: BlockPos,
    matches: impl Fn(&str) -> bool,
    cap: i32,
) -> i32 {
    column_length(cells, pos, -1, matches, cap)
}

/// 洞穴晶簇最大自然向上增生高度。
const MAX_CRYSTAL_HEIGHT: i32 = 3;

/// 在随机刻中推进仙人掌、海带、甜浆果、发光浆果垂藤、晶簇与树干木耳。
pub(crate) fn tick_wild_plant(cells: &mut Cells<'_>, pos: BlockPos, name: &str, roll: u64) {
    let reg = cells.reg();
    let above = BlockPos::new(pos.x, pos.y.saturating_add(1), pos.z);
    let below = BlockPos::new(pos.x, pos.y.saturating_sub(1), pos.z);
    match name {
        "base:cactus" => {
            let h = stack_height(cells, pos, |n| n == "base:cactus", MAX_STACK_SHORT);
            let clear = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .all(|(dx, dz)| {
                    let n = BlockPos::new(
                        above.x.saturating_add(coord(dx)),
                        above.y,
                        above.z.saturating_add(coord(dz)),
                    );
                    cells.block(n) == Some(AIR)
                });
            if h < MAX_STACK_SHORT && cells.block(above) == Some(AIR) && clear {
                if let Some(cactus) = reg.lookup("base:cactus") {
                    cells.set(above, cactus);
                }
            }
        }
        "base:flora_kelp" => {
            let h = stack_height(cells, pos, |n| n == "base:flora_kelp", MAX_KELP_HEIGHT);
            if h < MAX_KELP_HEIGHT
                && cells.block(above).is_some_and(|b| is_water(reg, b))
                && roll % 3 == 0
            {
                if let Some(kelp) = reg.lookup("base:flora_kelp") {
                    cells.set(above, kelp);
                }
            }
        }
        "base:wild_berry_bush_picked"
            if has_growth_light(cells, pos, MIN_GROWTH_LIGHT) && roll % 4 == 0 =>
        {
            if let Some(bush) = reg.lookup("base:wild_berry_bush") {
                cells.set(pos, bush);
            }
        }
        "base:glow_berry_vine" => {
            if roll % 3 == 0 {
                if let Some(lit) = reg.lookup("base:glow_berry_vine_lit") {
                    cells.set(pos, lit);
                }
            } else if cells.block(below) == Some(AIR) {
                let h = column_length(
                    cells,
                    pos,
                    1,
                    |n| n == "base:glow_berry_vine" || n == "base:glow_berry_vine_lit",
                    MAX_GLOW_VINE_HEIGHT,
                );
                if h < MAX_GLOW_VINE_HEIGHT {
                    if let Some(vine) = reg.lookup("base:glow_berry_vine") {
                        cells.set(below, vine);
                    }
                }
            }
        }
        "base:cave_crystal" if roll % 8 == 0 => {
            let h = stack_height(cells, pos, |n| n == "base:cave_crystal", MAX_CRYSTAL_HEIGHT);
            if h < MAX_CRYSTAL_HEIGHT && cells.block(above) == Some(AIR) {
                if let Some(c) = reg.lookup("base:cave_crystal") {
                    cells.set(above, c);
                }
            }
        }
        "base:trunk_fungus" if roll % 6 == 0 => {
            let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
            let (dx, dz) = dirs[((roll >> 8) as usize) % 4];
            let target = BlockPos::new(
                pos.x.saturating_add(coord(dx)),
                pos.y,
                pos.z.saturating_add(coord(dz)),
            );
            let on_log = dirs.iter().any(|&(lx, lz)| {
                let adj = BlockPos::new(
                    target.x.saturating_add(coord(lx)),
                    target.y,
                    target.z.saturating_add(coord(lz)),
                );
                cells
                    .block(adj)
                    .and_then(|b| reg.def(b))
                    .is_some_and(|d| d.name.starts_with("base:log"))
            });
            if on_log && cells.block(target) == Some(AIR) {
                if let Some(f) = reg.lookup("base:trunk_fungus") {
                    cells.set(target, f);
                }
            }
        }
        _ => {}
    }
}
