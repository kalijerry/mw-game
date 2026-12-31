//! 纯底座骨粉催熟规则：作物、树苗、花草、草地/苔藓扩散、发光浆果与树干木耳放大。

use crate::cells::{Cells, PhysicsRead, Pos};
use crate::growth::{
    is_water, parse_crop_stage, MAX_BAMBOO_HEIGHT, MAX_KELP_HEIGHT, MAX_STACK_SHORT,
};
use crate::growth_trees::grow_sapling;
use crate::random_tick::{mix64, pos_hash};
use mw_world::{coord, BlockId, BlockPos, AIR};

/// 对 `pos` 施用一次骨粉：若生效则返回拟议的 `(位置, 方块)` 修改列表；不可催熟返回 `None`。
pub fn apply_bone_meal(
    view: &dyn PhysicsRead,
    pos: Pos,
    seed: u64,
    salt: u64,
) -> Option<Vec<(Pos, BlockId)>> {
    let mut cells = Cells::new(view);
    let bp = BlockPos::new(pos[0], pos[1], pos[2]);
    let cur = cells.block(bp)?;
    let reg = view.registry();
    let name = reg.def(cur)?.name.clone();
    let roll = mix64(pos_hash(pos) ^ seed ^ mix64(salt));

    let changed = if name.starts_with("base:sapling_") {
        grow_sapling(&mut cells, bp, seed, salt)
    } else if let Some((crop, stage)) = parse_crop_stage(&name) {
        boost_crop(&mut cells, bp, crop, stage, roll)
    } else {
        match name.as_str() {
            "base:wild_berry_bush_picked" => reg
                .lookup("base:wild_berry_bush")
                .is_some_and(|b| cells.set(bp, b)),
            "base:glow_berry_vine" => reg
                .lookup("base:glow_berry_vine_lit")
                .is_some_and(|b| cells.set(bp, b)),
            "base:trunk_fungus" => reg
                .lookup("base:trunk_fungus_large")
                .is_some_and(|b| cells.set(bp, b)),
            "base:flora_kelp" => boost_kelp(&mut cells, bp),
            "base:grass" => spread_grass_flora(&mut cells, bp, roll),
            "base:moss_block" => spread_moss(&mut cells, bp, roll),
            "base:cactus" => boost_vertical(&mut cells, bp, "base:cactus", MAX_STACK_SHORT, 1),
            _ => false,
        }
    };
    if !changed {
        return None;
    }
    let sets = cells.into_sets();
    (!sets.is_empty()).then_some(sets)
}

fn boost_crop(cells: &mut Cells<'_>, pos: BlockPos, crop: &str, stage: u8, roll: u64) -> bool {
    let reg = cells.reg();
    match crop {
        "cane" => boost_vertical(cells, pos, "base:crop_cane_s4", MAX_STACK_SHORT, 1),
        "bamboo" => boost_vertical(cells, pos, "base:crop_bamboo_s4", MAX_BAMBOO_HEIGHT, 2),
        _ if stage < 4 => {
            let next = (stage + 1 + u8::from(roll & 1 == 0)).min(4);
            reg.lookup(&format!("base:crop_{crop}_s{next}"))
                .is_some_and(|id| cells.set(pos, id))
        }
        "pumpkin" | "melon" => {
            let Some(fruit) = reg.lookup(&format!("base:{crop}")) else {
                return false;
            };
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let t = BlockPos::new(
                    pos.x.saturating_add(coord(dx)),
                    pos.y,
                    pos.z.saturating_add(coord(dz)),
                );
                if cells.block(t) == Some(AIR) {
                    return cells.set(t, fruit);
                }
            }
            false
        }
        _ => false,
    }
}

fn boost_vertical(
    cells: &mut Cells<'_>,
    pos: BlockPos,
    block_name: &str,
    max_height: i32,
    grow_n: i32,
) -> bool {
    let reg = cells.reg();
    let Some(id) = reg.lookup(block_name) else {
        return false;
    };
    let stem_prefix = block_name.strip_suffix("_s4").unwrap_or(block_name);
    let mut base = pos;
    while base.y > pos.y.saturating_sub(coord(max_height)) {
        let down = BlockPos::new(base.x, base.y.saturating_sub(1), base.z);
        let same = cells
            .block(down)
            .and_then(|b| reg.def(b))
            .is_some_and(|d| d.name.starts_with(stem_prefix));
        if same {
            base = down;
        } else {
            break;
        }
    }
    let mut top = base;
    let mut height = 1;
    while height < max_height {
        let up = BlockPos::new(top.x, top.y.saturating_add(1), top.z);
        let same = cells
            .block(up)
            .and_then(|b| reg.def(b))
            .is_some_and(|d| d.name.starts_with(stem_prefix));
        if same {
            top = up;
            height += 1;
        } else {
            break;
        }
    }
    let mut grew = false;
    for _ in 0..grow_n {
        if height >= max_height {
            break;
        }
        let up = BlockPos::new(top.x, top.y.saturating_add(1), top.z);
        if cells.block(up) != Some(AIR) {
            break;
        }
        grew |= cells.set(up, id);
        top = up;
        height += 1;
    }
    grew
}

