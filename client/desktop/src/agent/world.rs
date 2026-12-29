//! 游戏状态查询与结构化 `Action` 转换（只依赖 `mw-play`/`mw-world`/`mw-ui` 数据接口）。

use super::parse::{BlocksReq, FindReq, MAX_FIND_RESULTS};
use crate::{gameui::GameUi, overlay::Overlay, survival::Mode};
use mw_play::{Action, ContainerOp, InvOp, VoxelGame};
use mw_world::{coord, BlockPos, BlockRegistry, Coord};
use serde_json::{json, Value};
mod window_json_ops;
pub use window_json_ops::parse_action;
pub use window_json_ops::window_json;

/// 将当前 `mw_ui::Screen` 映射为稳定的窗口标识。
pub fn screen_name(ui: &GameUi, overlay: &Overlay) -> &'static str {
    use mw_ui::Screen;
    if overlay.victory_in_credits() {
        return "credits";
    }
    if overlay.victory_open() {
        return "victory";
    }
    match (overlay.chat.is_open(), overlay.map.open, &ui.ui.screen) {
        (true, _, _) => "chat",
        (_, true, _) => "map",
        (_, _, Screen::Hud) => "playing",
        (_, _, Screen::Menu(_)) => "paused",
        (_, _, Screen::Inventory(_)) => "inventory",
        (_, _, Screen::Creative(_)) => "creative",
        (_, _, Screen::Machine(_)) => "machine",
        (_, _, Screen::Recipes(_)) => "recipes",
        (_, _, Screen::Label(_)) => "label",
        (_, _, Screen::External) => "external",
        (_, _, Screen::List(_)) => "list",
        (_, _, Screen::Form(_)) => "form",
        (_, _, Screen::Route(_)) => "route",
        (_, _, Screen::Frequency(_)) => "frequency",
        (_, _, Screen::Tank(_)) => "tank",
        (_, _, Screen::Site(_)) => "site",
        (_, _, Screen::Disposal(_)) => "disposal",
        (_, _, Screen::Casting(_)) => "casting",
        (_, _, Screen::Cartography(_)) => "cartography",
        (_, _, Screen::Vault(_)) => "vault",
        (_, _, Screen::Drive(_)) => "drive",
        (_, _, Screen::Cabinet(_)) => "cabinet",
        (_, _, Screen::Pattern(_)) => "pattern",
        (_, _, Screen::Providers(_)) => "providers",
        (_, _, Screen::Order(_)) => "order",
        (_, _, Screen::Quick(_)) => "quick",
        (_, _, Screen::Enchant(_)) => "enchant",
        (_, _, Screen::Fleet(_)) => "fleet",
        (_, _, Screen::Quests) => "quests",
    }
}

/// 组装 `agent.state` 应答 JSON（在游戏局内调用）。
pub fn state_json(game: &VoxelGame, ui: &GameUi, overlay: &Overlay) -> Value {
    let player = game.player();
    let body = &player.body;
    let inv = ui.player();
    let held = inv.held().map(|s| {
        json!({
            "slot": inv.selected,
            "item": ui.items().get(s.item).key,
            "count": s.count,
        })
    });
    let mode = if ui.mode() == Mode::Creative {
        "creative"
    } else {
        "survival"
    };
    let vitals = game.vitals_view();
    let hunger = game.hunger_view();
    let env = game.environment_view();
    let target = raycast_target(game);
    let weather = game.weather_id();
    let mut state = json!({
        "ok": true,
        "mode": mode,
        "screen": screen_name(ui, overlay),
        "player": {
            "pos": [body.pos.x, body.pos.y, body.pos.z],
            "yaw": player.look.yaw,
            "pitch": player.look.pitch,
            "health": vitals.health,
            "max_health": vitals.max_health,
            "hunger": hunger.bar,
            "oxygen": vitals.air_ms,
            "on_ground": body.on_ground,
            "flying": body.flying,
            "dimension": game.active_dimension_slug(),
        },
        "held": held.unwrap_or_else(|| json!({"slot": inv.selected, "item": null, "count": 0})),
        "target": target,
        "game_time_ms": super::effective_time_ms(game.global_time_ms()),
        "day_time": env.phase_ms,
        "weather": weather,
    });
    super::ego_state::decorate_state(&mut state, body.pos, player.camera().eye, &weather);
    state
}

