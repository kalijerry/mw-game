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

/// 组装 [`EgocentricState`] 结构与桌面端可见线索 JSON。
pub fn ego_state_json(
    game: &VoxelGame,
    ui: &GameUi,
    overlay: &Overlay,
    pointer_locked: bool,
    cursor_visible: bool,
    profile: AgentProfile,
) -> Value {
    let show_coords = profile == AgentProfile::Dev || coords_visible(overlay);
    let include_entity_id = profile == AgentProfile::Dev;
    let p = game.player();
    let body = &p.body;
    let eye = p.camera().eye;
    let head = mw_player::cell_at(eye);
    let (eye_block_pos, feet_block_pos, display_pos) = player_coord_triplet(body.pos, eye);
    let weather_id = game.weather_id();
    let weather_label = weather_name(&weather_id);
    let vitals = game.vitals_view();
    let hunger = game.hunger_view();
    let inv = ui.player();
    let held_item = inv.held().map(|s| ui.items().get(s.item).key.clone());
    let held_count = inv.held().map_or(0, |s| s.count);
    let screen = world::screen_name(ui, overlay);
    let hit = crosshair_target(game, include_entity_id);
    let mode = if ui.mode() == Mode::Creative {
        "creative"
    } else {
        "survival"
    };

    let mut state = EgocentricState {
        sim_tick: super::effective_time_ms(game.global_time_ms()) / 50,
        position: [body.pos.x, body.pos.y, body.pos.z],
        block_pos: [head.x, head.y, head.z],
        yaw_deg: p.look.yaw.to_degrees(),
        pitch_deg: p.look.pitch.to_degrees(),
        grounded: body.on_ground,
        in_fluid: body.in_liquid || body.head_in_liquid,
        crouching: body.crouching,
        health: Some(vitals.health as f32),
        max_health: Some(vitals.max_health as f32),
        hunger: Some(f32::from(hunger.bar)),
        crosshair: hit.clone(),
        active_screen: Some(screen.to_string()),
        hotbar_slot: inv.selected as u8,
        held_item: held_item.clone(),
        pointer_locked,
    };
    if !show_coords {
        state.position = [0.0, 0.0, 0.0];
        state.block_pos = [0, 0, 0];
    }

    let crosshair_json = hit.map(|h| {
        let mut obj = serde_json::Map::new();
        obj.insert("face".into(), json!(h.face));
        obj.insert("distance".into(), json!(h.distance));
        obj.insert("block_id".into(), json!(h.block_id));
        obj.insert("in_reach".into(), json!(h.in_reach));
        if show_coords {
            obj.insert("block_pos".into(), json!(h.block_pos));
        }
        if include_entity_id {
            obj.insert("entity_id".into(), json!(h.entity_id));
        }
        Value::Object(obj)
    });

    let light = game
        .light_at(head)
        .map(|l| json!({"sky": l.sky, "block": l.block}))
        .unwrap_or(Value::Null);
    let mut player_obj = serde_json::Map::new();
    if show_coords {
        player_obj.insert("pos".into(), json!([body.pos.x, body.pos.y, body.pos.z]));
        player_obj.insert("block_pos".into(), json!(eye_block_pos));
        player_obj.insert("eye_block_pos".into(), json!(eye_block_pos));
        player_obj.insert("feet_block_pos".into(), json!(feet_block_pos));
        player_obj.insert("display_pos".into(), json!(display_pos));
    }
    player_obj.insert("yaw_deg".into(), json!(state.yaw_deg));
    player_obj.insert("pitch_deg".into(), json!(state.pitch_deg));
    player_obj.insert("facing".into(), json!(crate::overlay::facing(p.look.yaw)));
    player_obj.insert("grounded".into(), json!(body.on_ground));
    player_obj.insert("in_fluid".into(), json!(state.in_fluid));
    player_obj.insert("head_in_lava".into(), json!(body.head_in_lava));
    player_obj.insert("crouching".into(), json!(body.crouching));
    player_obj.insert("sprinting".into(), json!(body.sprinting));
    player_obj.insert("health".into(), json!(vitals.health));
    player_obj.insert("max_health".into(), json!(vitals.max_health));
    player_obj.insert("hunger".into(), json!(hunger.bar));
    player_obj.insert("max_hunger".into(), json!(hunger.max));
    player_obj.insert("oxygen_ms".into(), json!(vitals.air_ms));
    player_obj.insert("max_oxygen_ms".into(), json!(vitals.max_air_ms));
    player_obj.insert("burning".into(), json!(vitals.burning));
    player_obj.insert("dead".into(), json!(vitals.dead));

    json!({
        "ok": true,
        "profile": profile.as_str(),
        "mode": mode,
        "screen": screen,
        "active_screen": screen,
        "coords_visible": show_coords,
        "pointer_locked": pointer_locked,
        "cursor_visible": cursor_visible,
        "player": Value::Object(player_obj),
        "held": {
            "slot": inv.selected,
            "item": held_item,
            "count": held_count,
        },
        "crosshair": crosshair_json.unwrap_or(Value::Null),
        "light": light,
        "weather": weather_id,
        "weather_name": weather_label,
        "day_phase": if overlay.clock.is_day() { "day" } else { "night" },
        "clock_text": overlay.clock.text(),
        "day_fraction": overlay.clock.fraction(),
        "sim_tick": state.sim_tick,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coords_visibility_requires_debug_or_compass_or_map() {
        assert!(!coords_visible_flags(false, false, false));
        assert!(coords_visible_flags(true, false, false));
        assert!(coords_visible_flags(false, true, false));
        assert!(coords_visible_flags(false, false, true));
    }

    #[test]
    fn weather_name_maps_builtins_and_custom_ids() {
        assert_eq!(weather_name(""), "");
        assert_eq!(weather_name("base:clear"), "晴朗");
        assert_eq!(weather_name("base:rain"), "降雨");
        assert_eq!(weather_name("base:thunder"), "雷暴");
        assert_eq!(weather_name("custom:sand_storm"), "sand storm");
    }

    #[test]
    fn coord_triplet_distinguishes_eye_feet_and_display_rounding() {
        let feet = glam::DVec3::new(-246.3, 77.6, -247.6);
        let eye = feet + glam::DVec3::Y * 1.62;
        let (eye_cell, feet_cell, display) = player_coord_triplet(feet, eye);
        assert_eq!(eye_cell, [-247, 79, -248]);
        assert_eq!(feet_cell, [-247, 77, -248]);
        assert_eq!(display, [-246, 78, -248]);
    }
}
