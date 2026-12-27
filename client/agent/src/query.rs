//! 只读查询命令：`agent.state`、`agent.inventory`、`agent.blocks`、`agent.find`、`agent.events`。

use crate::session::Session;
use crate::window::OpenWindow;
use mw_play::Mode;
use mw_world::{delta, BlockPos, BlockRegistry, Coord};
use serde_json::{json, Value};
mod find_ops;
pub use find_ops::err;
pub use find_ops::events;
use find_ops::face_name;
pub use find_ops::find;
pub use find_ops::parse_cell;

/// `agent.blocks` 允许的最大体积。
const MAX_BLOCKS_VOLUME: i64 = 4096;
/// `agent.find` 最多返回的结果数。
const MAX_FIND_RESULTS: usize = 32;

/// 构造 `agent.state` 应答（不含 `ok` 字段，方便 `agent.act` 复用为摘要）。
///
/// `authentic` 模式下统一切换为自我中心裁剪视图，不泄露 `player.pos`/`player.vel`、
/// `target.pos` 与内部实体 ID `target_actor.id`。
pub fn state_json(s: &Session) -> Value {
    if s.profile() == mw_playtest::AgentProfile::Authentic {
        return crate::ego_state::authentic_state_json(s);
    }
    let p = s.game.player();
    let body = &p.body;
    let vitals = s.game.vitals_view();
    let hunger = s.game.hunger_view();
    let env = s.game.environment_view();
    let held = s.inv.held().map(|st| {
        let key = s.items.get(st.item).key.clone();
        json!({
            "slot": s.inv.selected,
            "item": key,
            "count": st.count,
        })
    });
    let target = s.last_out.as_ref().and_then(|o| o.target).map(|h| {
        let bp = BlockPos::new(h.cell.x, h.cell.y, h.cell.z);
        let block = s.block_name(bp).unwrap_or_default();
        json!({
            "pos": [h.cell.x, h.cell.y, h.cell.z],
            "face": face_name(h.normal.to_array()),
            "block": block,
        })
    });
    let eye = body.eye().to_array();
    let dir = p.look.direction().to_array();
    let target_actor = s.game.hit_actor(eye, dir, p.cfg.reach).map(|a| {
        json!({
            "id": a.id,
            "kind": a.kind_name,
            "distance": a.distance,
        })
    });
    let screen = s.window.as_ref().map_or("playing", OpenWindow::screen_name);
    let mode = match s.mode {
        Mode::Survival => "survival",
        Mode::Creative => "creative",
    };
    let mut v = json!({
        "mode": mode,
        "screen": screen,
        "player": {
            "pos": [body.pos.x, body.pos.y, body.pos.z],
            "vel": [body.vel.x, body.vel.y, body.vel.z],
            "yaw": p.look.yaw,
            "pitch": p.look.pitch,
            "health": vitals.health,
            "max_health": vitals.max_health,
            "hunger": hunger.bar,
            "max_hunger": hunger.max,
            "saturation": hunger.saturation,
            "eating": hunger.eating,
            "hunger_shaking": hunger.shaking,
            "oxygen": vitals.air_ms,
            "max_oxygen": vitals.max_air_ms,
            "burning": vitals.burning,
            "dead": vitals.dead,
            "on_ground": body.on_ground,
            "flying": body.flying,
            "sprinting": body.sprinting,
            "crouching": body.crouching,
            "in_liquid": body.in_liquid,
            "head_in_liquid": body.head_in_liquid,
            "head_in_lava": body.head_in_lava,
            "dimension": s.game.active_dimension_slug(),
        },
        "held": held.unwrap_or_else(|| json!({"slot": s.inv.selected, "item": Value::Null, "count": 0})),
        "target": target,
        "target_actor": target_actor,
        "mainline_hud": crate::ego_state::mainline_hud_json(s),
        "game_time_ms": s.clock_ms(),
        "day_time": env.phase_ms,
        "weather": env.weather,
    });
    crate::remote::attach_meta(s, &mut v);
    v
}