fn raycast_target(game: &VoxelGame) -> Value {
    let p = game.player();
    let eye = p.body.pos + glam::DVec3::Y * f64::from(p.body.eye_height);
    let dir = p.look.direction();
    let reach = 6.0_f32;
    let step = 0.05_f32;
    let mut prev = mw_player::cell_at(eye);
    let mut d = 0.0_f32;
    while d <= reach {
        let cur = mw_player::cell_at(eye + (dir * d).as_dvec3());
        if cur != prev {
            let bp = BlockPos::new(cur.x, cur.y, cur.z);
            if let Some(id) = game.block(bp) {
                if id.0 != 0 {
                    let block = game
                        .registry()
                        .def(id)
                        .map(|def| def.name.clone())
                        .unwrap_or_default();
                    let face = prev - cur;
                    return json!({
                        "pos": [cur.x, cur.y, cur.z],
                        "face": [face.x, face.y, face.z],
                        "block": block,
                    });
                }
            }
            prev = cur;
        }
        d += step;
    }
    Value::Null
}

/// 组装 `agent.inventory` 应答 JSON。
pub fn inventory_json(ui: &GameUi) -> Value {
    let inv = ui.player();
    let mut slots = Vec::new();
    for i in 0..inv.inv.len() {
        if let Some(stack) = inv.inv.get(i) {
            slots.push(json!({
                "slot": i,
                "item": ui.items().get(stack.item).key,
                "count": stack.count,
            }));
        }
    }
    json!({
        "ok": true,
        "hotbar_index": inv.selected,
        "slots": slots,
    })
}

/// 查询区域非空气方块。
pub fn blocks_json(game: &VoxelGame, req: BlocksReq) -> Value {
    let mut blocks = Vec::new();
    for x in req.min[0]..=req.max[0] {
        for y in req.min[1]..=req.max[1] {
            for z in req.min[2]..=req.max[2] {
                let bp = BlockPos::new(x, y, z);
                let Some(id) = game.block(bp) else { continue };
                if id.0 == 0 {
                    continue;
                }
                let name = game
                    .registry()
                    .def(id)
                    .map(|d| d.name.as_str())
                    .unwrap_or("");
                blocks.push(json!({
                    "pos": [x, y, z],
                    "block": name,
                }));
            }
        }
    }
    json!({"ok": true, "blocks": blocks})
}

/// 查找附近指定方块，按距离排序并限制 32 条。
pub fn find_json(game: &VoxelGame, req: &FindReq) -> Value {
    let origin = mw_player::cell_at(game.player().body.pos);
    let target_name = req.block.as_str();
    let r = req.radius;
    let mut found: Vec<(i32, [Coord; 3])> = Vec::new();
    for dx in -r..=r {
        for dz in -r..=r {
            for dy in (-r).max(-64)..=r.min(64) {
                let p = [
                    origin.x + coord(dx),
                    origin.y + coord(dy),
                    origin.z + coord(dz),
                ];
                let Some(id) = game.block(BlockPos::new(p[0], p[1], p[2])) else {
                    continue;
                };
                if id.0 == 0 {
                    continue;
                }
                let name = game
                    .registry()
                    .def(id)
                    .map(|d| d.name.as_str())
                    .unwrap_or("");
                if name == target_name {
                    found.push((dx * dx + dy * dy + dz * dz, p));
                }
            }
        }
    }
    found.sort_by_key(|(d2, p)| (*d2, *p));
    found.truncate(MAX_FIND_RESULTS);
    let positions: Vec<Value> = found.into_iter().map(|(_, p)| json!(p)).collect();
    json!({"ok": true, "block": req.block, "positions": positions})
}
