//! 使用方块：玩家（主手或副手的方块扣 1，创造模式不扣）→ 地形（放置）。

use crate::base::player_ops::{player_part, Book};
use crate::base::tools::held_block;
use crate::base::{BasePlans, BaseViews};
use crate::Part;
use mw_mod_player::Op;
use mw_mod_terrain::{Intent as TerrainIntent, TerrainDomain};
use mw_runtime::action::{Domain, Reject};
use mw_world::Coord;

/// 面编号（0 为 +x，1 为 -x，2 为 +y，3 为 -y，4 为 +z，5 为 -z）对应的相邻格。
/// 编号无效或坐标溢出时返回 `None`，供单机与服务端共用。
pub fn face_neighbor(pos: [Coord; 3], face: u8) -> Option<[Coord; 3]> {
    let (axis, step) = match face {
        0 => (0, 1),
        1 => (0, -1),
        2 => (1, 1),
        3 => (1, -1),
        4 => (2, 1),
        5 => (2, -1),
        _ => return None,
    };
    let mut out = pos;
    out[axis] = out[axis].checked_add(step)?;
    Some(out)
}

/// 面编号对应的外法线，见模块说明。
pub(crate) fn offset(pos: [Coord; 3], face: u8) -> Result<[Coord; 3], Reject> {
    if face > 5 {
        return Err(Reject::Invalid("面编号无效"));
    }
    face_neighbor(pos, face).ok_or(Reject::Invalid("坐标越界"))
}

pub(crate) fn check_player(
    views: &BaseViews<'_>,
    player: u64,
    hand: u8,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let (_, key) = held_block(views, player, hand)?;
    if !views.creative(player) {
        if let Some(why) = views.gate.blocked(player, &key.item) {
            return Err(Reject::Invalid(why));
        }
    }
    // 创造模式放置不扣料，仍要核对手持物可放置。
    let ops = if views.creative(player) {
        Vec::new()
    } else if hand == 0 {
        vec![(Op::Take { key, count: 1 }, Book::Keep)]
    } else {
        vec![(Op::TakeOff { key, count: 1 }, Book::Keep)]
    };
    player_part(views, player, ops, plans)
}

pub(crate) fn check_terrain(
    views: &BaseViews<'_>,
    player: u64,
    clicked: [Coord; 3],
    (hand, face, look): (u8, u8, u8),
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let (block, _) = held_block(views, player, hand)?;
    let joined = views.terrain.joined(clicked, block);
    let block = views
        .terrain
        .placed_variant(block, face, look)
        .ok_or(Reject::Invalid("放置朝向无效"))?;
    // 点在同种半砖空着的那半边上就叠在原格，否则放进相邻格。
    let intent = if let Some((pos, block)) = joined {
        TerrainIntent::Place {
            pos,
            block,
            expect: None,
        }
    } else if views.terrain.stacked(clicked, face, block).is_some() {
        TerrainIntent::Stack {
            pos: clicked,
            face,
            block,
            expect: None,
        }
    } else {
        TerrainIntent::Place {
            pos: offset(clicked, face)?,
            block,
            expect: None,
        }
    };
    let checked = TerrainDomain::check(views.terrain, &intent)?;
    plans.terrain = Some(checked.plan.clone());
    Ok(Part::of::<TerrainDomain>(&checked))
}
