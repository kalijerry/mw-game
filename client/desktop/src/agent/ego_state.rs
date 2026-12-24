//! 自我中心玩家感知状态构建。
//!
//! 仅暴露真实玩家在当前界面下能看到或感知的信息：准星触达目标、光标锁定/可见、
//! 当前界面、体征/饱食/氧气、手持物与光照/天气/时刻线索。
//! 在 `authentic` 模式下隐藏内部实体编号，并仅当指南针/小地图或 F3 调试面板开启时暴露全局坐标。

use super::{profile::AgentProfile, world};
use crate::{gameui::GameUi, overlay::Overlay, survival::Mode};
use mw_play::VoxelGame;
use mw_playtest::{CrosshairTarget, EgocentricState};
use mw_world::{BlockPos, BlockRegistry, Coord};
use serde_json::{json, Value};
mod ego_state_json_ops;
pub use ego_state_json_ops::ego_state_json;

/// 将内部天气标识（如 `base:clear`）转为面向玩家的可读名称。
pub fn weather_name(weather_id: &str) -> String {
    match weather_id {
        "" => String::new(),
        "base:clear" => "晴朗".to_string(),
        "base:rain" => "降雨".to_string(),
        "base:thunder" => "雷暴".to_string(),
        other => other
            .split_once(':')
            .map_or(other, |(_, path)| path)
            .replace('_', " "),
    }
}

/// 区分眼高格、脚底格与小地图/HUD 四舍六入五成双显示坐标。
///
/// 返回 `(eye_block_pos, feet_block_pos, display_pos)`。
pub fn player_coord_triplet(
    feet: glam::DVec3,
    eye: glam::DVec3,
) -> ([Coord; 3], [Coord; 3], [i64; 3]) {
    let head = mw_player::cell_at(eye);
    let foot = mw_player::cell_at(feet);
    // 与 overlay/status_draw.rs 的 `format!("{:.0}", ...)` 一致采用 round_ties_even。
    let display = [
        feet.x.round_ties_even() as i64,
        feet.y.round_ties_even() as i64,
        feet.z.round_ties_even() as i64,
    ];
    ([head.x, head.y, head.z], [foot.x, foot.y, foot.z], display)
}

/// 为 `agent.state` 应答补充统一的眼高/脚底/显示坐标与可读天气名字段。
pub fn decorate_state(state: &mut Value, feet: glam::DVec3, eye: glam::DVec3, weather_id: &str) {
    let (eye_cell, feet_cell, display_pos) = player_coord_triplet(feet, eye);
    if let Some(player) = state.get_mut("player").and_then(Value::as_object_mut) {
        player.insert("eye_block_pos".into(), json!(eye_cell));
        player.insert("feet_block_pos".into(), json!(feet_cell));
        player.insert("display_pos".into(), json!(display_pos));
    }
    if let Some(obj) = state.as_object_mut() {
        obj.insert("weather_name".into(), json!(weather_name(weather_id)));
    }
}

/// 当前界面上玩家是否能看见全局坐标（F3 调试面板、开启中的小地图或全屏地图）。
pub fn coords_visible(overlay: &Overlay) -> bool {
    coords_visible_flags(
        overlay.debug,
        overlay.minimap && overlay.shown && !overlay.window_open,
        overlay.map.open,
    )
}

/// 纯布尔判定：是否允许暴露全局坐标。
pub fn coords_visible_flags(debug_open: bool, minimap_shown: bool, map_open: bool) -> bool {
    debug_open || minimap_shown || map_open
}

/// 沿玩家视线在真实触达距离内做射线检测，返回 [`CrosshairTarget`]。
pub fn crosshair_target(game: &VoxelGame, include_entity_id: bool) -> Option<CrosshairTarget> {
    let p = game.player();
    let eye = p.body.pos + glam::DVec3::Y * f64::from(p.body.eye_height);
    let dir = p.look.direction();
    let reach = p.cfg.reach.max(0.5);
    let step = 0.05_f32;
    let mut prev = mw_player::cell_at(eye);
    let mut d = 0.0_f32;
    let mut block_hit: Option<CrosshairTarget> = None;

    while d <= reach {
        let cur = mw_player::cell_at(eye + (dir * d).as_dvec3());
        if cur != prev {
            let bp = BlockPos::new(cur.x, cur.y, cur.z);
            if let Some(id) = game.block(bp) {
                if id.0 != 0 {
                    let block_id = game.registry().def(id).map(|def| def.name.clone());
                    let face = prev - cur;
                    block_hit = Some(CrosshairTarget {
                        block_pos: [cur.x, cur.y, cur.z],
                        face: [face.x as i32, face.y as i32, face.z as i32],
                        distance: d,
                        block_id,
                        entity_id: None,
                        in_reach: d <= reach,
                    });
                    break;
                }
            }
            prev = cur;
        }
        d += step;
    }

    let actor_hit = game.hit_actor(eye.to_array(), dir.to_array(), reach);
    if let Some(actor) = actor_hit {
        let closer_than_block = block_hit
            .as_ref()
            .is_none_or(|b| actor.distance <= b.distance);
        if closer_than_block {
            let cell = mw_player::cell_at(eye + (dir * actor.distance).as_dvec3());
            return Some(CrosshairTarget {
                block_pos: [cell.x, cell.y, cell.z],
                face: [0, 0, 0],
                distance: actor.distance,
                block_id: None,
                entity_id: include_entity_id.then(|| actor.id.to_string()),
                in_reach: actor.distance <= reach,
            });
        }
    }
    block_hit
}

#[cfg(test)]
mod tests;