/// 处理 `agent.state`。
pub fn state(s: &Session) -> Value {
    let mut v = state_json(s);
    v["ok"] = json!(true);
    v
}

/// 处理 `agent.inventory`。
pub fn inventory(s: &Session) -> Value {
    let pack = |inv: &mw_items::Inventory| -> Vec<Value> {
        inv.slots()
            .iter()
            .enumerate()
            .filter_map(|(idx, st)| {
                let st = st.as_ref()?;
                Some(json!({
                    "slot": idx,
                    "item": s.items.get(st.item).key.clone(),
                    "count": st.count,
                }))
            })
            .collect()
    };
    json!({
        "ok": true,
        "hotbar_index": s.inv.selected,
        "cursor": s.inv.cursor.0.map(|st| json!({
            "item": s.items.get(st.item).key.clone(),
            "count": st.count,
        })),
        "slots": pack(&s.inv.inv),
        "offhand": pack(&s.inv.off),
        "trinkets": pack(&s.inv.trinkets),
        "back": pack(&s.inv.back),
        "upgrades": pack(&s.inv.upgrades),
    })
}

#[derive(Debug)]
struct BlocksReq {
    min: [Coord; 3],
    max: [Coord; 3],
}

fn parse_blocks(req: &Value) -> Result<BlocksReq, String> {
    let cell = |name: &str| {
        req.get(name)
            .and_then(parse_cell)
            .ok_or_else(|| format!("{name} 必须是 3 个整数 [x,y,z]"))
    };
    let (min, max) = if req.get("center").is_some() {
        if req.get("min").is_some() || req.get("max").is_some() {
            return Err("min/max 和 center/radius 不能混用".into());
        }
        let c = cell("center")?;
        let r = match req.get("radius") {
            None => 4,
            Some(v) => v.as_i64().ok_or("radius 必须是整数")?,
        };
        // 两端都包含，15³ <= 4096 < 17³。
        if !(0..=7).contains(&r) {
            return Err("radius 必须在 0..=7 范围内".into());
        }
        let mut min = c;
        let mut max = c;
        for i in 0..3 {
            min[i] = c[i].checked_sub(r).ok_or("查询范围超出坐标边界")?;
            max[i] = c[i].checked_add(r).ok_or("查询范围超出坐标边界")?;
        }
        (min, max)
    } else if req.get("radius").is_some() {
        return Err("radius 需要提供 center".into());
    } else {
        (cell("min")?, cell("max")?)
    };
    let mut volume = 1u64;
    for i in 0..3 {
        if min[i] > max[i] {
            return Err("min 不能大于 max".into());
        }
        volume = volume.saturating_mul(max[i].abs_diff(min[i]).saturating_add(1));
    }
    if volume > MAX_BLOCKS_VOLUME as u64 {
        return Err(format!("查询体积超过上限 {MAX_BLOCKS_VOLUME}"));
    }
    Ok(BlocksReq { min, max })
}

/// 处理 `agent.blocks`。
pub fn blocks(s: &Session, req: &Value) -> Value {
    let BlocksReq { min, max } = match parse_blocks(req) {
        Ok(bounds) => bounds,
        Err(message) => return err(&message),
    };
    let reg = s.game.registry();
    let mut found = Vec::new();
    for x in min[0]..=max[0] {
        for y in min[1]..=max[1] {
            for z in min[2]..=max[2] {
                let p = BlockPos::new(x, y, z);
                let Some(id) = s.game.block(p) else {
                    continue;
                };
                let Some(def) = reg.def(id) else {
                    continue;
                };
                if def.name == "base:air" || def.name == "air" {
                    continue;
                }
                found.push(json!({"pos": [x, y, z], "block": def.name}));
            }
        }
    }
    json!({"ok": true, "blocks": found})
}

#[cfg(test)]
mod block_tests;
