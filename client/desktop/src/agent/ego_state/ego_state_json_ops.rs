//! 从 `ego_state` 拆出：`ego_state_json`。

use super::*;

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
        sim_tick: super::super::effective_time_ms(game.global_time_ms()) / 50,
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
