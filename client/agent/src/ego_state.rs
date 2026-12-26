//! 自我中心感知快照：将当前会话状态投影为共享契约 `mw_playtest::EgocentricState`。
//!
//! 仅暴露玩家自身位姿、体征、手持物品、打开界面与准星视线命中目标，不做任何全知区域扫描。

use crate::replay::sim_tick_from_ms;
use crate::session::Session;
use mw_play::Mode;
use mw_playtest::{CrosshairTarget, EgocentricState};
use mw_world::{BlockPos, Coord};
use serde_json::{json, Value};

/// 从当前会话构造自我中心感知状态（坐标统一使用 64 位 [`Coord`]）。
pub fn snapshot(s: &Session) -> EgocentricState {
    let p = s.game.player();
    let body = &p.body;
    let vitals = s.game.vitals_view();
    let hunger = s.game.hunger_view();
    let clock_ms = s.clock_ms();
    let block_pos: [Coord; 3] = [
        body.pos.x.floor() as Coord,
        body.pos.y.floor() as Coord,
        body.pos.z.floor() as Coord,
    ];
    let crosshair = crosshair_target(s);
    let held_item = s.inv.held().map(|st| s.items.get(st.item).key.clone());
    EgocentricState {
        sim_tick: sim_tick_from_ms(clock_ms),
        position: [body.pos.x, body.pos.y, body.pos.z],
        block_pos,
        yaw_deg: p.look.yaw.to_degrees(),
        pitch_deg: p.look.pitch.to_degrees(),
        grounded: body.on_ground,
        in_fluid: body.in_liquid,
        crouching: body.crouching,
        health: Some(vitals.health as f32),
        max_health: Some(vitals.max_health as f32),
        hunger: Some(hunger.bar as f32),
        crosshair,
        active_screen: s.window.as_ref().map(|w| w.screen_name().to_owned()),
        hotbar_slot: s.inv.selected as u8,
        held_item,
        pointer_locked: s.window.is_none(),
    }
}

/// 将当前会话的自我中心状态序列化为 JSON。
pub fn to_json(s: &Session) -> Value {
    serde_json::to_value(snapshot(s)).unwrap_or(Value::Null)
}

/// 将权威端 `MWM2` 同步来的只读主线 HUD 快照投影为 JSON（无未探索坐标或内部实体 ID）。
pub fn mainline_hud_json(s: &Session) -> Value {
    let hud = s.host.mainline_view(&s.game);
    let summary = hud.summary.map(|sum| {
        json!({
            "clear_ms": sum.clear_ms,
            "death_count": sum.death_count,
            "clear_count": sum.clear_count,
        })
    });
    json!({
        "synced": hud.synced,
        "act": hud.act,
        "sanctum_hint": hud.sanctum_hint,
        "pedestals_lit": hud.pedestals_lit,
        "boss_active": hud.boss_active,
        "boss_hp": hud.boss_hp,
        "boss_max_hp": hud.boss_max_hp,
        "crystals_alive": hud.crystals_alive,
        "victory": hud.victory,
        "victory_summary": summary,
    })
}

/// `authentic` 模式下裁剪后的状态视图：仅返回 `egocentric`、只读 `mainline_hud` 与非泄露环境摘要。
///
/// 不输出原始 `player.pos`/`player.vel`、`target.pos` 与内部实体 ID `target_actor.id`。
pub fn authentic_state_json(s: &Session) -> Value {
    let ego = snapshot(s);
    let env = s.game.environment_view();
    let mode = match s.mode {
        Mode::Survival => "survival",
        Mode::Creative => "creative",
    };
    let screen = ego.active_screen.as_deref().unwrap_or("playing").to_owned();
    let mut v = json!({
        "mode": mode,
        "screen": screen,
        "egocentric": ego,
        "mainline_hud": mainline_hud_json(s),
        "game_time_ms": s.clock_ms(),
        "day_time": env.phase_ms,
        "weather": env.weather,
    });
    crate::remote::attach_meta(s, &mut v);
    v
}

fn crosshair_target(s: &Session) -> Option<CrosshairTarget> {
    let p = s.game.player();
    let reach = p.cfg.reach;
    if let Some(h) = s.last_out.as_ref().and_then(|o| o.target) {
        let bp = BlockPos::new(h.cell.x, h.cell.y, h.cell.z);
        return Some(CrosshairTarget {
            block_pos: [h.cell.x, h.cell.y, h.cell.z],
            face: [h.normal.x as i32, h.normal.y as i32, h.normal.z as i32],
            distance: h.distance,
            block_id: s.block_name(bp),
            entity_id: None,
            in_reach: h.distance <= reach,
        });
    }
    let eye = p.body.eye().as_vec3().to_array();
    let dir = p.look.direction().to_array();
    let hit = s.game.hit_actor(eye, dir, reach)?;
    let pos = p.body.pos;
    // 命中实体时 CrosshairTarget 无独立实体坐标字段，回退为玩家当前格坐标（不泄露实体数字 ID）。
    Some(CrosshairTarget {
        block_pos: [
            pos.x.floor() as Coord,
            pos.y.floor() as Coord,
            pos.z.floor() as Coord,
        ],
        face: [0, 0, 0],
        distance: hit.distance,
        block_id: None,
        entity_id: Some(hit.kind_name),
        in_reach: hit.distance <= reach,
    })
}