fn boost_kelp(cells: &mut Cells<'_>, pos: BlockPos) -> bool {
    let reg = cells.reg();
    let Some(kelp) = reg.lookup("base:flora_kelp") else {
        return false;
    };
    let mut base = pos;
    for _ in 0..MAX_KELP_HEIGHT {
        let down = BlockPos::new(base.x, base.y.saturating_sub(1), base.z);
        if cells.block(down) == Some(kelp) {
            base = down;
        } else {
            break;
        }
    }
    let mut top = base;
    let mut height = 1;
    while height < MAX_KELP_HEIGHT {
        let up = BlockPos::new(top.x, top.y.saturating_add(1), top.z);
        if cells.block(up) == Some(kelp) {
            top = up;
            height += 1;
        } else {
            break;
        }
    }
    let mut grew = false;
    for _ in 0..2 {
        if height >= MAX_KELP_HEIGHT {
            break;
        }
        let up = BlockPos::new(top.x, top.y.saturating_add(1), top.z);
        if cells.block(up).is_some_and(|b| is_water(reg, b)) {
            grew |= cells.set(up, kelp);
            top = up;
            height += 1;
        } else {
            break;
        }
    }
    grew
}

fn spread_grass_flora(cells: &mut Cells<'_>, pos: BlockPos, roll: u64) -> bool {
    let reg = cells.reg();
    let grass = reg.lookup("base:grass");
    let options: Vec<BlockId> = [
        "base:grass_tuft",
        "base:tall_grass",
        "base:bloom_gold",
        "base:flower_blue",
        "base:flower_white",
        "base:flower_red",
    ]
    .into_iter()
    .filter_map(|n| reg.lookup(n))
    .collect();
    if options.is_empty() {
        return false;
    }
    let mut grew = false;
    for dz in -2..=2i32 {
        for dx in -2..=2i32 {
            let h = mix64(
                roll ^ u64::from((dx + 2) as u32)
                    .wrapping_mul(31)
                    .wrapping_add(u64::from((dz + 2) as u32)),
            );
            if h % 3 != 0 && !(dx == 0 && dz == 0) {
                continue;
            }
            let floor = BlockPos::new(
                pos.x.saturating_add(coord(dx)),
                pos.y,
                pos.z.saturating_add(coord(dz)),
            );
            let above = BlockPos::new(floor.x, floor.y.saturating_add(1), floor.z);
            if grass.is_some() && cells.block(floor) == grass && cells.block(above) == Some(AIR) {
                let pick = if h % 5 == 0 {
                    options[(h as usize) % options.len()]
                } else {
                    options[0]
                };
                grew |= cells.set(above, pick);
            }
        }
    }
    grew
}

fn spread_moss(cells: &mut Cells<'_>, pos: BlockPos, roll: u64) -> bool {
    let reg = cells.reg();
    let Some(moss) = reg.lookup("base:moss_block") else {
        return false;
    };
    let tuft = reg
        .lookup("base:cave_moss")
        .or_else(|| reg.lookup("base:grass_tuft"));
    let mut grew = false;
    for dz in -2..=2i32 {
        for dx in -2..=2i32 {
            let h = mix64(roll ^ (((dx + 3) as u64) * 17) ^ (((dz + 3) as u64) * 97));
            if dx.abs() + dz.abs() > 3 || (dx == 0 && dz == 0 && h % 2 == 0) {
                continue;
            }
            let p = BlockPos::new(
                pos.x.saturating_add(coord(dx)),
                pos.y,
                pos.z.saturating_add(coord(dz)),
            );
            let convertible = cells.block(p).and_then(|b| reg.def(b)).is_some_and(|d| {
                matches!(
                    d.name.as_str(),
                    "base:dirt" | "base:grass" | "base:stone" | "base:cobble" | "base:moss_stone"
                )
            });
            if convertible {
                grew |= cells.set(p, moss);
                let above = BlockPos::new(p.x, p.y.saturating_add(1), p.z);
                if let Some(cover) = tuft.filter(|_| h % 3 == 0 && cells.block(above) == Some(AIR))
                {
                    grew |= cells.set(above, cover);
                }
            }
        }
    }
    grew
}
