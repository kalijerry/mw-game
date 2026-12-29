//! 活塞规则辅助：不可推动列表、粘性判定、64 位坐标查询与玩家位移计算。

use mw_circuit::{offset_cell_checked, piston_face_from_block_name, Cell, StickyKind, FACES};
use mw_coord::Coord;
use mw_sandbox::signal_names::{
    is_honey_block, is_moving_block, is_piston_body, is_piston_head, is_slime_block,
    PISTON_HEAD_BLOCK,
};
use mw_world::{
    BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, LocalPos, CHUNK_SIZE, UNBREAKABLE,
};
use std::collections::{BTreeMap, BTreeSet};

/// 活塞伸出状态存档域名（仅在存在伸出活塞时写入）。
pub(in crate::authority) const PISTON_DOMAIN: &str = "authority-pistons";
/// 仅用于画面插值与诊断的近期动作记录上限。
pub(super) const MAX_MOTION_LOG: usize = 128;
/// 未加载区块的哨兵方块编号（不可推动）。
pub(super) const UNLOADED_ID: u32 = u32::MAX;
/// 玩家碰撞半宽与站立高度（格）。
const HALF_W: f64 = 0.3;
const STAND_H: f64 = 1.8;

pub(super) fn sticky_kind_of(name: &str) -> StickyKind {
    if is_slime_block(name) {
        StickyKind::Slime
    } else if is_honey_block(name) {
        StickyKind::Honey
    } else {
        StickyKind::None
    }
}

pub(super) fn piston_head_name(face: usize) -> Option<String> {
    let suffix = match face {
        0 => ":east",
        1 => ":west",
        2 => ":up",
        3 => ":down",
        4 => ":south",
        5 => "",
        _ => return None,
    };
    Some(format!("{PISTON_HEAD_BLOCK}{suffix}"))
}

pub(super) fn is_immovable_name(name: &str) -> bool {
    is_piston_head(name)
        || is_moving_block(name)
        || matches!(
            name,
            "base:obsidian"
                | "base:bedrock"
                | "base:cinder_portal"
                | "base:sanctum_portal"
                | "base:return_portal"
                | "base:sanctum_pedestal_lit"
                | "base:sanctum_crystal"
                | "base:lattice_cell"
        )
}

pub(super) fn block_at(
    chunks: &BTreeMap<ChunkPos, Chunk>,
    overlay: &BTreeMap<Cell, BlockId>,
    cell: Cell,
) -> Option<BlockId> {
    if let Some(&id) = overlay.get(&cell) {
        return Some(id);
    }
    let pos = BlockPos::new(cell[0], cell[1], cell[2]);
    let chunk = chunks.get(&pos.chunk())?;
    let local = LocalPos::new(
        cell[0].rem_euclid(Coord::from(CHUNK_SIZE)) as u8,
        cell[1].rem_euclid(Coord::from(CHUNK_SIZE)) as u8,
        cell[2].rem_euclid(Coord::from(CHUNK_SIZE)) as u8,
    );
    Some(chunk.get(local))
}

pub(super) fn name_of(names: &[String], id: BlockId) -> &str {
    names.get(id.0 as usize).map_or("", String::as_str)
}

pub(super) fn is_extended_at(
    origin: Cell,
    face: usize,
    chunks: &BTreeMap<ChunkPos, Chunk>,
    overlay: &BTreeMap<Cell, BlockId>,
    names: &[String],
    fallback: &BTreeSet<Cell>,
) -> bool {
    let Some(head) = offset_cell_checked(origin, face) else {
        return fallback.contains(&origin);
    };
    let Some(id) = block_at(chunks, overlay, head) else {
        return fallback.contains(&origin);
    };
    let name = name_of(names, id);
    is_piston_head(name) && piston_face_from_block_name(name) == Some(face)
}

