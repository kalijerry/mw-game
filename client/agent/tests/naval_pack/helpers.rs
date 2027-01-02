//! `naval_pack` 验收测试的公用操作辅助函数。

use mw_agent::{handle, Session};
use serde_json::{json, Value};

pub(super) const WATER_Y: i64 = 67;

pub(super) fn ok(session: &mut Session, req: Value) -> Value {
    let reply = handle(session, &req);
    assert_eq!(reply["ok"], true, "请求 {req} 失败：{reply}");
    reply
}

pub(super) fn fill_water(session: &mut Session, x0: i64, x1: i64, z0: i64, z1: i64) {
    let mut z = z0;
    while z <= z1 {
        let mut x = x0;
        let z_end = (z + 7).min(z1);
        while x <= x1 {
            let x_end = (x + 11).min(x1);
            let mid_x = (x + x_end) as f64 / 2.0;
            let mid_z = (z + z_end) as f64 / 2.0;
            ok(
                session,
                json!({"cmd": "agent.command", "text": format!("/tp {mid_x} {} {mid_z}", WATER_Y + 3)}),
            );
            ok(
                session,
                json!({
                    "cmd": "agent.set_blocks",
                    "min": [x, WATER_Y - 3, z],
                    "max": [x_end, WATER_Y, z_end],
                    "block": "water"
                }),
            );
            x = x_end + 1;
        }
        z = z_end + 1;
    }
}

pub(super) fn slot_of(session: &mut Session, item_key: &str) -> u64 {
    let inv = ok(session, json!({"cmd": "agent.inventory"}));
    inv["slots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["item"] == item_key)
        .and_then(|s| s["slot"].as_u64())
        .unwrap_or_else(|| panic!("背包缺少 {item_key}：{inv}"))
}

pub(super) fn count_item(session: &mut Session, item_key: &str) -> u64 {
    let inv = ok(session, json!({"cmd": "agent.inventory"}));
    inv["slots"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["item"] == item_key)
        .filter_map(|s| s["count"].as_u64())
        .sum()
}

pub(super) fn assert_naval_gates(session: &Session) {
    assert!(session.game.pack_plan().contains("naval"));
    assert!(session
        .game
        .pack_requirements()
        .required
        .iter()
        .any(|p| p.id == "naval"));
    let steel = session.items.id("salvage_steel").expect("salvage_steel");
    let breech = session.items.id("salvage_breech").expect("salvage_breech");
    for id in [
        "steel_hull_riveted",
        "steel_hull_welded",
        "gun_ring_heavy",
        "shell_heavy_ap",
        "shell_heavy_he",
    ] {
        let r = session
            .recipes
            .all()
            .iter()
            .find(|r| r.id == id)
            .unwrap_or_else(|| panic!("缺少配方 {id}"));
        assert!(
            r.ingredients().iter().any(|s| s.item == steel),
            "{id} 应需要 salvage_steel"
        );
        if id == "gun_ring_heavy" {
            assert!(r.ingredients().iter().any(|s| s.item == breech));
        }
    }
}

pub(super) fn verify_starter_chest(session: &mut Session) -> usize {
    ok(session, json!({"cmd": "agent.wait", "seconds": 0.2}));
    let found = ok(
        session,
        json!({"cmd": "agent.find", "block": "chest", "radius": 8}),
    );
    let chests = found["positions"].as_array().cloned().unwrap_or_default();
    assert_eq!(chests.len(), 1, "出生点旁应恰好有一只海战开局箱：{found}");
    let pos = &chests[0];
    let opened = ok(session, json!({"cmd": "agent.interact", "pos": pos}));
    assert_eq!(opened["window"], "chest", "{opened}");
    let win = ok(session, json!({"cmd": "agent.window"}));
    let keys: Vec<&str> = win["slots"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["item"].as_str())
        .collect();
    for need in [
        "iron_hull_riveted",
        "vehicle_core",
        "gun_ring_light",
        "gun_barrel",
        "gun_loader",
        "hull_hammer",
        "welding_torch",
    ] {
        assert!(keys.contains(&need), "开局箱缺少 {need}：{win}");
    }
    ok(
        session,
        json!({"cmd": "agent.window_click", "button": "close"}),
    );
    chests.len()
}

pub(super) fn build_gunboat(session: &mut Session) {
    fill_water(session, -4, 4, -172, -156);
    fill_water(session, -10, 10, -290, -264);
    fill_water(session, -4, 4, -263, -173);
    ok(
        session,
        json!({"cmd": "agent.command", "text": "/tp 2.5 70 -163.5"}),
    );
    ok(
        session,
        json!({"cmd": "agent.set_blocks", "min": [-2, WATER_Y - 1, -169], "max": [2, WATER_Y, -159], "block": "iron_hull_welded"}),
    );
    ok(
        session,
        json!({"cmd": "agent.set_blocks", "min": [-1, WATER_Y, -168], "max": [1, WATER_Y, -160], "block": "air"}),
    );
    ok(
        session,
        json!({"cmd": "agent.set_blocks", "min": [-2, WATER_Y + 1, -169], "max": [2, WATER_Y + 1, -159], "block": "planks"}),
    );
    for text in [
        format!("/setblock 0 {} -163 base:vehicle_core:south", WATER_Y + 2),
        format!("/setblock 0 {} -161 vehicle_engine", WATER_Y + 2),
        format!("/setblock -1 {} -158 vehicle_propeller", WATER_Y),
        format!("/setblock 1 {} -158 vehicle_propeller", WATER_Y),
        format!("/setblock 0 {} -165 gun_loader", WATER_Y + 1),
        format!("/setblock 0 {} -165 gun_ring_heavy", WATER_Y + 2),
        format!("/setblock 0 {} -165 planks", WATER_Y + 3),
    ] {
        ok(session, json!({"cmd": "agent.command", "text": text}));
    }
    ok(
        session,
        json!({"cmd": "agent.set_blocks", "min": [0, WATER_Y + 3, -169], "max": [0, WATER_Y + 3, -166], "block": "gun_barrel"}),
    );
    for cmd in [
        "/give shell_heavy_ap 24",
        "/give hull_hammer 1",
        "/give welding_torch 1",
    ] {
        ok(session, json!({"cmd": "agent.command", "text": cmd}));
    }
}