pub(super) fn query_id(
    chunks: &BTreeMap<ChunkPos, Chunk>,
    overlay: &BTreeMap<Cell, BlockId>,
    names: &[String],
    reg: &dyn BlockRegistry,
    cell: Cell,
) -> Option<u32> {
    let Some(id) = block_at(chunks, overlay, cell) else {
        return Some(UNLOADED_ID);
    };
    if id.0 == 0 {
        return None;
    }
    let name = name_of(names, id);
    let liquid = reg.lookup(name).is_some_and(|rid| reg.is_liquid(rid));
    if liquid {
        return None;
    }
    Some(id.0)
}

pub(super) fn is_movable_block(
    cell: Cell,
    id: u32,
    chunks: &BTreeMap<ChunkPos, Chunk>,
    overlay: &BTreeMap<Cell, BlockId>,
    names: &[String],
    reg: &dyn BlockRegistry,
    extended: &BTreeSet<Cell>,
) -> bool {
    if id == UNLOADED_ID {
        return false;
    }
    let name = name_of(names, BlockId(id));
    if name.is_empty() || is_immovable_name(name) {
        return false;
    }
    if let Some(def) = reg.lookup(name).and_then(|rid| reg.def(rid)) {
        if def.break_ms == UNBREAKABLE || def.body.is_some() {
            return false;
        }
    }
    if is_piston_body(name) {
        if let Some(face) = piston_face_from_block_name(name) {
            if is_extended_at(cell, face, chunks, overlay, names, extended) {
                return false;
            }
        }
    }
    true
}

pub(super) fn is_movable_id_only(id: u32, names: &[String], reg: &dyn BlockRegistry) -> bool {
    if id == UNLOADED_ID {
        return false;
    }
    let name = name_of(names, BlockId(id));
    if name.is_empty() || is_immovable_name(name) {
        return false;
    }
    if let Some(def) = reg.lookup(name).and_then(|rid| reg.def(rid)) {
        if def.break_ms == UNBREAKABLE || def.body.is_some() {
            return false;
        }
    }
    true
}

fn overlaps_box(feet: [f64; 3], cell: Cell) -> bool {
    let [cx, cy, cz] = cell.map(|v| v as f64);
    feet[0] + HALF_W > cx
        && feet[0] - HALF_W < cx + 1.0
        && feet[1] + STAND_H > cy
        && feet[1] < cy + 1.0
        && feet[2] + HALF_W > cz
        && feet[2] - HALF_W < cz + 1.0
}

fn standing_on(feet: [f64; 3], cell: Cell) -> bool {
    let [cx, cy, cz] = cell.map(|v| v as f64);
    (feet[1] - (cy + 1.0)).abs() <= 0.08
        && feet[0] + HALF_W > cx
        && feet[0] - HALF_W < cx + 1.0
        && feet[2] + HALF_W > cz
        && feet[2] - HALF_W < cz + 1.0
}

/// 若玩家与移动目标格重叠或站在移动中的粘液/蜂蜜块/横移块上，返回应施加的位移及是否触发粘液弹射。
pub(super) fn player_displacement(
    feet: [f64; 3],
    face: usize,
    extending: bool,
    head: Cell,
    moves: &[(Cell, Cell, u32)],
    names: &[String],
) -> Option<([f64; 3], bool)> {
    let &raw = FACES.get(face)?;
    let dir = if extending {
        raw
    } else {
        [-raw[0], -raw[1], -raw[2]]
    };
    let delta = dir.map(|v| v as f64);
    let mut hit = extending && overlaps_box(feet, head);
    let mut carry = false;
    let mut slime_launch = false;

    for &(from, to, block_id) in moves {
        let name = name_of(names, BlockId(block_id));
        if overlaps_box(feet, to) {
            hit = true;
            if dir[1] > 0 && is_slime_block(name) {
                slime_launch = true;
            }
        }
        if standing_on(feet, from) && (is_slime_block(name) || is_honey_block(name) || dir[1] == 0)
        {
            carry = true;
            if dir[1] > 0 && is_slime_block(name) {
                slime_launch = true;
            }
        }
    }
    (hit || carry).then_some((delta, slime_launch))
}
